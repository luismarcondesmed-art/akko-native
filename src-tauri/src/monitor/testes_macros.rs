//! F17 com canal simulado. Regras em docs/contratos/F17.md.
use super::gravacao::*;
use super::macros::*;
use super::teclas::FaltaDaCopia;
use super::testes_gravacao::{GRAVOU, JA_ESTAVA, Mesa, mesa};
use super::*;
use crate::protocolo::macros::testes::{crua, toque, toques, uma_vez};
use crate::protocolo::macros::{Evento, Macro, montar};
use crate::originais::macros::Pendencia;
use crate::simulado::{RelogioSimulado, Simulado};
use crate::transporte::MacroParada;
use AcaoDeMacro::{Desfazer, GravarDeNovo, Limpar, VoltarAoOriginal};
use std::sync::Mutex;

/// "a", uma vez.
const A: &[u8] = &[1, 0, 4, 0x8A, 4, 10];
/// O mouse anda: o app mostra, mas não cria.
const MOVIMENTO: &[u8] = &[1, 0, 0xF9, 5, 1, 1];
const PARTIDA: &[u8] = &[1, 0, 4, 0x8A];
const NAO_LIBERADA: Resultado = Err(ErroGravacao::Bloqueada { motivo: MotivoBloqueio::NaoLiberada });

pub(super) fn letra(codigo: u8) -> Macro {
    uma_vez(toque(codigo, 10).to_vec())
}
pub(super) fn para(m: Macro) -> AcaoDeMacro {
    AcaoDeMacro::Gravar { nova: m, ciente_do_risco: false }
}
/// Três páginas.
fn longa() -> Macro {
    uma_vez(toques(30, 10))
}

type Lida = Arc<Mutex<Option<Result<(), ErroGravacao>>>>;

impl Mesa {
    pub(super) fn ler_macros(&mut self) -> Result<(), ErroGravacao> {
        let r = self.pedir_macros();
        while self.c.monitor.lendo_macros() {
            self.c.monitor.continuar_macros();
        }
        let x = r.lock().unwrap().take();
        x.expect("sem resposta")
    }
    /// Só pede: quem lê é `itens`.
    fn pedir_macros(&mut self) -> Lida {
        let r = Lida::default();
        let guarda = r.clone();
        self.c.monitor.ler_macros(Box::new(move |x| *guarda.lock().unwrap() = Some(x)));
        r
    }
    fn itens(&mut self, n: usize) {
        for _ in 0..n {
            self.c.monitor.continuar_macros();
        }
    }
    fn andamento(&self) -> Option<usize> {
        self.c.atual().leitura_das_macros.map(|a| a.feitos)
    }
    /// Com as macros já na tela.
    pub(super) fn gravar(&mut self, indice: u8, acao: AcaoDeMacro) -> Resultado {
        self.ler_macros().unwrap();
        self.k.limpar();
        self.sem_ler_macros(indice, acao)
    }
    pub(super) fn sem_ler_macros(&mut self, indice: u8, acao: AcaoDeMacro) -> Resultado {
        self.fazer(Alvo::Macro, Operacao::Macro(PedidoDeMacro { indice, acao }))
    }
    pub(super) fn lida(&self, indice: usize) -> ItemDeMacro {
        self.c.atual().macros.expect("sem macros no estado").itens[indice].clone()
    }
    fn situacao(&self, indice: usize) -> SituacaoDaMacro {
        self.lida(indice).situacao
    }
    pub(super) fn por_macro(&self, indice: usize, b: &[u8]) {
        self.k.ajustar(|e| e.por_macro(indice, b));
    }
    fn na_memoria(&self, indice: usize) -> MacroCrua {
        let mut b = [0; 256];
        self.k.ajustar(|e| b = e.macros[indice]);
        MacroCrua::de_leitura(&b)
    }
    pub(super) fn copias_de_macro(&mut self, c: Vec<Option<MacroCrua>>) {
        self.c.monitor.gravacoes.copias_das_macros = Box::new(move |_| c.clone());
    }
    fn pendente(&self) -> bool {
        self.c.monitor.gravacoes.macro_pendente().unwrap().is_some()
    }
    /// Fecha o app e abre outro, com o mesmo teclado e a mesma pasta.
    fn reabrir(&mut self) {
        let vistos = self.c.vistos.clone();
        let copias = std::mem::replace(&mut self.c.monitor.gravacoes.copias_das_macros, Box::new(|_| vec![]));
        let guarda = Guardados {
            originais: Originais::abrir(self.c.originais.clone()),
            copias: Box::new(|_| vec![]),
            copias_das_macros: copias,
            portas: PortasInstaveis::abrir(self.c.portas.clone()),
        };
        let publicar: testes::Publicar = Box::new(move |e| vistos.borrow_mut().push(e.clone()));
        let (b, r, p) = (self.c.barramento.clone(), self.c.relogio.clone(), self.c.parar.clone());
        self.c.monitor = Monitor::novo(b, r, p, guarda, publicar);
        liberar(self);
        self.c.ciclos(1);
        self.k.limpar();
    }
    /// O canal cai ao receber a página `n`.
    pub(super) fn cair_na_pagina(&mut self, n: u8, acao: AcaoDeMacro) -> Resultado {
        self.k.ajustar(|e| e.macro_cai_na_pagina = Some(n));
        let r = self.gravar(0, acao);
        self.k.ajustar(|e| (e.macro_cai_na_pagina, e.envios_ate_desconectar) = (None, None));
        self.c.ciclos(4);
        r
    }
}

fn liberar(m: &mut Mesa) {
    let g = &mut m.c.monitor.gravacoes;
    (g.macros_liberadas, g.macros_provadas) = ((0..16).collect(), (0..16).collect());
}

/// Tudo liberado e provado, menos limpar, com uma cópia das macros vazias.
pub(super) fn com_macros() -> Mesa {
    let mut m = mesa();
    liberar(&mut m);
    m.copias_de_macro(vec![Some(MacroCrua::vazia())]);
    m
}

