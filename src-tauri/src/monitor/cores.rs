//! Cor de cada tecla (F19): leitura e gravação de um dos cinco padrões.
use super::gravacao::{Alvo, ErroGravacao, Gravacao, Lido, Onde, Resultado};
use super::teclas::{RespostaDasTeclas, recusado};
use super::{ID_SUPORTADO, Monitor};
use crate::barramento::Barramento;
use crate::canal::Erro;
use crate::copia::Item;
use crate::protocolo::cores::{self, Cores};
use crate::protocolo::leitura;
use crate::protocolo::luz::{self, AlvoLuz};
use crate::transporte::{EnvioParado, Releitura};
use serde::Serialize;
use std::collections::BTreeMap;
use std::time::Duration;

/// Novas leituras enquanto o teclado não devolve o que foi gravado.
const ESPERAS_PELAS_CORES: [Duration; 3] = [Duration::from_millis(200), Duration::from_millis(400), Duration::from_millis(800)];

/// Para a tela. Some quando o painel é relido.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CoresLidas {
    /// De 1 a 5.
    pub padrao: u8,
    /// Como "#0A64FF", uma por índice da matriz, com ou sem tecla.
    pub valores: Vec<String>,
    pub pode_desfazer: bool,
    /// O app já gravou este padrão, e ele não está como antes disso.
    pub pode_voltar: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PedidoDeCores {
    /// De 1 a 5.
    pub padrao: u8,
    pub acao: AcaoDeCores,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AcaoDeCores {
    /// Só as teclas que mudam: índice e cor.
    Pintar(BTreeMap<u8, String>),
    Desfazer,
    VoltarAoOriginal,
}

pub(super) struct DesfazerCores {
    antes: Cores,
    gravado: Cores,
}

/// Por padrão, de 0 a 4.
pub(super) type CoresDesfeitas = BTreeMap<u8, DesfazerCores>;

fn numero_do_padrao(numero: u8) -> Result<u8, ErroGravacao> {
    let p = numero.checked_sub(1).filter(|p| *p < cores::PADROES);
    p.ok_or_else(|| recusado(format!("Não existe o padrão {numero}")))
}

impl<B: Barramento, P: FnMut(&super::Estado)> Monitor<B, P> {
    /// `numero` vai de 1 a 5. O resultado aparece no estado antes da resposta.
    pub fn ler_cores(&mut self, numero: u8, responder: RespostaDasTeclas) {
        let lido = numero_do_padrao(numero).and_then(|p| {
            let i = self.onde_gravar(Alvo::Cores)?;
            self.ler_padrao(i, p).map_err(|e| self.falha_ao_ler(i, e))
        });
        self.compor_e_publicar();
        responder(lido.map(|_| ()));
    }

    pub(super) fn cores_para_a_tela(&self) -> Option<CoresLidas> {
        let (p, c) = self.painel_em_uso()?.cores.as_ref()?;
        let original = self.gravacoes.originais.cores(ID_SUPORTADO, *p);
        Some(CoresLidas {
            padrao: p + 1,
            valores: c.chunks(3).map(cores::escrever).collect(),
            pode_desfazer: self.gravacoes.cores.get(p).is_some_and(|d| cores::iguais(&d.gravado, c)),
            pode_voltar: original.is_some_and(|o| !cores::iguais(&o, c)),
        })
    }

    fn ler_padrao(&mut self, i: Onde, p: u8) -> Result<Cores, Erro> {
        let c: Cores = self.ler_conferido(i, Item::Cores(p))?.try_into().expect("tamanho conferido na leitura");
        if let Some(painel) = self.painel(i) {
            painel.cores = Some((p, c));
        }
        Ok(c)
    }

    pub(super) fn gravar_cores(&mut self, pedido: &PedidoDeCores) -> Resultado {
        let i = self.onde_gravar(Alvo::Cores)?;
        let p = numero_do_padrao(pedido.padrao)?;
        self.conferir_teclado(i)?;
        let vistas = self.painel_em_uso().and_then(|painel| painel.cores);
        let antes = self.ler_padrao(i, p).map_err(|e| self.falha_ao_ler(i, e))?;
        // Não grava por cima de algo que a pessoa não viu.
        if vistas != Some((p, antes)) {
            return Err(ErroGravacao::MudouNoTeclado);
        }
        let novo = match &pedido.acao {
            AcaoDeCores::Pintar(mudancas) => {
                let mut c = antes;
                for (indice, cor) in mudancas {
                    cores::pintar(&mut c, *indice, cor).map_err(recusado)?;
                }
                c
            }
            AcaoDeCores::Desfazer => {
                let d = self.gravacoes.cores.get(&p).ok_or(ErroGravacao::SemVolta)?;
                if !cores::iguais(&d.gravado, &antes) {
                    return Err(ErroGravacao::MudouNoTeclado);
                }
                d.antes
            }
            AcaoDeCores::VoltarAoOriginal => {
                self.gravacoes.originais.cores(ID_SUPORTADO, p).ok_or(ErroGravacao::SemVolta)?
            }
        };
        if cores::iguais(&novo, &antes) {
            return Ok(Gravacao { gravou: false });
        }
        self.gravacoes
            .originais
            .guardar_cores(ID_SUPORTADO, p, &antes)
            .map_err(|mensagem| ErroGravacao::OriginalNaoSalvo { mensagem })?;

        let enviado = match i {
            Onde::Cabo(n) => self.cabos[n].transporte.as_mut().map(|t| t.gravar_cores(p, &novo)),
            Onde::Receptor(n) => self.receptores[n].transporte.as_mut().map(|t| t.gravar_cores(p, &novo)),
        };
        match enviado.unwrap_or(Err(EnvioParado::NadaSaiu(Erro::Desconectado))) {
            Ok(()) => {}
            Err(EnvioParado::NadaSaiu(e @ Erro::ComandoBloqueado(_))) => return Err(recusado(e.to_string())),
            Err(EnvioParado::NadaSaiu(e)) => return Err(self.nada_saiu(i, e)),
            Err(EnvioParado::NaoSeSabe(e)) => {
                self.gravacoes.gravou_agora(Alvo::Cores, self.relogio.agora());
                self.gravacoes.cores.remove(&p);
                return Err(self.ficou_incerto(i, e));
            }
        }
        self.gravacoes.gravou_agora(Alvo::Cores, self.relogio.agora());
        self.gravacoes.cores.remove(&p);
        let mut lidas = self.ler_padrao(i, p).map_err(|e| self.ficou_incerto(i, e))?;
        for espera in ESPERAS_PELAS_CORES {
            if cores::iguais(&lidas, &novo) {
                break;
            }
            self.relogio.esperar(espera);
            lidas = self.ler_padrao(i, p).map_err(|e| self.ficou_incerto(i, e))?;
        }
        if !cores::iguais(&lidas, &novo) {
            let teclas = novo.chunks(3).zip(lidas.chunks(3)).filter(|(n, l)| n != l).count();
            return Err(ErroGravacao::NaoConferiu { lido: Lido::Cores { cores_diferentes: teclas } });
        }
        self.gravacoes.cores.insert(p, DesfazerCores { antes, gravado: lidas });
        if self.mostrar_de_novo(i, p).is_err() {
            // As cores já foram conferidas: resta reler a luz.
            self.marcar_releitura(i);
        }
        Ok(Gravacao { gravou: true })
    }

    /// Como o site, manda a luz outra vez depois das cores: não se sabe se o teclado
    /// as mostra sozinho. Só se este padrão é o que está aceso.
    fn mostrar_de_novo(&mut self, i: Onde, p: u8) -> Result<(), ErroGravacao> {
        let alvo = AlvoLuz::Principal;
        let b = luz::bytes(&self.consultar_para_gravar(i, leitura::CMD_LUZ_PRINCIPAL)?);
        if b[0] != luz::MODO_CORES_POR_TECLA || b[3] >> 4 != p || !luz::valida(alvo, &b) {
            return Ok(());
        }
        let lida = self.gravar_e_reler(i, Alvo::Principal, &alvo.quadro(&b), Releitura::Consulta(alvo.comando_de_leitura()), |_| false)?;
        if !luz::equivalentes(alvo, &luz::bytes(&lida), &b) {
            self.marcar_releitura(i);
        }
        Ok(())
    }
}
