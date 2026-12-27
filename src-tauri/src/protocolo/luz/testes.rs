use super::*;
use crate::simulado::captura;
use AlvoLuz::{Lateral, Principal};

const LIDA: Bytes = [1, 2, 4, 7, 0xFA, 0xFA, 0xFA];

fn com(m: MudancaLuz, atual: Bytes) -> Result<Bytes, String> {
    aplicar(Principal, &atual, &m, &mut Memoria::default())
}
fn modo(modo: u8) -> MudancaLuz {
    MudancaLuz { modo: Some(modo), ..Default::default() }
}
fn brilho(b: u8) -> MudancaLuz {
    MudancaLuz { brilho: Some(b), ..Default::default() }
}
fn cor(hex: &str) -> MudancaLuz {
    MudancaLuz { cor: Some(CorPedida::Fixa { hex: hex.into() }), ..Default::default() }
}

#[test]
fn vetores_do_contrato() {
    assert_eq!(bytes(&captura("87")), LIDA);
    let inicio = |b: Bytes| Principal.quadro(&b)[..9].to_vec();
    assert_eq!(inicio(LIDA), [0x07, 1, 2, 4, 7, 0xFA, 0xFA, 0xFA, 0xFC]);
    assert_eq!(inicio(com(brilho(3), LIDA).unwrap()), [0x07, 1, 2, 3, 7, 0xFA, 0xFA, 0xFA, 0xFD]);
    assert_eq!(inicio(com(modo(3), LIDA).unwrap()), [0x07, 3, 2, 4, 8, 0xFA, 0xFF, 0xFA, 0xF4]);
}

#[test]
fn cada_efeito_escolhivel_gera_um_quadro_valido() {
    let c = catalogo().principal;
    assert_eq!(c.efeitos.iter().filter(|e| e.escolhivel).count(), 21);
    for e in &c.efeitos {
        let r = com(modo(e.modo), LIDA);
        assert_eq!(r.is_ok(), e.escolhivel, "{}", e.nome);
        let Ok(b) = r else { continue };
        assert!(valida(Principal, &b), "{}", e.nome);
        assert_eq!((b[1], b[2]), (2, 4), "velocidade e brilho são mantidos");
        for o in &e.opcoes {
            let m = MudancaLuz { opcao: Some(o.codigo), ..modo(e.modo) };
            assert_eq!(com(m, LIDA).unwrap()[3] >> 4, o.codigo);
        }
    }
    assert_eq!(com(modo(4), LIDA).unwrap()[3], 0x27, "a onda começa na primeira opção");
}

#[test]
fn velocidade_e_invertida() {
    let m = |v| MudancaLuz { velocidade: Some(v), ..modo(2) };
    assert_eq!(com(m(4), LIDA).unwrap()[1], 0);
    assert_eq!(com(m(0), LIDA).unwrap()[1], 4);
    assert!(com(m(5), LIDA).is_err());
}

#[test]
fn recusa_o_que_o_efeito_nao_aceita() {
    let velocidade = MudancaLuz { velocidade: Some(1), ..Default::default() };
    let opcao = |o, m| MudancaLuz { opcao: Some(o), ..modo(m) };
    for m in [brilho(5), velocidade, modo(0), modo(20), modo(21), opcao(5, 13), opcao(0, 1), opcao(0, 4), opcao(2, 7)] {
        assert!(com(m.clone(), LIDA).is_err(), "{m:?}");
    }
    assert!(com(cor("#FF0000"), [3, 2, 4, 8, 0, 0, 0]).is_err(), "neon não tem cor");
    for hex in ["FF0000", "#FF00", "#GG0000", "#+F0000", "vermelho", "#ÿÿÿ"] {
        assert!(com(cor(hex), LIDA).is_err(), "{hex}");
    }
}

#[test]
fn cor_fixa_e_branco() {
    assert_eq!(com(cor("#12abFF"), LIDA).unwrap()[3..], [8, 0x12, 0xAB, 0xFF]);
    assert_eq!(com(cor("#FFFFFF"), LIDA).unwrap()[3..], [8, 0xFA, 0xFF, 0xFA]);
    let arco = MudancaLuz { cor: Some(CorPedida::ArcoIris), ..Default::default() };
    assert_eq!(com(arco, [1, 2, 4, 8, 1, 2, 3]).unwrap()[3..], [7, 1, 2, 3]);
}

#[test]
fn neon_devolve_a_ultima_cor() {
    let mut m = Memoria::default();
    let neon = aplicar(Principal, &[2, 1, 4, 8, 1, 2, 3], &modo(3), &mut m).unwrap();
    assert_eq!(neon, [3, 1, 4, 8, 0xFA, 0xFF, 0xFA]);
    assert_eq!(aplicar(Principal, &neon, &modo(2), &mut m).unwrap(), [2, 1, 4, 8, 1, 2, 3]);
    assert_eq!(com(modo(2), neon).unwrap()[3], 7, "sem valor guardado, arco-íris");
}