#[test]
fn nada_nasce_liberado() {
    assert!(MACROS_LIBERADAS.is_empty(), "só depois do teste no aparelho");
    assert_eq!((MACROS_PROVADAS, LIMPAR_MACRO_LIBERADO), (&[0][..], false));
    let mut m = mesa();
    m.ler_macros().unwrap();
    m.k.limpar();
    for acao in [para(letra(4)), GravarDeNovo, Desfazer, VoltarAoOriginal, Limpar] {
        assert_eq!(m.sem_ler_macros(0, acao), NAO_LIBERADA);
    }
    // Um índice liberado não libera os outros, nem limpar.
    m.c.monitor.gravacoes.macros_liberadas = vec![0];
    assert_eq!(m.sem_ler_macros(1, para(letra(4))), NAO_LIBERADA);
    assert_eq!(m.sem_ler_macros(0, Limpar), NAO_LIBERADA);
    assert!(m.k.enviados().is_empty());
}

#[test]
fn le_as_16_e_diz_quem_usa_cada_uma() {
    let mut m = mesa();
    m.por_macro(0, A);
    m.por_macro(2, MOVIMENTO);
    m.por_macro(3, &[7; 256]);
    m.k.ajustar(|e| e.por_tecla(2, 90, [9, 1, 2, 0]));
    assert_eq!(m.c.atual().macros, None);
    m.ler_macros().unwrap();
    use SituacaoDaMacro::*;
    let s: Vec<_> = (0..5).map(|i| m.situacao(i)).collect();
    assert_eq!(s, [Editavel, NaoSeSabe, Preservada, Intocavel, NaoSeSabe]);
    let l = m.lida(0);
    assert_eq!((l.conteudo, l.bytes, l.usos.len()), (Some(letra(4)), 4, 0));
    assert_eq!(m.lida(2).usos, [Uso { onde: "teclas3".into(), indice: 90, tipo: 1 }]);
    assert!(m.c.atual().macros.unwrap().usos_completos);
    assert_eq!(m.gravacoes(), 0);
    m.c.barramento.desplugar("k");
    m.c.ciclos(1);
    assert_eq!(m.ler_macros(), Err(ErroGravacao::Bloqueada { motivo: MotivoBloqueio::SemTeclado }));
}

#[test]
fn grava_confere_e_volta() {
    let mut m = com_macros();
    m.por_macro(0, A);
    m.copias_de_macro(vec![Some(crua(A))]);
    assert_eq!(m.gravar(0, para(longa())), GRAVOU);
    m.k.ajustar(|e| {
        assert_eq!(e.gravacoes, montar(&longa()).unwrap().quadros(0).unwrap());
    });
    // O modelo é confirmado logo antes, e nada passa entre as páginas.
    let enviados = m.k.enviados();
    let g = enviados.iter().position(|c| *c == 0x0B).unwrap();
    assert_eq!(enviados[g - 1..g + 3], [0x8F, 0x0B, 0x0B, 0x0B]);
    assert_eq!((enviados[0], *enviados.last().unwrap()), (0x8F, 0x8F));
    let progresso: Vec<_> = m.c.vistos.borrow().iter().filter_map(|e| e.macros.as_ref()?.progresso.clone()).map(|p| (p.pagina, p.paginas)).collect();
    assert_eq!(progresso, [(0, 3), (1, 3), (2, 3), (3, 3)]);
    assert_eq!(m.c.atual().macros.unwrap().progresso, None);
    assert!(!m.pendente());
    let l = m.lida(0);
    assert_eq!((l.conteudo, l.pode_desfazer, l.pode_voltar), (Some(longa()), true, true));

    assert_eq!(m.gravar(0, para(longa())), JA_ESTAVA);
    assert_eq!(m.gravar(0, para(letra(5))), GRAVOU);
    assert_eq!(m.gravar(0, Desfazer), GRAVOU);
    assert_eq!(m.lida(0).conteudo, Some(longa()));
    assert_eq!(m.gravar(0, VoltarAoOriginal), GRAVOU);
    assert_eq!(m.na_memoria(0), crua(A));
    assert!(!m.lida(0).pode_voltar);
}

#[test]
fn macro_invalida_nao_fala_com_o_teclado() {
    let mut m = com_macros();
    m.ler_macros().unwrap();
    m.k.limpar();
    let ev = |codigo, aperta, atraso| Evento { codigo, aperta, atraso };
    for ruim in [
        uma_vez(vec![]),
        Macro { repeticoes: 0, ..letra(4) },
        uma_vez(vec![ev(4, true, 0), ev(4, false, 10)]),
        uma_vez(vec![ev(4, true, 10)]),
        uma_vez(vec![ev(4, false, 10)]),
        uma_vez(toques(55, 10)),
    ] {
        assert!(matches!(m.sem_ler_macros(0, para(ruim)), Err(ErroGravacao::Recusado { .. })));
    }
    for indice in [16, 255] {
        assert!(matches!(m.sem_ler_macros(indice, para(letra(4))), Err(ErroGravacao::Recusado { .. })));
    }
    assert!(m.k.enviados().is_empty());
}

#[test]
fn macro_em_uso_nao_e_trocada() {
    let mut m = com_macros();
    m.por_macro(0, A);
    m.copias_de_macro(vec![Some(crua(A))]);
    for (chave, onde) in [([0x8A, 3, 0xFF, 5, 0], "teclas4"), ([0x90, 1, 1, 0xFF, 5], "fnMac2")] {
        let mut antes = [0; 64];
        m.k.ajustar(|e| antes = e.pagina_em(chave));
        let mut q = antes;
        q[40..44].copy_from_slice(&[9, 2, 0, 0]);
        m.k.ajustar(|e| {
            e.paginas.insert(chave, q);
        });
        let usos = vec![Uso { onde: onde.into(), indice: 90, tipo: 2 }];
        for acao in [para(letra(5)), VoltarAoOriginal] {
            assert_eq!(m.gravar(0, acao), Err(ErroGravacao::MacroEmUso { usos: usos.clone() }));
        }
        m.k.ajustar(|e| {
            e.paginas.insert(chave, antes);
        });
    }
    // A tecla passou a usá-la depois da leitura da tela.
    m.ler_macros().unwrap();
    m.k.ajustar(|e| e.por_tecla(0, 3, [9, 0, 0, 0]));
    assert!(matches!(m.sem_ler_macros(0, para(letra(5))), Err(ErroGravacao::MacroEmUso { .. })));
    assert_eq!(m.gravacoes(), 0);
    // Outra macro continua livre.
    m.copias_de_macro(vec![Some(MacroCrua::vazia())]);
    assert_eq!(m.gravar(1, para(letra(5))), GRAVOU);
}

