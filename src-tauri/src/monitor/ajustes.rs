//! Gravação dos ajustes de uma resposta só, com a mesma base das luzes: os tempos de
//! sono (contrato em docs/contratos/F10.md) e a resposta das teclas (F35).
use super::gravacao::{Alvo, ErroGravacao, Gravacao, Gravacoes, Lido, Onde, Operacao, Resultado};
use super::{Configuracao, ID_SUPORTADO, Monitor};
use crate::barramento::Barramento;
use crate::originais::Originais;
use crate::protocolo::debounce::{self, FAIXA};
use crate::protocolo::leitura::{self, CMD_DEBOUNCE, CMD_SONO};
use crate::protocolo::quadro::Quadro;
use crate::protocolo::sono::{self, Tempos};
use crate::transporte::Releitura;

pub(super) struct DesfazerAjuste<V> {
    pub(super) antes: V,
    pub(super) gravado: V,
}

/// O que muda de um ajuste para outro.
pub(super) trait Ajuste {
    type Valor: Copy + PartialEq;
    const ALVO: Alvo;
    const COMANDO: u8;
    /// Como em `FalhaDeLeitura`.
    const ITEM: &'static str;
    const DESCONHECIDO: &'static str;
    const FORA_DA_FAIXA: &'static str;

    /// `None` se a resposta traz algo que o app não conhece.
    fn ler(resposta: &Quadro) -> Option<Self::Valor>;
    fn quadro(valor: &Self::Valor) -> Option<Quadro>;
    fn aplicar(antes: &Self::Valor, pedido: &Operacao) -> Result<Self::Valor, String>;
    fn original(o: &Originais) -> Option<Self::Valor>;
    fn guardar_original(o: &mut Originais, resposta: &Quadro) -> Result<(), String>;
    fn desfazer(g: &mut Gravacoes) -> &mut Option<DesfazerAjuste<Self::Valor>>;
    fn mostrar(c: &mut Configuracao, resposta: &Quadro);
    fn lido(resposta: &Quadro) -> Lido;
}

pub(super) struct AjusteSono;

impl Ajuste for AjusteSono {
    type Valor = Tempos;
    const ALVO: Alvo = Alvo::Sono;
    const COMANDO: u8 = CMD_SONO;
    const ITEM: &'static str = "sono";
    // O site grava tempos inventados quando a leitura não serve; o app não.
    const DESCONHECIDO: &'static str = "O teclado informou um tempo que o app não conhece, e gravar poderia mudá-lo";
    const FORA_DA_FAIXA: &'static str = "O tempo guardado está fora da faixa";

    fn ler(resposta: &Quadro) -> Option<Tempos> {
        sono::tempos(resposta)
    }
    fn quadro(valor: &Tempos) -> Option<Quadro> {
        sono::quadro(valor)
    }
    fn aplicar(antes: &Tempos, pedido: &Operacao) -> Result<Tempos, String> {
        let Operacao::MudarSono(m) = pedido else { unreachable!("o lote só tem mudanças") };
        sono::aplicar(antes, m)
    }
    fn original(o: &Originais) -> Option<Tempos> {
        o.sono(ID_SUPORTADO)
    }
    fn guardar_original(o: &mut Originais, resposta: &Quadro) -> Result<(), String> {
        o.guardar_sono(ID_SUPORTADO, resposta)
    }
    fn desfazer(g: &mut Gravacoes) -> &mut Option<DesfazerAjuste<Tempos>> {
        &mut g.sono
    }
    fn mostrar(c: &mut Configuracao, resposta: &Quadro) {
        c.guardar_sono(resposta);
    }
    fn lido(resposta: &Quadro) -> Lido {
        Lido::Sono(leitura::sono(resposta))
    }
}

pub(super) struct AjusteDebounce;

impl Ajuste for AjusteDebounce {
    type Valor = u8;
    const ALVO: Alvo = Alvo::Debounce;
    const COMANDO: u8 = CMD_DEBOUNCE;
    const ITEM: &'static str = "debounce";
    const DESCONHECIDO: &'static str = "O teclado informou uma resposta das teclas que o app não conhece, e gravar poderia mudá-la";
    const FORA_DA_FAIXA: &'static str = "A resposta das teclas guardada está fora da faixa";

