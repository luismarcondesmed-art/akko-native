//! Leitura completa do teclado, um item por vez, para que as gravações e a
//! vigia do cabo não esperem o fim dela. Contrato em docs/contratos/F24.md.
use super::gravacao::MotivoBloqueio;
use super::{Conexao, FALHAS_SEGUIDAS_MAX, ID_SUPORTADO, INTERVALO_BATIMENTO, Monitor, NOME_DO_MODELO, Situacao};
use crate::barramento::Barramento;
use crate::canal::Erro;
use crate::copia::{Aparelho, Conteudo, Dado, ErroCopia, Item};
use crate::protocolo::leitura::{CMD_IDENTIFICACAO, CMD_PERFIL, Identificacao};
use crate::relogio::agora_em_ms;
use crate::transporte::Transporte;
use serde::Serialize;
use std::sync::atomic::Ordering;

pub type RespostaDaCopia = Box<dyn FnOnce(Result<Conteudo, ErroCopia>) + Send>;

/// Para que serve a leitura. Só a tela usa.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Finalidade {
    Criar,
    Comparar,
}

/// Em itens.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Progresso {
    pub operacao: Finalidade,
    pub feitos: usize,
    pub total: usize,
}

pub(super) struct CopiaEmCurso {
    operacao: Finalidade,
    /// Do cabo em que ela começou.
    chave: String,
    faltam: std::vec::IntoIter<Item>,
    conteudo: Conteudo,
    /// Itens seguidos depois dos quais o teclado não disse quem é.
    sem_resposta: usize,
    /// `Cabo::trocas_avisadas` antes de ler o perfil.
    trocas_avisadas: usize,
    responder: RespostaDaCopia,
}

impl CopiaEmCurso {
    pub(super) fn progresso(&self) -> Progresso {
        let feitos = self.conteudo.itens.len();
        Progresso { operacao: self.operacao, feitos, total: feitos + self.faltam.len() }
    }
}

fn interrompida(mensagem: &str) -> ErroCopia {
    ErroCopia::Interrompida { cabo_saiu: false, mensagem: mensagem.into() }
}

fn cabo_saiu() -> ErroCopia {
    ErroCopia::Interrompida { cabo_saiu: true, mensagem: "O teclado saiu do cabo durante a leitura".into() }
}

fn fechando() -> ErroCopia {
    interrompida("O app está fechando")
}

pub(super) fn ler_item(t: &mut dyn Transporte, item: Item) -> Result<Vec<u8>, Erro> {
    if let Item::Simples(comando) = item {
        return t.consultar(comando).map(|q| q.to_vec());
    }
    let mut b = vec![];
    for pedido in item.paginas() {
        b.extend(t.ler_pagina(&pedido)?);
    }
    Ok(b)
}

impl<B: Barramento, P: FnMut(&super::Estado)> Monitor<B, P> {
    /// Começa uma leitura completa. Quem a faz é `continuar_copia`.
    pub fn pedir_copia(&mut self, operacao: Finalidade, responder: RespostaDaCopia) {
        if self.copia.is_some() {
            return responder(Err(ErroCopia::EmAndamento));
        }
        let em_uso = self.cabos.iter().find_map(|c| match &c.situacao {
            Situacao::Pronto(p) => Some((c.dispositivo.chave(), p.identificacao.firmware())),
            _ => None,
        });
        let (chave, firmware) = match (em_uso, self.compor().conexao) {
            (Some(c), _) if !self.lendo => c,
            (Some(_), _) | (_, Conexao::Identificando) => {
                return responder(Err(ErroCopia::Bloqueada { motivo: MotivoBloqueio::Lendo }));
            }
            (_, Conexao::Receptor) => {
                return responder(Err(ErroCopia::Bloqueada { motivo: MotivoBloqueio::SoPeloCabo }));
            }
            _ => return responder(Err(ErroCopia::Bloqueada { motivo: MotivoBloqueio::SemTeclado })),
        };
        self.copia = Some(CopiaEmCurso {
            operacao,
            chave,
            faltam: Item::todos().into_iter(),
            conteudo: Conteudo {
                criada_em: agora_em_ms(),
                app: crate::instalado::versao().to_string(),
                teclado: Aparelho { id: ID_SUPORTADO, modelo: NOME_DO_MODELO.into(), firmware },
                itens: vec![],
            },
            sem_resposta: 0,
            trocas_avisadas: 0,
            responder,
        });
        self.compor_e_publicar();
    }

    pub fn copiando(&self) -> bool {
        self.copia.is_some()
    }

    /// Para entre dois itens. Não faz nada se não há cópia em curso.
    pub fn cancelar_copia(&mut self) {
        self.desistir_da_copia(ErroCopia::Cancelada);
    }

    /// O app está fechando: ninguém fica sem resposta.
    pub fn descartar_copia(&mut self) {
        self.desistir_da_copia(fechando());
    }