#[test]
fn sem_ler_todas_as_teclas_nao_grava() {
    let mut m = com_macros();
    m.k.ajustar(|e| e.paginas_instaveis = vec![0x90]);
    let r = m.gravar(0, para(letra(4)));
    assert!(matches!(r, Err(ErroGravacao::SemResposta { .. })), "{r:?}");
    assert!(!m.c.atual().macros.unwrap().usos_completos);
    assert_eq!(m.gravacoes(), 0);
}

#[test]
fn nao_grava_por_cima_do_que_a_pessoa_nao_viu() {
    let mut m = com_macros();
    let mudou = Err(ErroGravacao::MudouNoTeclado);
    assert_eq!(m.sem_ler_macros(0, para(letra(5))), mudou, "nunca leu");
    m.ler_macros().unwrap();
    m.por_macro(0, A);
    m.copias_de_macro(vec![Some(crua(A))]);
    m.c.relogio.esperar(CICLO);
    for c in [5, 6] {
        m.pedir(Alvo::Macro, Operacao::Macro(PedidoDeMacro { indice: 0, acao: para(letra(c)) }));
    }
    for _ in 0..3 {
        m.c.monitor.atender_gravacoes();
        m.c.relogio.esperar(CICLO);
    }
    let r = m.respostas.lock().unwrap().clone();
    assert_eq!(r[0].1, mudou);
    assert!(matches!(r[1].1, Err(ErroGravacao::SemResposta { .. })), "o seguinte também não vai");
    assert_eq!((m.gravacoes(), m.lida(0).conteudo), (0, Some(letra(4))));
    // Desfazer uma que mudou por fora.
    m.respostas.lock().unwrap().clear();
    assert_eq!(m.gravar(0, para(letra(5))), GRAVOU);
    m.por_macro(0, &[1, 0, 7, 0x8A, 7, 10]);
    assert_eq!(m.gravar(0, Desfazer), mudou);
}

#[test]
fn precisa_de_copia_com_a_macro() {
    let falta = |motivo| Err(ErroGravacao::SemCopia { motivo, perfil: None });
    let mut m = com_macros();
    m.por_macro(0, A);
    for (copias, motivo) in [
        (vec![], FaltaDaCopia::Nenhuma),
        (vec![None], FaltaDaCopia::Incompleta),
        (vec![None, Some(MacroCrua::vazia())], FaltaDaCopia::Antiga),
    ] {
        m.copias_de_macro(copias);
        assert_eq!(m.gravar(0, para(letra(5))), falta(motivo));
    }
    m.copias_de_macro(vec![None, Some(crua(A))]);
    assert_eq!(m.gravar(0, para(letra(5))), GRAVOU);
    assert_eq!(m.gravar(0, para(letra(6))), GRAVOU, "a cópia traz a original");
    // Uma que o app não cria precisa estar na cópia como está agora.
    m.por_macro(0, MOVIMENTO);
    assert_eq!(m.gravar(0, para(letra(5))), falta(FaltaDaCopia::Antiga));
    m.copias_de_macro(vec![Some(crua(MOVIMENTO))]);
    assert_eq!(m.gravar(0, para(letra(5))), GRAVOU);
    assert!(!m.lida(0).pode_desfazer, "não é a original");
    assert!(matches!(m.gravar(0, Desfazer), Err(ErroGravacao::Recusado { .. })));
}

#[test]
fn preservada_volta_byte_a_byte_e_intocavel_nunca_e_trocada() {
    for original in [MOVIMENTO, PARTIDA] {
        let mut m = com_macros();
        // Com resto de memória depois do fim.
        m.por_macro(0, &[original, &[0, 0, 0, 0, 7, 7]].concat());
        m.copias_de_macro(vec![Some(crua(original))]);
        assert_eq!(m.gravar(0, para(longa())), GRAVOU);
        assert!(m.lida(0).pode_desfazer && m.lida(0).pode_voltar);
        assert_eq!(m.gravar(0, Desfazer), GRAVOU);
        assert_eq!(m.na_memoria(0), crua(original));
        assert_eq!(m.gravar(0, para(longa())), GRAVOU);
        m.reabrir();
        assert_eq!(m.gravar(0, VoltarAoOriginal), GRAVOU);
        assert_eq!(m.na_memoria(0), crua(original));
    }
    let mut m = com_macros();
    m.por_macro(0, &[7; 256]);
    m.copias_de_macro(vec![Some(crua(&[7; 256]))]);
    assert!(matches!(m.gravar(0, para(letra(4))), Err(ErroGravacao::Recusado { .. })));
    m.c.monitor.gravacoes.limpar_liberado = true;
    assert!(matches!(m.gravar(0, Limpar), Err(ErroGravacao::Recusado { .. })));
    assert_eq!(m.gravacoes(), 0);
}

#[test]
fn limpar_e_desfazer_ate_vazia_dependem_da_mesma_liberacao() {
    let mut m = com_macros();
    assert_eq!(m.gravar(0, para(letra(4))), GRAVOU);
    let l = m.lida(0);
    assert_eq!((l.pode_desfazer, l.pode_voltar), (false, false));
    for acao in [Desfazer, VoltarAoOriginal, Limpar] {
        assert_eq!(m.gravar(0, acao), NAO_LIBERADA);
    }
    assert_eq!(m.gravacoes(), 1);
    m.c.monitor.gravacoes.limpar_liberado = true;
    m.c.ciclos(1);
    assert!(m.lida(0).pode_desfazer);
    assert_eq!(m.gravar(0, Desfazer), GRAVOU);
    assert_eq!(m.situacao(0), SituacaoDaMacro::Vazia);
    assert_eq!(m.gravar(0, para(letra(4))), GRAVOU);
    assert_eq!(m.gravar(0, Limpar), GRAVOU);
    m.k.ajustar(|e| assert_eq!(e.gravacoes[3][..], MacroCrua::vazia().quadros(0).unwrap()[0][..]));
}

#[test]
fn indice_nao_provado_pede_confirmacao() {
    let mut m = com_macros();
    m.c.monitor.gravacoes.macros_provadas = vec![0];
    assert!(matches!(m.gravar(1, para(letra(5))), Err(ErroGravacao::Recusado { .. })));
    assert_eq!(m.gravacoes(), 0);
    let ciente = |c| AcaoDeMacro::Gravar { nova: letra(c), ciente_do_risco: true };
    assert_eq!(m.gravar(1, ciente(5)), GRAVOU);
    // Igual ao que a leitura diz: sem ver mudança, ela pode ser de outra macro.
    assert!(matches!(m.gravar(1, ciente(5)), Err(ErroGravacao::Recusado { .. })));
}

