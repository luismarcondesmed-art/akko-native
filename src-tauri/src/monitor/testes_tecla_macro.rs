//! F18 com canal simulado. Regras em docs/contratos/F18.md.
use super::gravacao::*;
use super::macros::*;
use super::teclas::*;
use super::testes_gravacao::{GRAVOU, JA_ESTAVA, Mesa};
use super::testes_macros::{com_macros, letra, para as macro_para};
use super::testes_teclas::para;
use super::*;
use crate::originais::macros::Pendencia;
use crate::protocolo::macros::testes::{crua, toques, uma_vez};
use crate::protocolo::tecla::{INDICE_DA_FN, Valor};
use AcaoDeTecla::{Desfazer, Restaurar, VoltarAoOriginal};

const SCRLK: u8 = 90;
const SCRLK_DE_FABRICA: Valor = [0, 0, 0x47, 0];
const ESC: Valor = [0, 0, 0x29, 0];
const TOCA_A_0: Valor = [9, 0, 0, 0];
const A: &[u8] = &[1, 0, 4, 0x8A, 4, 10];
const B: &[u8] = &[1, 0, 5, 0x8A, 5, 10];
const NAO_LIBERADA: Resultado = Err(ErroGravacao::Bloqueada { motivo: MotivoBloqueio::NaoLiberada });

fn com_a_na_macro_0() -> Mesa {
    let mut m = com_macros();
    m.c.monitor.gravacoes.tipos_de_macro = vec![0, 1, 2];
    m.por_macro(0, A);
    let atual = m.no_teclado(0);
    m.copias(vec![atual]);
    m.copias_de_macro(vec![Some(crua(A))]);
    m.ler_macros().unwrap();
    m
}

fn recusado(r: &Resultado) -> bool {
    matches!(r, Err(ErroGravacao::Recusado { .. }))
}

#[test]
fn nenhum_tipo_nasce_liberado() {
    assert!(TIPOS_DE_MACRO_LIBERADOS.is_empty(), "só depois do teste no aparelho");
    // Só o índice, ou só o tipo, não basta.
    for (tipos, indices) in [(vec![], vec![0]), (vec![0], vec![]), (vec![1], vec![0]), (vec![0], vec![1])] {
        let mut m = com_a_na_macro_0();
        let g = &mut m.c.monitor.gravacoes;
        (g.tipos_de_macro, g.macros_liberadas) = (tipos, indices);
        assert_eq!(m.tecla(1, SCRLK, para(TOCA_A_0)), NAO_LIBERADA);
        assert!(m.k.enviados().is_empty());
        // As outras trocas continuam.
        assert_eq!(m.tecla(1, SCRLK, para(ESC)), GRAVOU);
        assert_eq!(m.tecla(1, SCRLK, para([0, 0xE0, 6, 0])), GRAVOU);
    }
}

#[test]
fn atribui_confere_e_volta() {
    let mut m = com_a_na_macro_0();
    assert_eq!(m.tecla(1, SCRLK, para(TOCA_A_0)), GRAVOU);
    m.k.ajustar(|e| assert_eq!(e.gravacoes[0][..12], [0x0A, 0, 0x5A, 0, 0, 1, 0, 0x9A, 9, 0, 0, 0]));
    // A macro é lida antes e depois.
    let enviados = m.k.enviados();
    let g = enviados.iter().position(|c| *c == 0x0A).unwrap();
    assert!(enviados[..g].contains(&0x8B) && enviados[g..].contains(&0x8B));
    assert_eq!(enviados[g - 1], 0x8F);
    assert_eq!(m.lida(0).usos, [Uso { onde: "teclas1".into(), indice: SCRLK, tipo: 0 }], "sem reler as macros");
    assert_eq!(m.tecla(1, SCRLK, para(TOCA_A_0)), JA_ESTAVA);
    // Em uso: não pode ser trocada até a tecla deixar de apontar.
    assert!(matches!(m.gravar(0, macro_para(letra(5))), Err(ErroGravacao::MacroEmUso { .. })));

    assert_eq!(m.tecla(1, SCRLK, Desfazer), GRAVOU);
    assert_eq!(m.no_teclado(0)[SCRLK as usize], SCRLK_DE_FABRICA);
    assert_eq!(m.tecla(1, SCRLK, Desfazer), GRAVOU, "e outra vez para a macro");
    assert_eq!(m.tecla(1, SCRLK, para([9, 2, 0, 0])), GRAVOU);
    assert_eq!(m.tecla(1, SCRLK, VoltarAoOriginal), GRAVOU);
    assert_eq!(m.tecla(1, SCRLK, para([9, 1, 0, 0])), GRAVOU);
    assert_eq!(m.tecla(1, SCRLK, Restaurar), GRAVOU);
    assert_eq!(m.no_teclado(0)[SCRLK as usize], SCRLK_DE_FABRICA);
    assert_eq!(m.gravar(0, macro_para(letra(5))), GRAVOU);
}