#[test]
fn cor_pronta_e_preservada_ate_a_cor_mudar() {
    let lida = [2, 1, 4, 3, 9, 9, 9];
    assert_eq!(com(brilho(1), lida).unwrap(), [2, 1, 1, 3, 9, 9, 9]);
    assert_eq!(com(modo(5), lida).unwrap()[3], 3);
    assert_eq!(com(cor("#010203"), lida).unwrap()[3], 8);
}

#[test]
fn efeitos_especiais_nao_aceitam_cor_e_nao_a_deixam() {
    let musica = [22, 0, 4, 0x14, 1, 2, 3];
    assert_eq!(com(brilho(2), musica).unwrap(), [22, 0, 2, 0x14, 1, 2, 3]);
    assert!(com(cor("#010203"), musica).is_err());
    assert!(com(MudancaLuz { opcao: Some(0), ..Default::default() }, musica).is_err());
    assert_eq!(com(modo(2), musica).unwrap(), [2, 0, 4, 8, 1, 2, 3]);
    assert_eq!(com(modo(2), [22, 0, 4, 0, 1, 2, 3]).unwrap()[3], 7);
    let por_tecla = [13, 0, 4, 0x20, 0, 0xC8, 0xC8];
    assert_eq!(com(brilho(2), por_tecla).unwrap(), [13, 0, 2, 0x20, 0, 0xC8, 0xC8]);
    assert_eq!(com(modo(2), por_tecla).unwrap()[3], 7, "a cor dele não é do usuário");
    let padrao = |o| MudancaLuz { opcao: Some(o), ..Default::default() };
    assert_eq!(com(padrao(4), por_tecla).unwrap(), [13, 0, 4, 0x40, 0, 0xC8, 0xC8]);
    assert!(com(padrao(5), por_tecla).is_err() && com(cor("#010203"), por_tecla).is_err());
}

#[test]
fn campo_lido_fora_da_faixa_so_sai_se_for_substituido() {
    let estranho = [2, 1, 9, 7, 0, 0, 0];
    assert!(com(modo(5), estranho).is_err());
    assert!(com(MudancaLuz::default(), estranho).is_ok(), "sem mudança não há o que recusar");
    assert!(com(brilho(4), estranho).is_ok());
    assert!(com(brilho(1), [2, 1, 4, 12, 0, 0, 0]).is_err());
    assert!(com(brilho(1), [99, 1, 4, 7, 0, 0, 0]).is_err());
    assert!(com(modo(2), [99, 1, 4, 7, 0, 0, 0]).is_ok());
}

#[test]
fn diferencas_sem_efeito_sao_iguais() {
    let eq = |a, b| equivalentes(Principal, &a, &b);
    assert!(eq(LIDA, [1, 2, 4, 7, 0, 0, 0]));
    assert!(eq([1, 2, 4, 8, 0xFA, 0xFF, 0xFA], [1, 2, 4, 8, 0xFF, 0xFF, 0xFF]));
    assert!(!eq([1, 2, 4, 8, 1, 2, 3], [1, 2, 4, 8, 1, 2, 4]));
    assert!(!eq(LIDA, [1, 2, 3, 7, 0xFA, 0xFA, 0xFA]));
    assert!(eq([3, 2, 4, 7, 1, 2, 3], [3, 2, 4, 8, 0, 0, 0]));
}

const LATERAL: Bytes = [4, 3, 4, 7, 0xFF, 0xFF, 0xFF];

fn na_lateral(m: MudancaLuz, atual: Bytes) -> Result<Bytes, String> {
    aplicar(Lateral, &atual, &m, &mut Memoria::default())
}

#[test]
fn vetores_da_lateral() {
    assert_eq!(bytes(&captura("88")), LATERAL);
    let inicio = |b: Bytes| Lateral.quadro(&b)[..9].to_vec();
    assert_eq!(inicio(LATERAL), [8, 4, 3, 4, 7, 0xFF, 0xFF, 0xFF, 0xE8]);
    assert_eq!(inicio(na_lateral(brilho(3), LATERAL).unwrap()), [8, 4, 3, 3, 7, 0xFF, 0xFF, 0xFF, 0xE9]);
    assert_eq!(inicio(na_lateral(modo(0), LATERAL).unwrap()), [8, 0, 0, 0, 8, 0xFA, 0xFF, 0xFA, 0xFC]);
}

#[test]
fn velocidade_da_lateral_e_direta() {
    let m = |v| MudancaLuz { velocidade: Some(v), ..Default::default() };
    assert_eq!(na_lateral(m(1), LATERAL).unwrap()[1], 1);
    assert!(na_lateral(m(4), LATERAL).is_err());
    assert!(na_lateral(MudancaLuz { velocidade: Some(1), ..modo(1) }, LATERAL).is_err(), "fixa");
}