/// Em outro firmware, a leitura da macro 1 traz a 2.
#[test]
fn leitura_no_indice_errado_nunca_confirma() {
    let mut m = com_macros();
    m.k.ajustar(|e| e.macro_no_indice_errado = true);
    m.c.monitor.gravacoes.macros_provadas = vec![0];
    m.ler_macros().unwrap();
    assert!((1..16).all(|i| m.situacao(i) == SituacaoDaMacro::NaoSeSabe));
    let r = m.gravar(1, AcaoDeMacro::Gravar { nova: letra(5), ciente_do_risco: true });
    assert!(matches!(r, Err(ErroGravacao::Incerto { cabo_saiu: false, .. })), "{r:?}");
    assert_eq!((m.situacao(1), m.situacao(0)), (SituacaoDaMacro::Incompleta, SituacaoDaMacro::Vazia));
    // Vazia antes e depois não prova que nada mudou.
    m.ler_macros().unwrap();
    assert!(m.pendente());
    assert_eq!(m.gravar(0, para(letra(4))), Err(ErroGravacao::MacroPendente { indice: 1 }));

    // A 2 aparece na leitura da 1: outra macro mudou junto.
    let mut m = com_macros();
    m.k.ajustar(|e| e.macro_no_indice_errado = true);
    let r = m.gravar(2, para(letra(5)));
    assert!(matches!(r, Err(ErroGravacao::Incerto { .. })) && m.pendente(), "{r:?}");
}

#[test]
fn parar_em_cada_pagina_deixa_a_macro_incompleta_ate_a_pessoa_decidir() {
    for so_no_fim in [false, true] {
        for pagina in 0..3 {
            let mut m = com_macros();
            m.k.ajustar(|e| e.macro_so_no_fim = so_no_fim);
            m.por_macro(0, A);
            m.copias_de_macro(vec![Some(crua(A))]);
            let r = m.cair_na_pagina(pagina, para(longa()));
            assert!(matches!(r, Err(ErroGravacao::Incerto { cabo_saiu: true, .. })), "{r:?}");
            assert_eq!(m.gravacoes(), pagina as usize, "não completa nem repete");
            assert!(m.pendente());
            m.reabrir();
            assert!(m.pendente(), "sobrevive ao fechar o app");
            m.ler_macros().unwrap();
            if pagina == 0 || so_no_fim {
                // Voltou igual à de antes: nada mudou.
                assert_eq!((m.pendente(), m.situacao(0)), (false, SituacaoDaMacro::Editavel));
                continue;
            }
            let l = m.lida(0);
            assert_eq!((l.situacao, l.conteudo, l.pode_desfazer), (SituacaoDaMacro::Incompleta, None, true));
            let presa = Err(ErroGravacao::MacroPendente { indice: 0 });
            for (indice, acao) in [(0, para(letra(5))), (1, para(letra(5))), (0, Limpar), (1, Desfazer)] {
                assert_eq!(m.gravar(indice, acao), presa);
            }
            m.k.ajustar(|e| e.gravacoes.clear());
            let (acao, fica) = if pagina == 1 { (GravarDeNovo, longa()) } else { (Desfazer, letra(4)) };
            assert_eq!(m.gravar(0, acao), GRAVOU);
            m.k.ajustar(|e| assert_eq!(e.gravacoes, montar(&fica).unwrap().quadros(0).unwrap(), "inteira"));
            assert_eq!((m.pendente(), m.lida(0).conteudo), (false, Some(fica)));
            // A volta é à macro de antes da primeira tentativa, e não aos pedaços dela.
            assert_eq!(m.gravar(0, Desfazer), if pagina == 1 { GRAVOU } else { Err(ErroGravacao::SemVolta) });
            assert_eq!(m.gravar(0, VoltarAoOriginal), JA_ESTAVA);
            assert_eq!(m.na_memoria(0), crua(A));
        }
    }
}

#[test]
fn perder_o_cabo_na_releitura_e_achar_a_nova_depois() {
    let mut m = com_macros();
    m.ler_macros().unwrap();
    m.k.ajustar(|e| e.macro_cai_na_pagina = None);
    // Mede onde a gravação sai, em uma igual.
    let mut outra = com_macros();
    assert_eq!(outra.gravar(0, para(longa())), GRAVOU);
    let g = outra.k.enviados().iter().position(|c| *c == 0x0B).unwrap();
    m.c.relogio.esperar(CICLO);
    m.pedir(Alvo::Macro, Operacao::Macro(PedidoDeMacro { indice: 0, acao: para(longa()) }));
    let k = m.k.clone();
    m.no_envio(g + 4, move || k.ajustar(|e| e.envios_ate_desconectar = Some(0)));
    m.c.monitor.atender_gravacoes();
    let r = m.respostas.lock().unwrap().pop().unwrap().1;
    assert!(matches!(r, Err(ErroGravacao::Incerto { cabo_saiu: true, .. })), "{r:?}");
    assert!(m.pendente());
    m.k.ajustar(|e| e.envios_ate_desconectar = None);
    m.reabrir();
    m.ler_macros().unwrap();
    let l = m.lida(0);
    assert_eq!((m.pendente(), l.conteudo), (false, Some(longa())));
}

#[test]
fn falha_antes_da_primeira_pagina_nao_deixa_pendencia() {
    let mut outra = com_macros();
    assert_eq!(outra.gravar(0, para(longa())), GRAVOU);
    let g = outra.k.enviados().iter().position(|c| *c == 0x0B).unwrap();
    // No 8F que antecede a gravação: outro teclado, ou o app fechando.
    for fechando in [false, true] {
        let mut m = com_macros();
        m.ler_macros().unwrap();
        m.c.relogio.esperar(CICLO);
        m.pedir(Alvo::Macro, Operacao::Macro(PedidoDeMacro { indice: 0, acao: para(longa()) }));
        let (k, parar) = (m.k.clone(), m.c.parar.clone());
        m.no_envio(g - 1, move || {
            if fechando { parar.store(true, Ordering::Relaxed) } else { k.ajustar(|e| e.id = 3265) }
        });
        m.c.monitor.atender_gravacoes();
        let r = m.respostas.lock().unwrap().pop().unwrap().1;
        assert!(matches!(r, Err(ErroGravacao::SemResposta { .. } | ErroGravacao::Bloqueada { .. })), "{r:?}");
        assert_eq!((m.gravacoes(), m.pendente()), (0, false));
    }
}