#[test]
fn so_uma_macro_conferida_pode_ir_para_a_tecla() {
    let presa: &[u8] = &[1, 0, 4, 0x8A];
    for (b, motivo) in [(&[][..], "vazia"), (&[7; 256], "sem fim"), (presa, "tecla presa"), (&[1, 0], "sem eventos")] {
        let mut m = com_a_na_macro_0();
        m.por_macro(0, b);
        m.ler_macros().unwrap();
        assert!(recusado(&m.tecla(1, SCRLK, para(TOCA_A_0))), "{motivo}");
        assert_eq!(m.gravacoes(), 0);
    }
    let mut m = com_a_na_macro_0();
    for v in [[9, 0, 16, 0], [9, 3, 0, 0], [9, 0, 0, 1]] {
        assert!(recusado(&m.tecla(1, SCRLK, para(v))), "{v:02X?}");
    }
    assert!(recusado(&m.tecla(1, INDICE_DA_FN, para(TOCA_A_0))));
    m.c.monitor.gravacoes.macros_provadas = vec![];
    assert!(recusado(&m.tecla(1, SCRLK, para(TOCA_A_0))), "leitura não provada");
    assert_eq!(m.gravacoes(), 0);
    // O movimento do mouse só é lido, mas pode ser usado.
    let mut m = com_a_na_macro_0();
    m.por_macro(0, &[1, 0, 0xF9, 5, 1, 1]);
    m.ler_macros().unwrap();
    assert_eq!(m.tecla(1, SCRLK, para(TOCA_A_0)), GRAVOU);
}

#[test]
fn macro_diferente_da_tela_nao_e_atribuida() {
    let mut m = com_a_na_macro_0();
    m.por_macro(0, B);
    assert_eq!(m.tecla(1, SCRLK, para(TOCA_A_0)), Err(ErroGravacao::MudouNoTeclado));
    assert_eq!(m.gravacoes(), 0);
    assert_eq!(m.lida(0).conteudo, Some(letra(5)), "a tela já mostra a nova");
    assert_eq!(m.tecla(1, SCRLK, para(TOCA_A_0)), GRAVOU);
    // Sem as macros lidas não há o que comparar.
    let mut m = com_a_na_macro_0();
    m.c.monitor.reler();
    assert_eq!(m.tecla(1, SCRLK, para(TOCA_A_0)), Err(ErroGravacao::MudouNoTeclado));
}

#[test]
fn com_pendencia_nenhuma_tecla_recebe_macro() {
    let mut m = com_a_na_macro_0();
    assert_eq!(m.tecla(1, SCRLK, para(TOCA_A_0)), GRAVOU);
    assert_eq!(m.tecla(1, SCRLK, para(ESC)), GRAVOU);
    // A pendência é de outra macro.
    let p = Pendencia { id: ID_SUPORTADO, indice: 3, antes: crua(A), nova: crua(B) };
    m.c.monitor.gravacoes.originais.macros.trocar_pendencia(Some(p)).unwrap();
    m.k.limpar();
    let presa = Err(ErroGravacao::MacroPendente { indice: 3 });
    for acao in [para(TOCA_A_0), Desfazer] {
        assert_eq!(m.tecla(1, SCRLK, acao), presa);
    }
    m.c.ciclos(1);
    assert!(m.lidas().pode_desfazer.is_empty());
    assert_eq!(m.gravacoes(), 2);
    assert_eq!(m.tecla(1, SCRLK, para([0, 0, 0x2A, 0])), GRAVOU, "tirar e trocar por outra função pode");
}