    fn desistir_da_copia(&mut self, motivo: ErroCopia) {
        if let Some(c) = self.copia.take() {
            self.compor_e_publicar();
            (c.responder)(Err(motivo));
        }
    }

    /// Lê mais um item, se houver uma cópia em curso.
    pub fn continuar_copia(&mut self) {
        if self.parar.load(Ordering::Relaxed) {
            return self.descartar_copia();
        }
        let Some(mut c) = self.copia.take() else { return };
        let resultado = match c.faltam.next() {
            Some(item) => self.copiar_item(&mut c, item),
            None => Ok(()),
        };
        if resultado.is_ok() && c.faltam.len() > 0 {
            self.copia = Some(c);
            return self.compor_e_publicar();
        }
        // A tela deixa de mostrar o progresso antes de receber a resposta.
        self.compor_e_publicar();
        let nada = c.conteudo.itens.iter().all(|(_, d)| matches!(d, Dado::Faltando(_)));
        (c.responder)(match resultado {
            Err(e) => Err(e),
            Ok(()) if nada => Err(interrompida("O teclado não respondeu a nenhuma leitura")),
            Ok(()) => Ok(c.conteudo),
        });
    }

    /// O erro encerra a cópia. Uma leitura que não valeu vira `Faltando`.
    fn copiar_item(&mut self, c: &mut CopiaEmCurso, item: Item) -> Result<(), ErroCopia> {
        let i = self.cabos.iter().position(|x| x.pronto() && x.dispositivo.chave() == c.chave).ok_or_else(cabo_saiu)?;
        if c.sem_resposta >= FALHAS_SEGUIDAS_MAX {
            c.conteudo.itens.push((item, Dado::Faltando("Não lido: o teclado parou de responder".into())));
            return if item.encerra_os_do_perfil() { self.conferir_perfil(c, i) } else { Ok(()) };
        }
        let t = self.cabos[i].transporte.as_mut().ok_or_else(cabo_saiu)?;
        if item == Item::Simples(CMD_PERFIL) {
            c.trocas_avisadas = t.trocas_avisadas();
        }
        let mut lido = ler_item(t, item);
        // Uma leitura sem eco só vale se o teclado continua respondendo depois
        // dela; e, se ela falhou, isto diz se o problema é dele ou do item.
        let sem_eco = !matches!(item, Item::Simples(_));
        if !lido.as_ref().is_err_and(Erro::encerra_a_leitura) && (lido.is_err() || sem_eco) {
            match t.consultar(CMD_IDENTIFICACAO).map(|q| Identificacao::ler(&q)) {
                Ok(id) if id.id == ID_SUPORTADO && !id.bootloader => {
                    c.sem_resposta = 0;
                    self.cabos[i].verificar_em = self.relogio.agora() + INTERVALO_BATIMENTO;
                }
                Ok(id) if id.id != 0 => {
                    self.identificar_de_novo(i);
                    return Err(interrompida("O teclado do cabo mudou durante a leitura"));
                }
                Ok(_) => (c.sem_resposta, lido) = (c.sem_resposta + 1, Err(Erro::SemIdentificacao)),
                Err(e) => (c.sem_resposta, lido) = (c.sem_resposta + 1, Err(e)),
            }
        }
        let dado = match lido {
            Ok(b) => item.conferir(&b).map_or_else(Dado::Faltando, |_| Dado::Lido(b)),
            Err(e) if e.encerra_a_leitura() => return Err(self.copia_perdida(i, e)),
            Err(e) => Dado::Faltando(e.to_string()),
        };
        c.conteudo.itens.push((item, dado));
        if item.encerra_os_do_perfil() { self.conferir_perfil(c, i) } else { Ok(()) }
    }

    fn copia_perdida(&mut self, i: usize, e: Erro) -> ErroCopia {
        if e.perdeu_o_canal() {
            self.identificar_de_novo(i);
            return cabo_saiu();
        }
        fechando()
    }

    /// As luzes, o sono e as opções lidas são do perfil ativo. Se ele mudou no
    /// meio, ou se isso não pôde ser conferido, não se sabe de qual é cada uma.
    fn conferir_perfil(&mut self, c: &CopiaEmCurso, i: usize) -> Result<(), ErroCopia> {
        let Some(antes) = c.conteudo.simples(CMD_PERFIL) else { return Ok(()) };
        let Some(t) = self.cabos[i].transporte.as_mut() else { return Ok(()) };
        match t.consultar(CMD_PERFIL) {
            Ok(q) if q[1] != antes[1] || t.trocas_avisadas() != c.trocas_avisadas => Err(interrompida("O perfil do teclado mudou durante a leitura")),
            Err(e) if e.encerra_a_leitura() => Err(self.copia_perdida(i, e)),
            Err(_) => Err(interrompida("O teclado não confirmou de qual perfil são as luzes")),
            Ok(_) => Ok(()),
        }
    }
}