#[test]
fn lateral_nao_tem_opcao_e_neon_nao_tem_cor() {
    assert!(na_lateral(MudancaLuz { opcao: Some(0), ..Default::default() }, LATERAL).is_err());
    assert!(na_lateral(modo(6), LATERAL).is_err());
    let neon = na_lateral(modo(3), LATERAL).unwrap();
    assert_eq!(neon, [3, 3, 4, 8, 0xFA, 0xFF, 0xFA]);
    assert!(na_lateral(cor("#010203"), neon).is_err());
}

#[test]
fn desligar_e_religar_devolve_a_luz_anterior() {
    let mut m = Memoria::default();
    let antes = [2, 3, 2, 8, 1, 2, 3];
    let apagada = aplicar(Lateral, &antes, &modo(0), &mut m).unwrap();
    assert_eq!(aplicar(Lateral, &apagada, &modo(2), &mut m.clone()).unwrap(), antes);
    assert_eq!(aplicar(Lateral, &apagada, &modo(4), &mut m.clone()).unwrap(), [4, 3, 2, 8, 1, 2, 3]);
    let com_brilho = MudancaLuz { brilho: Some(1), ..modo(2) };
    assert_eq!(aplicar(Lateral, &apagada, &com_brilho, &mut m).unwrap(), [2, 3, 1, 8, 1, 2, 3]);
}

#[test]
fn religar_do_neon_devolve_a_cor_de_antes_dele() {
    let mut m = Memoria::default();
    let neon = aplicar(Lateral, &[2, 3, 2, 8, 1, 2, 3], &modo(3), &mut m).unwrap();
    let apagada = aplicar(Lateral, &neon, &modo(0), &mut m).unwrap();
    assert_eq!(aplicar(Lateral, &apagada, &modo(4), &mut m).unwrap(), [4, 3, 2, 8, 1, 2, 3]);
}

#[test]
fn religar_sem_saber_como_estava_usa_o_padrao_do_site() {
    for modo_novo in 1..=5 {
        let b = na_lateral(modo(modo_novo), APAGADA).unwrap();
        assert!(valida(Lateral, &b));
        assert_eq!((b[1], b[2]), (1, 4));
        assert_eq!(b[3], if modo_novo == 3 { 8 } else { 7 });
    }
}

#[test]
fn desligada_nao_aceita_mais_nada() {
    let apagada_pelo_teclado = [0, 2, 3, 7, 1, 2, 3];
    assert!(na_lateral(brilho(3), APAGADA).is_err());
    assert!(na_lateral(MudancaLuz { brilho: Some(1), ..modo(0) }, LATERAL).is_err());
    assert_eq!(na_lateral(modo(0), apagada_pelo_teclado).unwrap(), apagada_pelo_teclado);
    assert!(equivalentes(Lateral, &apagada_pelo_teclado, &APAGADA));
    assert_eq!(normalizar(Lateral, &apagada_pelo_teclado), APAGADA);
}

#[test]
fn pedido_vem_do_json_da_tela() {
    let m: MudancaLuz = serde_json::from_str(r##"{"modo":2,"cor":{"tipo":"fixa","hex":"#010203"}}"##).unwrap();
    assert_eq!(m, MudancaLuz { modo: Some(2), ..cor("#010203") });
    assert!(serde_json::from_str::<MudancaLuz>(r#"{"brilo":2}"#).is_err());
}

#[test]
fn todo_valor_gravavel_vai_e_volta_igual() {
    let mut n = 0;
    for alvo in AlvoLuz::TODOS {
        for modo in 0..=30 {
            for (velocidade, brilho_lido) in (0..=5).flat_map(|v| (0..=5).map(move |b| (v, b))) {
                for cor in 0..=255 {
                    for [r, g, b] in [[0xFF; 3], BRANCO, [0; 3], [1, 2, 3]] {
                        let lido = [modo, velocidade, brilho_lido, cor, r, g, b];
                        let q = alvo.quadro(&lido);
                        assert_eq!(crate::permitidos::gravacao_de_luz(&q), valida(alvo, &lido), "{lido:02X?}");
                        if !valida(alvo, &lido) {
                            continue;
                        }
                        n += 1;
                        assert_eq!(bytes(&q), lido);
                        assert_eq!(normalizar(alvo, &lido), lido);
                        let aplicado = |m, b: &Bytes| aplicar(alvo, b, &m, &mut Memoria::default()).unwrap();
                        assert_eq!(aplicado(MudancaLuz::default(), &lido), lido);
                        if !alvo.desligada(modo) {
                            let outro = aplicado(brilho((brilho_lido + 1) % 5), &lido);
                            assert_eq!(aplicado(brilho(brilho_lido), &outro), lido);
                        }
                    }
                }
            }
        }
    }
    assert!(n > 10_000, "{n}");
}