#[test]
fn a_volta_para_a_macro_exige_que_ela_seja_a_mesma() {
    let mut m = com_a_na_macro_0();
    m.k.ajustar(|e| e.por_tecla(0, SCRLK, TOCA_A_0));
    let atual = m.no_teclado(0);
    m.copias(vec![atual]);
    assert_eq!(m.tecla(1, SCRLK, para(ESC)), GRAVOU);
    assert_eq!((m.lidas().pode_desfazer, m.lidas().pode_voltar), (vec![SCRLK], vec![SCRLK]));
    m.por_macro(0, B);
    for acao in [Desfazer, VoltarAoOriginal] {
        let r = m.tecla(1, SCRLK, acao);
        assert_eq!(r, Err(ErroGravacao::Recusado { motivo: "A macro que estava nesta tecla mudou".into() }));
    }
    assert!(m.lidas().pode_desfazer.is_empty() && m.lidas().pode_voltar.is_empty());
    m.por_macro(0, A);
    for (acao, r) in [(VoltarAoOriginal, GRAVOU), (Desfazer, GRAVOU), (Desfazer, GRAVOU)] {
        assert_eq!(m.tecla(1, SCRLK, acao), r);
    }
    assert_eq!(m.no_teclado(0)[SCRLK as usize], TOCA_A_0);
}

#[test]
fn macro_que_o_app_nao_grava_na_tecla_pode_sair_mas_nao_volta() {
    for valor in [[9, 0, 16, 0], [9, 0, 5, 0]] {
        let mut m = com_a_na_macro_0();
        m.c.monitor.gravacoes.macros_liberadas = vec![0];
        m.por_macro(5, B);
        m.k.ajustar(|e| e.por_tecla(0, SCRLK, valor));
        let sem = Err(ErroGravacao::SemCopia { motivo: FaltaDaCopia::Antiga, perfil: Some(1) });
        assert_eq!(m.tecla(1, SCRLK, para(ESC)), sem);
        let atual = m.no_teclado(0);
        m.copias(vec![atual]);
        assert_eq!(m.tecla(1, SCRLK, para(ESC)), GRAVOU);
        assert!(m.lidas().pode_desfazer.is_empty() && m.lidas().pode_voltar.is_empty());
        for acao in [Desfazer, VoltarAoOriginal] {
            let r = m.tecla(1, SCRLK, acao);
            assert!(recusado(&r) || r == NAO_LIBERADA, "{r:?}");
        }
        assert_eq!(m.gravacoes(), 1);
    }
}

#[test]
fn macro_que_muda_durante_a_gravacao_e_avisada() {
    let mut m = com_a_na_macro_0();
    m.k.ajustar(|e| e.macro_muda_com_a_tecla = true);
    let lido = Lido::Tecla(TeclaLida { valor: "09000000".into(), outras: vec![], macro_mudou: true });
    assert_eq!(m.tecla(1, SCRLK, para(TOCA_A_0)), Err(ErroGravacao::NaoConferiu { lido }));
    assert_eq!(m.lidas().pode_desfazer, [SCRLK]);
    assert_eq!(m.tecla(1, SCRLK, Desfazer), GRAVOU);
    assert_eq!(m.no_teclado(0)[SCRLK as usize], SCRLK_DE_FABRICA);
}

#[test]
fn gravada_antes_e_atribuida_depois() {
    // O caminho da tela: gravar a macro, conferir e só então usar na tecla.
    let mut m = com_macros();
    m.c.monitor.gravacoes.tipos_de_macro = vec![0];
    let atual = m.no_teclado(0);
    m.copias(vec![atual]);
    assert_eq!(m.gravar(0, macro_para(uma_vez(toques(30, 10)))), GRAVOU);
    assert_eq!(m.tecla(1, SCRLK, para(TOCA_A_0)), GRAVOU);
    // E uma que parou no meio não chega à tecla.
    let mut m = com_macros();
    m.c.monitor.gravacoes.tipos_de_macro = vec![0];
    let atual = m.no_teclado(0);
    m.copias(vec![atual]);
    let r = m.cair_na_pagina(1, macro_para(uma_vez(toques(30, 10))));
    assert!(matches!(r, Err(ErroGravacao::Incerto { .. })));
    assert_eq!(m.tecla(1, SCRLK, para(TOCA_A_0)), Err(ErroGravacao::MacroPendente { indice: 0 }));
}