/// O app fecha com a primeira página já enviada: as outras vão, e a conferência fica
/// para a próxima vez.
#[test]
fn fechar_o_app_nao_corta_a_macro() {
    let mut outra = com_macros();
    assert_eq!(outra.gravar(0, para(longa())), GRAVOU);
    let g = outra.k.enviados().iter().position(|c| *c == 0x0B).unwrap();
    let mut m = com_macros();
    m.ler_macros().unwrap();
    m.c.relogio.esperar(CICLO);
    m.pedir(Alvo::Macro, Operacao::Macro(PedidoDeMacro { indice: 0, acao: para(longa()) }));
    let parar = m.c.parar.clone();
    m.no_envio(g, move || parar.store(true, Ordering::Relaxed));
    m.c.monitor.atender_gravacoes();
    let r = m.respostas.lock().unwrap().pop().unwrap().1;
    assert!(matches!(r, Err(ErroGravacao::Incerto { .. })), "{r:?}");
    assert_eq!((m.gravacoes(), m.pendente()), (3, true));
    m.c.parar.store(false, Ordering::Relaxed);
    m.reabrir();
    m.ler_macros().unwrap();
    assert_eq!((m.pendente(), m.lida(0).conteudo), (false, Some(longa())));
}

#[test]
fn releitura_atrasada_ou_adulterada() {
    let mut m = com_macros();
    m.k.ajustar(|e| e.macros_atrasadas = 8);
    assert_eq!(m.gravar(0, para(letra(4))), GRAVOU);

    let mut m = com_macros();
    m.k.ajustar(|e| e.ao_gravar_macro = Some(|q| q[9 + 1] = 9));
    let r = m.gravar(0, para(letra(4)));
    assert!(matches!(r, Err(ErroGravacao::Incerto { cabo_saiu: false, .. })), "{r:?}");
    assert_eq!((m.situacao(0), m.gravacoes()), (SituacaoDaMacro::Incompleta, 1));

    let mut m = com_macros();
    m.k.ajustar(|e| e.ao_gravar_macro = Some(|q| q[1] = 5));
    assert!(matches!(m.gravar(0, para(letra(4))), Err(ErroGravacao::Incerto { .. })));
}

#[test]
fn pendencia_ilegivel_trava_tudo() {
    let mut m = com_macros();
    std::fs::create_dir_all(m.c.originais.parent().unwrap()).unwrap();
    std::fs::write(m.c.originais.with_file_name("macro-pendente.json"), "{").unwrap();
    // reabrir confere a pendência, e aqui ela não abre.
    let copias = std::mem::replace(&mut m.c.monitor.gravacoes.copias_das_macros, Box::new(|_| vec![]));
    m.c.monitor.gravacoes.originais = Originais::abrir(m.c.originais.clone());
    m.c.monitor.gravacoes.copias_das_macros = copias;
    assert!(matches!(m.gravar(0, para(letra(4))), Err(ErroGravacao::OriginalNaoSalvo { .. })));
    assert_eq!(m.gravacoes(), 0);
}

#[test]
fn trocar_de_perfil_nao_esquece_o_desfazer_da_macro() {
    let mut m = com_macros();
    m.por_macro(0, A);
    m.copias_de_macro(vec![Some(crua(A))]);
    assert_eq!(m.gravar(0, para(letra(5))), GRAVOU);
    assert_eq!(m.fazer(Alvo::Perfil, Operacao::IrParaPerfil(2)), GRAVOU);
    assert_eq!(m.gravar(0, Desfazer), GRAVOU);
}

#[test]
fn nome_acompanha_a_macro_do_app_e_some_se_mudar_fora() {
    let mut m = com_macros();
    m.ler_macros().unwrap();
    assert!(m.c.monitor.nomear_macro(0, "x").is_err(), "vazia");
    m.por_macro(1, &[7; 256]);
    m.ler_macros().unwrap();
    assert!(m.c.monitor.nomear_macro(1, "x").is_err(), "intocável");
    m.por_macro(0, A);
    m.copias_de_macro(vec![Some(crua(A))]);
    m.ler_macros().unwrap();
    m.c.monitor.nomear_macro(0, "  Assinatura ").unwrap();
    for ruim in ["a\nb".to_string(), "a".repeat(41)] {
        assert!(m.c.monitor.nomear_macro(0, &ruim).is_err());
    }
    assert_eq!(m.gravar(0, para(letra(5))), GRAVOU);
    assert_eq!(m.lida(0).nome.as_deref(), Some("Assinatura"));
    m.por_macro(0, &[1, 0, 7, 0x8A, 7, 10]);
    m.ler_macros().unwrap();
    assert_eq!(m.lida(0).nome, None);
}

/// Códigos e atrasos escolhidos para não aparecerem por acaso em outro número.
#[test]
fn o_conteudo_nao_sai_em_log_nem_em_erro() {
    let segredo = Macro { repeticoes: 23456, eventos: toque(0x5D, 54321).to_vec() };
    let vaza = |t: &str| ["23456", "54321", "93", "5D", "D4", "A0 5B"].iter().any(|n| t.contains(n));
    let mut m = com_macros();
    let pedido = Operacao::Macro(PedidoDeMacro { indice: 0, acao: para(segredo.clone()) });
    assert!(!vaza(&format!("{pedido:?}")));
    assert_eq!(m.gravar(0, para(segredo.clone())), GRAVOU);
    let e = m.c.atual();
    assert!(serde_json::to_string(&e).unwrap().contains("54321"), "a tela recebe");
    let log = e.para_o_log();
    assert!(!log.contains("54321") && log.contains("\"macros\":null"));
    assert!(!format!("{:?}", e.macros).contains("54321"));
    let mut erros = vec![];
    m.k.ajustar(|e| e.ao_gravar_macro = Some(|q| q[12] = 7));
    erros.push(m.gravar(0, para(letra(5))));
    erros.push(m.gravar(0, para(segredo)));
    erros.push(m.sem_ler_macros(0, para(uma_vez(toque(0x5D, 0).to_vec()))));
    for r in erros {
        let e = r.unwrap_err();
        assert!(!vaza(&format!("{e:?} {}", serde_json::to_string(&e).unwrap())), "{e:?}");
    }
}

