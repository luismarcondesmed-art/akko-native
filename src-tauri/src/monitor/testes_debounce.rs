//! F35 com canal simulado. O que é igual ao sono está em testes_sono.rs.
use super::gravacao::*;
use super::testes_gravacao::{GRAVOU, JA_ESTAVA, Mesa, mesa};
use super::*;
use Alvo::Debounce as DEBOUNCE;
use Operacao::{Desfazer, MudarDebounce, VoltarAoOriginal};

fn liberada() -> Mesa {
    mesa()
}

impl Mesa {
    fn debounce_na_tela(&self) -> u8 {
        self.c.atual().configuracao.unwrap().debounce.unwrap()
    }
}

#[test]
fn fora_da_lista_nao_grava() {
    let mut m = mesa();
    m.c.monitor.gravacoes.liberadas.clear();
    let bloqueada = Err(ErroGravacao::Bloqueada { motivo: MotivoBloqueio::NaoLiberada });
    for op in [MudarDebounce(1), Desfazer, VoltarAoOriginal] {
        assert_eq!(m.fazer(DEBOUNCE, op), bloqueada);
    }
    assert!(m.k.enviados().is_empty());
}

#[test]
fn grava_uma_vez_confere_desfaz_e_volta() {
    let mut m = liberada();
    for op in [Desfazer, VoltarAoOriginal] {
        assert_eq!(m.fazer(DEBOUNCE, op), Err(ErroGravacao::SemVolta));
    }
    assert_eq!(m.fazer(DEBOUNCE, MudarDebounce(5)), GRAVOU);
    assert_eq!(m.k.enviados(), [0x8F, 0x86, 0x06, 0x86]);
    m.k.ajustar(|e| assert_eq!(e.gravacoes[0][..8], [6, 5, 0, 0, 0, 0, 0, 0xF4]));
    let g = m.c.atual().gravacao;
    assert_eq!((m.debounce_na_tela(), g.pode_desfazer, g.original.debounce), (5, vec![DEBOUNCE], Some(3)));
    assert_eq!(m.fazer(DEBOUNCE, MudarDebounce(5)), JA_ESTAVA);
    assert_eq!(m.fazer(DEBOUNCE, MudarDebounce(1)), GRAVOU);
    assert_eq!(m.fazer(DEBOUNCE, Desfazer), GRAVOU);
    assert_eq!(m.debounce_na_tela(), 5);
    assert_eq!(m.fazer(DEBOUNCE, VoltarAoOriginal), GRAVOU);
    assert_eq!((m.debounce_na_tela(), m.gravacoes()), (3, 4));
    // Mudou por outro programa.
    m.k.ajustar(|e| e.debounce[1] = 9);
    assert_eq!(m.fazer(DEBOUNCE, Desfazer), Err(ErroGravacao::MudouNoTeclado));
}

#[test]
fn recusa_o_que_nao_conhece() {
    let mut m = liberada();
    for v in [0, 11] {
        assert!(matches!(m.fazer(DEBOUNCE, MudarDebounce(v)), Err(ErroGravacao::Recusado { .. })), "{v}");
    }
    for (i, v) in [(1, 11), (2, 1), (40, 1)] {
        let mut m = liberada();
        m.k.ajustar(|e| e.debounce[i] = v);
        assert!(matches!(m.fazer(DEBOUNCE, MudarDebounce(1)), Err(ErroGravacao::Recusado { .. })), "byte {i}");
        assert_eq!(m.gravacoes(), 0);
    }
    // Só o eco do pedido.
    m.k.ajustar(|e| e.debounce = crate::protocolo::quadro::montar(0x86, &[], crate::protocolo::quadro::Checksum::Bit7));
    assert!(matches!(m.fazer(DEBOUNCE, MudarDebounce(1)), Err(ErroGravacao::SemResposta { .. })));
    assert_eq!(m.gravacoes(), 0);
}

#[test]
fn valor_diferente_nao_confere_e_nao_e_regravado() {
    let mut m = liberada();
    m.k.ajustar(|e| e.ao_gravar_debounce = Some(|q| q[1] = 2));
    assert_eq!(m.fazer(DEBOUNCE, MudarDebounce(1)), Err(ErroGravacao::NaoConferiu { lido: Lido::Debounce { debounce: 2 } }));
    assert_eq!((m.gravacoes(), m.debounce_na_tela()), (1, 2));
    let g = m.c.atual().gravacao;
    assert!(g.pode_desfazer.is_empty() && g.original.debounce == Some(3), "ainda há volta");
}

#[test]
fn original_sobrevive_ao_reinicio() {
    let c = crate::originais::testes::caminho_de_teste();
    let mut o = Originais::abrir(c.clone());
    let mut outra = crate::simulado::captura("86");
    o.guardar_debounce(3095, &outra).unwrap();
    outra[1] = 9;
    o.guardar_debounce(3095, &outra).unwrap();
    let o = Originais::abrir(c.clone());
    assert_eq!((o.debounce(3095), o.debounce(1), o.sono(3095)), (Some(3), None, None));
    crate::originais::testes::apagar(&c);
}

#[test]
fn formato_combinado_com_a_tela() {
    assert_eq!(Alvo::from(serde_json::from_str::<AlvoComVolta>(r#""debounce""#).unwrap()), DEBOUNCE);
    let e = ErroGravacao::NaoConferiu { lido: Lido::Debounce { debounce: 2 } };
    assert_eq!(serde_json::to_value(e).unwrap(), serde_json::json!({"tipo": "naoConferiu", "lido": {"debounce": 2}}));
}