    fn ler(resposta: &Quadro) -> Option<u8> {
        debounce::valor(resposta)
    }
    fn quadro(valor: &u8) -> Option<Quadro> {
        debounce::quadro(*valor)
    }
    fn aplicar(_: &u8, pedido: &Operacao) -> Result<u8, String> {
        let Operacao::MudarDebounce(v) = pedido else { unreachable!("o lote só tem mudanças") };
        let fora = || format!("{v}: a resposta das teclas vai de {} a {}", FAIXA.start(), FAIXA.end());
        FAIXA.contains(v).then_some(*v).ok_or_else(fora)
    }
    fn original(o: &Originais) -> Option<u8> {
        o.debounce(ID_SUPORTADO)
    }
    fn guardar_original(o: &mut Originais, resposta: &Quadro) -> Result<(), String> {
        o.guardar_debounce(ID_SUPORTADO, resposta)
    }
    fn desfazer(g: &mut Gravacoes) -> &mut Option<DesfazerAjuste<u8>> {
        &mut g.debounce
    }
    fn mostrar(c: &mut Configuracao, resposta: &Quadro) {
        c.debounce = Some(leitura::debounce(resposta));
    }
    fn lido(resposta: &Quadro) -> Lido {
        Lido::Debounce { debounce: leitura::debounce(resposta) }
    }
}

impl<B: Barramento, P: FnMut(&super::Estado)> Monitor<B, P> {
    pub(super) fn gravar_ajuste<A: Ajuste>(&mut self, ops: &[Operacao], recusas: &mut [Option<ErroGravacao>]) -> Resultado {
        let i = self.onde_gravar(A::ALVO)?;
        let volta = match ops[0] {
            Operacao::Desfazer => Some(A::desfazer(&mut self.gravacoes).as_ref().ok_or(ErroGravacao::SemVolta)?.antes),
            Operacao::VoltarAoOriginal => Some(A::original(&self.gravacoes.originais).ok_or(ErroGravacao::SemVolta)?),
            _ => None,
        };

        self.conferir_teclado(i)?;
        self.conferir_perfil_no_radio(i)?;
        let resposta = self.consultar_para_gravar(i, A::COMANDO)?;
        self.mostrar_ajuste::<A>(i, &resposta);
        let antes = A::ler(&resposta).ok_or_else(|| ErroGravacao::Recusado { motivo: A::DESCONHECIDO.into() })?;

        let novo = if let Some(v) = volta {
            let desfazer = A::desfazer(&mut self.gravacoes).as_ref();
            if matches!(ops[0], Operacao::Desfazer) && desfazer.is_none_or(|d| d.gravado != antes) {
                return Err(ErroGravacao::MudouNoTeclado);
            }
            v
        } else {
            // Um por vez, na ordem: um pedido recusado não derruba os outros.
            let mut n = antes;
            for (op, recusa) in ops.iter().zip(recusas) {
                match A::aplicar(&n, op) {
                    Ok(v) => n = v,
                    Err(motivo) => *recusa = Some(ErroGravacao::Recusado { motivo }),
                }
            }
            n
        };
        if novo == antes {
            return Ok(Gravacao { gravou: false });
        }
        let quadro = A::quadro(&novo).ok_or_else(|| ErroGravacao::Recusado { motivo: A::FORA_DA_FAIXA.into() })?;
        A::guardar_original(&mut self.gravacoes.originais, &resposta)
            .map_err(|mensagem| ErroGravacao::OriginalNaoSalvo { mensagem })?;

        let desfazer = A::desfazer(&mut self.gravacoes).take();
        let lida = self.gravar_e_reler(i, A::ALVO, &quadro, Releitura::Consulta(A::COMANDO), |q| A::ler(q) == Some(antes));
        let lida = match lida {
            Ok(q) => q,
            Err(e) => {
                if !e.incerto() {
                    // Não chegou a sair.
                    *A::desfazer(&mut self.gravacoes) = desfazer;
                }
                return Err(e);
            }
        };
        self.mostrar_ajuste::<A>(i, &lida);
        if A::ler(&lida) != Some(novo) {
            return Err(ErroGravacao::NaoConferiu { lido: A::lido(&lida) });
        }
        *A::desfazer(&mut self.gravacoes) = Some(DesfazerAjuste { antes, gravado: novo });
        Ok(Gravacao { gravou: true })
    }

    fn mostrar_ajuste<A: Ajuste>(&mut self, i: Onde, q: &Quadro) {
        if let Some(p) = self.painel(i) {
            A::mostrar(&mut p.configuracao, q);
            p.configuracao.falhas.retain(|f| f.item != A::ITEM);
        }
    }
}