#[test]
fn formato_que_a_tela_recebe() {
    let json = |v: &ErroGravacao| serde_json::to_value(v).unwrap();
    let usos = vec![Uso { onde: "teclas1".into(), indice: 90, tipo: 0 }];
    assert_eq!(
        json(&ErroGravacao::MacroEmUso { usos }),
        serde_json::json!({"tipo": "macroEmUso", "usos": [{"onde": "teclas1", "indice": 90, "tipo": 0}]})
    );
    assert_eq!(json(&ErroGravacao::MacroPendente { indice: 3 }), serde_json::json!({"tipo": "macroPendente", "indice": 3}));
    let sem = ErroGravacao::SemCopia { motivo: FaltaDaCopia::Nenhuma, perfil: None };
    assert_eq!(json(&sem), serde_json::json!({"tipo": "semCopia", "motivo": "nenhuma", "perfil": null}));
    let mut m = com_macros();
    m.por_macro(0, A);
    m.ler_macros().unwrap();
    let macros = serde_json::to_value(m.c.atual()).unwrap()["macros"].clone();
    assert_eq!((macros["usosCompletos"].clone(), macros["progresso"].clone()), (true.into(), serde_json::Value::Null));
    assert_eq!(
        macros["itens"][0],
        serde_json::json!({
            "situacao": "editavel",
            "macro": {"repeticoes": 1, "eventos": [
                {"codigo": 4, "aperta": true, "atraso": 10}, {"codigo": 4, "aperta": false, "atraso": 10}]},
            "bytes": 4, "nome": null, "usos": [], "podeDesfazer": false, "podeVoltar": false
        })
    );
}

#[test]
fn outra_macro_que_muda_junto_nao_passa() {
    let mut m = com_macros();
    m.k.ajustar(|e| e.macro_atinge_outra = true);
    let r = m.gravar(0, para(letra(4)));
    let mensagem = "Outra macro mudou junto: 6".into();
    assert_eq!(r, Err(ErroGravacao::Incerto { cabo_saiu: false, causa: None, mensagem }));
    assert!(m.pendente());
}

/// Voltar à anterior também pode parar no meio. Se o índice não é provado, ler o que
/// já se lia antes não confirma nada.
#[test]
fn pendencia_sem_mudanca_so_sai_de_indice_provado() {
    for provada in [false, true] {
        let mut m = com_macros();
        m.por_macro(1, A);
        if !provada {
            m.c.monitor.gravacoes.macros_provadas = vec![0];
        }
        let p = Pendencia { id: ID_SUPORTADO, indice: 1, antes: crua(A), nova: crua(A) };
        m.c.monitor.gravacoes.originais.macros.trocar_pendencia(Some(p)).unwrap();
        m.ler_macros().unwrap();
        assert_eq!(m.pendente(), !provada);
    }
}

#[test]
fn depois_de_uma_parada_o_mesmo_canal_volta_a_ler() {
    let k = Simulado::cabo();
    k.ajustar(|e| e.macro_cai_na_pagina = Some(1));
    let mut t = Cabo::novo(Box::new(k.clone()), Rc::new(RelogioSimulado::default()), Rc::new(|| false));
    let m = montar(&longa()).unwrap();
    assert!(matches!(t.gravar_macro(0, &m, None, |_| {}), Err(MacroParada::NadaSaiu(Erro::ComandoBloqueado(0x0B)))) , "sem 8F");
    t.consultar(leitura::CMD_IDENTIFICACAO).unwrap();
    assert!(matches!(t.gravar_macro(0, &m, None, |_| {}), Err(MacroParada::NoMeio(_))));
    k.ajustar(|e| (e.envios_ate_desconectar, e.macro_cai_na_pagina) = (None, None));
    t.consultar(leitura::CMD_IDENTIFICACAO).unwrap();
}

const SCRLK: u8 = 90;
const ITENS: usize = 24;

fn com_teclas() -> Mesa {
    let mut m = com_macros();
    let atual = m.no_teclado(0);
    m.copias(vec![atual]);
    m
}

fn resposta(r: &Lida) -> Option<Result<(), ErroGravacao>> {
    r.lock().unwrap().clone()
}

#[test]
fn luz_passa_no_meio_da_leitura_sem_recomecar() {
    let mut m = com_macros();
    m.por_macro(15, A);
    let r = m.pedir_macros();
    assert_eq!(m.andamento(), Some(0));
    m.itens(10);
    assert_eq!(m.fazer(Alvo::Principal, testes_gravacao::brilho(2)), GRAVOU);
    m.c.ciclos(2);
    assert_eq!((m.andamento(), m.c.atual().macros), (Some(10), None), "nada pela metade na tela");
    m.itens(ITENS - 11);
    assert_eq!((m.andamento(), resposta(&r)), (Some(ITENS - 1), None));
    m.itens(1);
    assert_eq!((m.andamento(), resposta(&r)), (None, Some(Ok(()))));
    assert_eq!(m.situacao(15), SituacaoDaMacro::Editavel);
    let n = m.k.enviados().len();
    m.itens(3);
    assert_eq!(m.k.enviados().len(), n);
}

#[test]
fn tecla_gravada_no_meio_recomeca_e_o_uso_sai_certo() {
    let mut m = com_teclas();
    m.c.monitor.gravacoes.tipos_de_macro = vec![0];
    m.por_macro(0, A);
    m.copias_de_macro(vec![Some(crua(A))]);
    m.ler_macros().unwrap();
    let r = m.pedir_macros();
    // As teclas do perfil 1 já foram lidas.
    m.itens(18);
    assert_eq!(m.tecla(1, SCRLK, teclas::AcaoDeTecla::Mudar("09000000".into())), GRAVOU);
    assert_eq!(m.lida(0).usos.len(), 1, "a leitura anterior continua na tela, em dia");
    m.itens(1);
    assert_eq!(m.andamento(), Some(1));
    m.itens(ITENS - 1);
    assert_eq!(resposta(&r), Some(Ok(())));
    assert_eq!(m.lida(0).usos, [Uso { onde: "teclas1".into(), indice: SCRLK, tipo: 0 }]);
}

#[test]
fn tecla_comum_gravada_no_meio_tambem_recomeca() {
    let mut m = com_teclas();
    m.pedir_macros();
    m.itens(5);
    assert_eq!(m.tecla(1, SCRLK, teclas::AcaoDeTecla::Mudar("00002900".into())), GRAVOU);
    m.itens(1);
    assert_eq!(m.andamento(), Some(1));
}

