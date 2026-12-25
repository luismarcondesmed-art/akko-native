//! F10 com canal simulado. Regras em docs/contratos/F10.md.
use super::gravacao::*;
use super::testes_gravacao::{GRAVOU, JA_ESTAVA, Mesa, mesa};
use super::*;
use crate::protocolo::sono::MudancaSono;
use Alvo::Sono as SONO;
use Operacao::{Desfazer, VoltarAoOriginal};

fn radio_leve(s: u16) -> Operacao {
    Operacao::MudarSono(MudancaSono { radio_leve: Some(s), ..Default::default() })
}

impl Mesa {
    fn tempos(&self) -> [u8; 8] {
        let mut t = [0; 8];
        self.k.ajustar(|e| t.copy_from_slice(&e.sono[8..16]));
        t
    }
    fn sono_na_tela(&self) -> Sono {
        self.c.atual().configuracao.unwrap().sono.unwrap()
    }
}

#[test]
fn fora_da_lista_nao_grava() {
    let mut m = mesa();
    m.c.monitor.gravacoes.liberadas = vec![Alvo::Principal, Alvo::Tecla];
    let bloqueada = Err(ErroGravacao::Bloqueada { motivo: MotivoBloqueio::NaoLiberada });
    for op in [radio_leve(300), Desfazer, VoltarAoOriginal] {
        assert_eq!(m.fazer(SONO, op), bloqueada);
    }
    assert!(m.k.enviados().is_empty());
}

#[test]
fn grava_so_o_campo_pedido_e_confere() {
    let mut m = mesa();
    assert_eq!(m.fazer(SONO, radio_leve(300)), GRAVOU);
    assert_eq!(m.k.enviados(), [0x8F, 0x91, 0x11, 0x91]);
    m.k.ajustar(|e| {
        assert_eq!(e.gravacoes[0][..16], [0x11, 0, 0, 0, 0, 0, 0, 0xEE, 0x78, 0, 0x2C, 1, 0x84, 3, 0x58, 2]);
    });
    assert_eq!(m.sono_na_tela(), Sono { bluetooth_leve: 120, radio_leve: 300, bluetooth_profundo: 900, radio_profundo: 600 });
    let g = m.c.atual().gravacao;
    assert_eq!(g.pode_desfazer, [SONO]);
    assert_eq!(g.original.sono.unwrap().radio_leve, 120);
    assert_eq!(m.fazer(SONO, radio_leve(300)), JA_ESTAVA);
    assert_eq!(m.gravacoes(), 1);
}

#[test]
fn desfazer_e_original() {
    let mut m = mesa();
    for op in [Desfazer, VoltarAoOriginal] {
        assert_eq!(m.fazer(SONO, op), Err(ErroGravacao::SemVolta));
    }
    let original = m.tempos();
    assert_eq!(m.fazer(SONO, radio_leve(300)), GRAVOU);
    assert_eq!(m.fazer(SONO, radio_leve(0)), GRAVOU);
    assert_eq!(m.fazer(SONO, Desfazer), GRAVOU);
    assert_eq!(m.sono_na_tela().radio_leve, 300);
    assert_eq!(m.fazer(SONO, VoltarAoOriginal), GRAVOU);
    assert_eq!(m.tempos(), original);
    // Mudou por outro programa.
    m.k.ajustar(|e| e.sono[8] = 60);
    assert_eq!(m.fazer(SONO, Desfazer), Err(ErroGravacao::MudouNoTeclado));
    assert!(m.c.atual().gravacao.pode_desfazer.is_empty());
}

#[test]
fn pedidos_seguidos_viram_uma_gravacao_e_o_recusado_nao_derruba_os_outros() {
    let mut m = mesa();
    m.c.relogio.esperar(CICLO);
    m.pedir(SONO, radio_leve(300));
    m.pedir(SONO, radio_leve(61));
    m.pedir(SONO, Operacao::MudarSono(MudancaSono { bluetooth_profundo: Some(60), ..Default::default() }));
    m.c.monitor.atender_gravacoes();
    let r: Vec<_> = m.respostas.lock().unwrap().iter().map(|(_, r)| r.clone()).collect();
    assert_eq!((&r[0], &r[2]), (&GRAVOU, &GRAVOU));
    assert!(matches!(r[1], Err(ErroGravacao::Recusado { .. })));
    assert_eq!((m.gravacoes(), m.tempos()), (1, [0x78, 0, 0x2C, 1, 60, 0, 0x58, 2]));
}

#[test]
fn leitura_que_nao_serve_nao_e_trocada_por_valores_inventados() {
    for (i, v) in [(1, 1), (14, 0), (20, 7)] {
        let mut m = mesa();
        m.k.ajustar(|e| (e.sono[i], e.sono[15]) = (v, 0));
        assert!(matches!(m.fazer(SONO, radio_leve(300)), Err(ErroGravacao::Recusado { .. })), "byte {i}");
        assert_eq!(m.gravacoes(), 0);
    }
    // Só o eco do pedido.
    let mut m = mesa();
    m.k.ajustar(|e| e.sono[8..].fill(0));
    assert!(matches!(m.fazer(SONO, radio_leve(300)), Err(ErroGravacao::SemResposta { .. })));
    assert_eq!(m.gravacoes(), 0);
}