#[test]
fn macro_gravada_no_meio_recomeca() {
    let mut m = com_macros();
    m.ler_macros().unwrap();
    let r = m.pedir_macros();
    m.itens(5);
    assert_eq!(m.sem_ler_macros(0, para(letra(4))), GRAVOU);
    assert_eq!(m.sem_ler_macros(0, para(letra(5))), GRAVOU);
    m.itens(1);
    assert_eq!(m.andamento(), Some(1));
    m.itens(ITENS - 1);
    assert_eq!((resposta(&r), m.lida(0).conteudo), (Some(Ok(())), Some(letra(5))));

    // Uma que não conferiu também conta.
    let mut m = com_macros();
    m.ler_macros().unwrap();
    m.pedir_macros();
    m.itens(5);
    m.k.ajustar(|e| e.ao_gravar_macro = Some(|q| q[10] = 9));
    assert!(matches!(m.sem_ler_macros(0, para(letra(4))), Err(ErroGravacao::Incerto { .. })));
    m.itens(1);
    assert_eq!(m.andamento(), Some(1));
    m.itens(ITENS - 1);
    assert_eq!(m.situacao(0), SituacaoDaMacro::Incompleta);
}

#[test]
fn com_releitura_marcada_a_leitura_espera_e_recomeca() {
    let mut m = com_macros();
    let r = m.pedir_macros();
    m.itens(ITENS - 1);
    m.c.monitor.cabos[0].reler = true;
    assert!(!m.c.monitor.lendo_macros(), "a thread volta a esperar o passo");
    let n = m.k.enviados().len();
    m.itens(3);
    assert_eq!((m.k.enviados().len(), resposta(&r)), (n, None));
    m.c.ciclos(1);
    m.itens(1);
    assert_eq!(m.andamento(), Some(1));
    m.itens(ITENS - 1);
    assert_eq!(resposta(&r), Some(Ok(())));
}

#[test]
fn perfil_trocado_no_meio_recomeca() {
    let mut m = com_macros();
    let r = m.pedir_macros();
    m.itens(17);
    assert_eq!(m.fazer(Alvo::Perfil, Operacao::IrParaPerfil(3)), GRAVOU);
    m.itens(1);
    assert_eq!(m.andamento(), Some(1), "pelo app");
    m.itens(4);
    m.k.ajustar(|e| {
        e.perfil = 0;
        e.avisos_soltos = vec![[1, 0]];
    });
    m.itens(1);
    m.c.ciclos(3);
    m.itens(1);
    assert_eq!(m.andamento(), Some(1), "por Fn");
    m.itens(ITENS - 1);
    assert_eq!(resposta(&r), Some(Ok(())));
}

/// Antes de gravar, o app relê. Se ali a macro ou a tecla já é outra, quem mudou foi
/// outro programa, e o que a leitura tinha trazido é de antes.
#[test]
fn mudanca_de_fora_achada_no_meio_recomeca() {
    for tecla in [false, true] {
        let mut m = com_teclas();
        m.ler_macros().unwrap();
        m.pedir_macros();
        m.itens(18);
        if tecla {
            m.k.ajustar(|e| e.por_tecla(0, SCRLK, [9, 0, 7, 0]));
        } else {
            m.por_macro(0, A);
        }
        assert!(m.sem_ler_macros(if tecla { 7 } else { 0 }, para(letra(5))).is_err());
        assert_eq!(m.gravacoes(), 0);
        m.itens(ITENS);
        assert_eq!(m.andamento(), None);
        if tecla { assert_eq!(m.lida(7).usos.len(), 1) } else { assert_eq!(m.lida(0).conteudo, Some(letra(4))) }
    }
}

#[test]
fn cabo_que_sai_no_meio_encerra_a_leitura() {
    // Entre dois itens.
    let mut m = com_macros();
    let r = m.pedir_macros();
    m.itens(6);
    m.c.barramento.desplugar("k");
    m.c.ciclos(1);
    m.itens(1);
    assert!(matches!(resposta(&r), Some(Err(ErroGravacao::SemResposta { .. }))));
    assert_eq!((m.andamento(), m.c.atual().macros), (None, None));

    // No meio de um, e religado depois: a próxima começa do zero.
    let mut m = com_macros();
    let r = m.pedir_macros();
    m.itens(6);
    m.k.ajustar(|e| e.envios_ate_desconectar = Some(3));
    m.itens(1);
    assert!(matches!(resposta(&r), Some(Err(ErroGravacao::SemResposta { .. }))));
    m.k.ajustar(|e| e.envios_ate_desconectar = None);
    m.c.ciclos(4);
    let r = m.pedir_macros();
    m.itens(1);
    assert_eq!(m.andamento(), Some(1));
    m.itens(ITENS - 1);
    assert_eq!(resposta(&r), Some(Ok(())));
}

#[test]
fn pedidos_juntos_esperam_a_mesma_leitura() {
    let mut m = com_macros();
    let a = m.pedir_macros();
    m.itens(20);
    let b = m.pedir_macros();
    assert_eq!(m.andamento(), Some(20));
    m.itens(4);
    assert_eq!((resposta(&a), resposta(&b)), (Some(Ok(())), Some(Ok(()))));
}

#[test]
fn leitura_que_nao_para_de_recomecar_desiste() {
    let mut m = com_macros();
    let r = m.pedir_macros();
    for _ in 0..INICIOS_MAX {
        assert_eq!(resposta(&r), None);
        m.itens(3);
        m.c.monitor.reler();
    }
    m.itens(1);
    assert!(matches!(resposta(&r), Some(Err(ErroGravacao::SemResposta { .. }))));
    assert_eq!(m.ler_macros(), Ok(()));
}

#[test]
fn a_thread_so_espera_quando_nao_ha_o_que_ler() {
    let mut m = com_macros();
    let passo = m.c.relogio.agora() + CICLO;
    assert_eq!(m.c.monitor.espera(passo), CICLO);
    m.pedir_macros();
    assert_eq!(m.c.monitor.espera(passo), Duration::ZERO);
    m.c.monitor.cabos[0].reler = true;
    assert_eq!(m.c.monitor.espera(passo), CICLO, "sem girar em falso até a releitura");
}

#[test]
fn copia_e_macros_ao_mesmo_tempo_com_a_luz_no_meio() {
    let mut m = com_macros();
    m.por_macro(15, A);
    let r = m.pedir_macros();
    let (tx, copia) = channel();
    m.c.monitor.pedir_copia(crate::monitor::copia::Finalidade::Criar, Box::new(move |x| tx.send(x).unwrap()));
    let (mut pedidos, inicio) = (0, m.c.relogio.agora());
    while m.c.monitor.copiando() || m.c.monitor.lendo_macros() {
        if m.respostas.lock().unwrap().len() == pedidos {
            m.pedir(Alvo::Principal, testes_gravacao::brilho(1 + pedidos as u8 % 2));
            pedidos += 1;
        }
        m.c.monitor.atender_gravacoes();
        m.c.monitor.continuar_copia();
        m.c.monitor.continuar_macros();
    }
    let (enviadas, segundos) = (m.gravacoes(), (m.c.relogio.agora() - inicio).as_secs() as usize);
    assert!(enviadas > 3 && enviadas <= segundos + 1, "{enviadas} gravações em {segundos} s");
    assert!(m.respostas.lock().unwrap().iter().all(|(_, x)| *x == GRAVOU));
    assert_eq!(resposta(&r), Some(Ok(())));
    assert_eq!(m.situacao(15), SituacaoDaMacro::Editavel);
    let copia = copia.try_recv().unwrap().unwrap();
    assert!(copia.itens.iter().all(|(_, d)| matches!(d, crate::copia::Dado::Lido(_))));
}

/// O pedido esperava a sua vez quando a leitura trocou o que a tela mostrava. Quem
/// pediu olhava para a macro de antes.
#[test]
fn pedido_feito_antes_do_resultado_nao_vale_para_uma_macro_que_mudou() {
    for (mudou, pela_leitura) in [(true, true), (false, true), (true, false)] {
        let mut m = com_teclas();
        m.c.monitor.gravacoes.tipos_de_macro = vec![0];
        m.por_macro(0, A);
        m.copias_de_macro(vec![Some(crua(A)), Some(MacroCrua::vazia())]);
        m.ler_macros().unwrap();
        if mudou {
            m.por_macro(0, &[]);
        }
        m.c.monitor.ler_teclas(1, Box::new(|r| r.unwrap()));
        let r = m.pedir_macros();
        m.itens(ITENS - 1);
        m.pedir(Alvo::Macro, Operacao::Macro(PedidoDeMacro { indice: 0, acao: para(letra(5)) }));
        if pela_leitura {
            m.itens(1);
            assert_eq!(resposta(&r), Some(Ok(())));
        } else {
            // Uma tecla que a usaria a relê antes, e a recusa dela não basta.
            let acao = teclas::AcaoDeTecla::Mudar("09000000".into());
            m.pedir(Alvo::Tecla, Operacao::Tecla(teclas::PedidoDeTecla { perfil: 1, indice: SCRLK, acao }));
        }
        m.c.relogio.esperar(CICLO);
        m.c.monitor.atender_gravacoes();
        let x = m.respostas.lock().unwrap().pop().unwrap().1;
        if mudou {
            assert!(matches!(x, Err(ErroGravacao::SemResposta { .. })), "{x:?}");
        } else {
            assert_eq!(x, GRAVOU);
        }
        assert_eq!(m.gravacoes() > 0, !mudou);
    }
}

#[test]
fn tecla_pedida_para_uma_macro_que_mudou_nao_e_gravada() {
    let mut m = com_teclas();
    m.c.monitor.gravacoes.tipos_de_macro = vec![0];
    m.ler_macros().unwrap();
    assert_eq!(m.tecla(1, SCRLK, teclas::AcaoDeTecla::Mudar("00002900".into())), GRAVOU);
    m.por_macro(0, A);
    m.pedir_macros();
    m.itens(ITENS - 1);
    let antes = m.gravacoes();
    for v in ["09000000", "00002a00"] {
        let acao = teclas::AcaoDeTecla::Mudar(v.into());
        m.pedir(Alvo::Tecla, Operacao::Tecla(teclas::PedidoDeTecla { perfil: 1, indice: SCRLK, acao }));
    }
    m.itens(1);
    m.c.relogio.esperar(CICLO);
    m.c.monitor.atender_gravacoes();
    let x = m.respostas.lock().unwrap().clone();
    assert!(matches!(x[x.len() - 2].1, Err(ErroGravacao::SemResposta { .. })));
    assert_eq!((&x[x.len() - 1].1, m.gravacoes()), (&GRAVOU, antes + 1), "a outra tecla não toca a macro");
}

/// Pela thread. Ela para em `publicar` até o pedido estar na fila, e assim a ordem
/// não depende da velocidade do computador.
#[test]
fn pela_thread_a_luz_passa_entre_dois_itens_e_fechar_responde() {
    let caminho = crate::originais::testes::caminho_de_teste();
    let barramento = || {
        let b = crate::simulado::BarramentoSimulado::default();
        b.plugar("k", &Simulado::cabo());
        b
    };
    let feitos = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let (chegou, parada) = channel();
    let (seguir, segue) = channel::<()>();
    let agora = feitos.clone();
    let publicar = move |e: &Estado| {
        let n = e.leitura_das_macros.as_ref().map_or(0, |a| a.feitos);
        if agora.swap(n, Ordering::SeqCst) != n && (n == 2 || n == 3) {
            chegou.send(n).unwrap();
            segue.recv().unwrap();
        }
    };
    let c = iniciar_com(barramento, caminho.parent().unwrap().into(), SemCopias, publicar).unwrap();
    let (tx, rx) = channel();
    let das_macros = tx.clone();
    c.ler_macros(Box::new(move |r| das_macros.send(("macros", r.is_ok(), 0)).unwrap()));
    // Só para o teste não ficar preso se a thread parar.
    let limite = Duration::from_secs(120);
    assert_eq!(parada.recv_timeout(limite), Ok(2));
    c.gravar(Alvo::Principal, testes_gravacao::brilho(2), Box::new(move |r| {
        tx.send(("luz", r.is_ok(), feitos.load(Ordering::SeqCst))).unwrap();
    }));
    seguir.send(()).unwrap();
    assert_eq!(rx.recv_timeout(limite), Ok(("luz", true, 2)), "antes do item seguinte");

    assert_eq!(parada.recv_timeout(limite), Ok(3));
    // O mesmo que `encerrar`, sem o prazo dele.
    c.parar.store(true, Ordering::Relaxed);
    c.pedidos.send(Pedido::Encerrar).unwrap();
    seguir.send(()).unwrap();
    assert_eq!(rx.recv_timeout(limite), Ok(("macros", false, 0)));
    c.thread.join().unwrap();
    crate::originais::testes::apagar(&caminho);
}