/// Estragado, de outro formato ou com um tempo que o app não gravaria.
#[test]
fn sem_poder_guardar_o_original_nada_e_gravado() {
    let bytes = |t: &str| format!(r#"[{{"id":3095,"bytes":"91 00 00 00 00 00 00 6E {t}{}","data":0}}]"#, " 00".repeat(48));
    let bom = bytes("78 00 78 00 84 03 58 02");
    for (texto, serve) in [
        (bom.clone(), true),
        (bom.replace("3095", "3265"), true),
        (bytes("78 00 78 00 00 00 58 02"), false),
        (bom[..bom.len() - 9].into(), false),
        (format!(r#"{{"versao":2,"itens":{bom}}}"#), false),
        (String::new(), false),
    ] {
        let mut m = mesa();
        let c = crate::originais::testes::caminho_de_teste();
        let arquivo = c.with_file_name("originais-sono.json");
        std::fs::create_dir_all(c.parent().unwrap()).unwrap();
        std::fs::write(&arquivo, &texto).unwrap();
        m.c.monitor.gravacoes.originais = Originais::abrir(c.clone());
        let r = m.fazer(SONO, radio_leve(300));
        if serve {
            assert_eq!(r, GRAVOU, "{texto}");
        } else {
            assert!(matches!(r, Err(ErroGravacao::OriginalNaoSalvo { .. })), "{texto}");
            assert_eq!((m.gravacoes(), m.fazer(SONO, VoltarAoOriginal)), (0, Err(ErroGravacao::SemVolta)));
            assert_eq!(std::fs::read_to_string(&arquivo).unwrap(), texto);
        }
        crate::originais::testes::apagar(&c);
    }
}

/// O app não muda o sono profundo do 2,4 GHz, nem quando outro programa o mudou.
#[test]
fn radio_profundo_vai_como_foi_lido() {
    let mut m = mesa();
    m.k.ajustar(|e| e.sono[14..16].copy_from_slice(&1234u16.to_le_bytes()));
    let tudo = MudancaSono { bluetooth_leve: Some(0), radio_leve: Some(60), bluetooth_profundo: Some(120) };
    assert_eq!(m.fazer(SONO, Operacao::MudarSono(tudo)), GRAVOU);
    let lido = Sono { bluetooth_leve: 0, radio_leve: 60, bluetooth_profundo: 120, radio_profundo: 1234 };
    assert_eq!(m.sono_na_tela(), lido);
}

#[test]
fn valor_diferente_nao_confere_e_nao_e_regravado() {
    let mut m = mesa();
    m.k.ajustar(|e| e.ao_gravar_sono = Some(|q| q[14] = 0x59));
    let lido = Sono { bluetooth_leve: 120, radio_leve: 300, bluetooth_profundo: 900, radio_profundo: 601 };
    assert_eq!(m.fazer(SONO, radio_leve(300)), Err(ErroGravacao::NaoConferiu { lido: Lido::Sono(lido.clone()) }));
    assert_eq!((m.gravacoes(), m.sono_na_tela()), (1, lido));
    assert!(m.c.atual().gravacao.pode_desfazer.is_empty());
    assert!(m.c.atual().gravacao.original.sono.is_some(), "ainda há volta");
}

#[test]
fn resposta_vazia_depois_de_gravar_e_incerta() {
    let mut m = mesa();
    m.k.ajustar(|e| e.ao_gravar_sono = Some(|q| q[8..].fill(0)));
    assert!(matches!(m.fazer(SONO, radio_leve(300)), Err(ErroGravacao::Incerto { cabo_saiu: false, .. })));
    assert_eq!(m.gravacoes(), 1);
}

#[test]
fn espera_o_valor_novo_sem_gravar_de_novo() {
    let mut m = mesa();
    m.no_envio(2, {
        let k = m.k.clone();
        move || k.ajustar(|e| e.sonos_atrasados = 2)
    });
    assert_eq!(m.fazer(SONO, radio_leve(300)), GRAVOU);
    assert_eq!(m.gravacoes(), 1);
}

#[test]
fn troca_de_perfil_espera_o_sono_e_descarta_o_desfazer() {
    let mut m = mesa();
    m.c.relogio.esperar(CICLO);
    m.pedir(SONO, radio_leve(300));
    m.pedir(Alvo::Perfil, Operacao::IrParaPerfil(2));
    for _ in 0..3 {
        m.c.monitor.atender_gravacoes();
        m.c.relogio.esperar(CICLO);
    }
    m.k.ajustar(|e| assert_eq!(e.gravacoes.iter().map(|q| q[0]).collect::<Vec<_>>(), [0x11, 4]));
    assert!(m.c.atual().gravacao.pode_desfazer.is_empty());
    assert!(m.c.atual().gravacao.original.sono.is_some());
}

#[test]
fn formato_combinado_com_a_tela() {
    let m: MudancaSono = serde_json::from_str(r#"{"bluetoothLeve":0,"bluetoothProfundo":60}"#).unwrap();
    assert_eq!(m, MudancaSono { bluetooth_leve: Some(0), radio_leve: None, bluetooth_profundo: Some(60) });
    let alvo = |t: &str| serde_json::from_str::<AlvoComVolta>(t).map(Alvo::from);
    assert_eq!(alvo(r#""sono""#).unwrap(), SONO);
    assert!(alvo(r#""perfil""#).is_err() && alvo(r#""tecla""#).is_err());
}
