use super::*;
use crate::simulado::captura;

/// Uma cópia completa, com os valores da captura.
pub fn conteudo() -> Conteudo {
    let ler = |item: Item| {
        let b = match item {
            Item::Simples(c) => captura(&format!("{c:02X}")).to_vec(),
            Item::Teclas { .. } => (0..8).flat_map(|p| captura(&format!("8A 00 FF {p:02X}"))).collect(),
            Item::Fn { .. } => (0..8).flat_map(|p| captura(&format!("90 00 00 FF {p:02X}"))).collect(),
            Item::Macro(_) => vec![0; 256],
            Item::Cores(_) => (0..6).flat_map(|p| captura(&format!("8C 00 FF {p:02X}"))).collect(),
        };
        (item, Dado::Lido(b))
    };
    Conteudo {
        criada_em: 1_798_035_909_000,
        app: "0.1.0".into(),
        teclado: Aparelho { id: 3095, modelo: "5087 V3".into(), firmware: "1.09".into() },
        itens: Item::todos().into_iter().map(ler).collect(),
    }
}

pub fn mudar(c: &mut Conteudo, nome: &str, f: impl FnOnce(&mut Dado)) {
    f(&mut c.itens.iter_mut().find(|(i, _)| i.nome() == nome).unwrap().1);
}

fn com_byte(nome: &str, i: usize, v: u8) -> Conteudo {
    let mut c = conteudo();
    mudar(&mut c, nome, |d| {
        let Dado::Lido(b) = d else { panic!() };
        b[i] = v;
    });
    c
}

fn sem_resposta(d: &mut Dado) {
    *d = Dado::Faltando("sem resposta".into());
}

fn diferentes(c: &Comparacao) -> Vec<&str> {
    c.itens.iter().filter(|i| i.resultado != Veredito::Igual).map(|i| i.item.as_str()).collect()
}

#[test]
fn itens_do_contrato() {
    let nomes: Vec<_> = Item::todos().into_iter().map(Item::nome).collect();
    assert_eq!(nomes.len(), 37);
    assert_eq!(nomes.iter().collect::<BTreeSet<_>>().len(), 37, "nomes únicos");
    let teclas = ["teclas1", "teclas2", "teclas3", "teclas4", "fnWindows1", "fnWindows2", "fnMac1", "fnMac2"];
    assert_eq!(nomes[8..16], teclas);
    assert_eq!((nomes[16].as_str(), nomes[31].as_str(), nomes[36].as_str()), ("macro0", "macro15", "cores5"));
    let q = |i: Item, p: usize| i.paginas()[p][..8].to_vec();
    assert_eq!(q(Item::Teclas { perfil: 0 }, 7), [0x8A, 0, 0xFF, 7, 0, 0, 0, 0x6F]);
    assert_eq!(q(Item::Fn { sistema: 0, camada: 0 }, 0), [0x90, 0, 0, 0xFF, 0, 0, 0, 0x70]);
    assert_eq!(q(Item::Macro(0), 0), [0x8B, 0, 0, 0, 0, 0, 0, 0x74]);
    assert_eq!(q(Item::Cores(0), 0), [0x8C, 0, 0xFF, 0, 0, 0, 0, 0x74]);
}

#[test]
fn tudo_o_que_a_copia_pede_e_leitura_permitida() {
    for q in Item::todos().into_iter().flat_map(Item::paginas) {
        assert!(crate::permitidos::leitura_do_teclado(&q), "{:02X?}", &q[..8]);
    }
    for (c, _) in SIMPLES {
        assert!(crate::permitidos::leitura_do_teclado(&montar(c, &[], Checksum::Bit7)));
    }
}

#[test]
fn iguais_so_se_tudo_foi_comparado() {
    let a = conteudo();
    let c = comparar(&a, "x.json", &a);
    assert!(c.igual && !c.outro_firmware);
    let mut b = conteudo();
    mudar(&mut b, "macro3", sem_resposta);
    for (copia, atual, motivo) in [
        (&a, &b, "Não foi lido agora. sem resposta"),
        (&b, &a, "Falta na cópia. sem resposta"),
        (&b, &b, "Falta na cópia. sem resposta"),
    ] {
        let c = comparar(copia, "x.json", atual);
        assert!(!c.igual);
        assert_eq!(diferentes(&c), ["macro3"]);
        let i = c.itens.iter().find(|i| i.item == "macro3").unwrap();
        assert_eq!((i.resultado, i.motivo.as_deref()), (Veredito::NaoComparado, Some(motivo)));
    }
}

#[test]
fn macro_usada_e_fora_do_limite_conta_como_faltando() {
    let mut c = conteudo();
    mudar(&mut c, "fnWindows1", |d| {
        let Dado::Lido(b) = d else { panic!() };
        b[..8].copy_from_slice(&[9, 1, 20, 0, 9, 0, 15, 0]);
    });
    let r = c.resumo("x");
    assert_eq!((r.completa, r.faltando), (false, vec!["macro20".to_string()]));
    let tela = c.para_a_tela("x");
    let ultimo = tela.itens.last().unwrap();
    assert_eq!((ultimo.item.as_str(), ultimo.situacao), ("macro20", Situacao::Faltando));
    assert!(!comparar(&c, "x", &c).igual);
    assert_eq!(diferentes(&comparar(&c, "x", &c)), ["macro20"]);
}

#[test]
fn diferenca_aponta_a_tecla() {
    // Caps (índice 3) vira Esc.
    let c = comparar(&conteudo(), "x.json", &com_byte("teclas2", 3 * 4 + 2, 0x29));
    assert_eq!(diferentes(&c), ["teclas2"]);
    let i = c.itens.iter().find(|i| i.item == "teclas2").unwrap();
    assert_eq!(i.posicoes, [Posicao { indice: 3, copia: "00003900".into(), atual: "00002900".into() }]);
    let c = comparar(&conteudo(), "x.json", &com_byte("cores5", 3 * 3, 0xAB));
    let i = c.itens.iter().find(|i| i.item == "cores5").unwrap();
    assert_eq!((i.posicoes[0].indice, i.posicoes[0].atual.as_str()), (3, "#AB0000"));
}

#[test]
fn so_bytes_com_significado_contam() {
    let a = conteudo();
    let sem_efeito =
        [("sono", 20), ("opcoes", 9), ("debounce", 2), ("perfil", 5), ("taxaDeResposta", 1), ("luzPrincipal", 30)];
    for (nome, byte) in sem_efeito {
        assert!(comparar(&a, "x", &com_byte(nome, byte, 0x33)).igual, "{nome}");
    }
    let com_efeito = [
        ("sono", 8),
        ("sono", 15),
        ("opcoes", 5),
        ("debounce", 1),
        ("perfil", 1),
        ("taxaDeResposta", 2),
        ("sistemaAutomatico", 1),
        ("luzPrincipal", 3),
    ];
    for (nome, byte) in com_efeito {
        assert_eq!(diferentes(&comparar(&a, "x", &com_byte(nome, byte, 5))), [nome]);
    }
    let c = comparar(&a, "x", &com_byte("debounce", 1, 9));
    assert_eq!((c.copia.debounce, c.atual.debounce), (Some(3), Some(9)));
    let mut b = conteudo();
    b.teclado.firmware = "1.10".into();
    assert!(comparar(&a, "x", &b).outro_firmware);
}

#[test]
fn macro_termina_no_ultimo_evento() {
    let com = |inicio: &[u8]| {
        let mut b = vec![0u8; 256];
        b[..inicio.len()].copy_from_slice(inicio);
        b
    };
    assert_eq!(macros::fim(&com(&[])), Some(2));
    assert_eq!(macros::fim(&com(&[1, 0, 4, 0x8A, 4, 0x0A])), Some(6));
    // Atraso longo, e mouse parado com atraso longo: há zeros no meio.
    assert_eq!(macros::fim(&com(&[1, 0, 4, 0, 0, 1, 5, 0x8A])), Some(8));
    assert_eq!(macros::fim(&com(&[1, 0, 0xF9, 0, 0, 0, 0, 1, 5, 0x8A])), Some(10));
    assert_eq!(macros::fim(&[0xFF; 256]), None);
    let (mut a, b) = (com(&[1, 0, 4, 0x8A]), com(&[1, 0, 4, 0x8A]));
    a[200] = 9;
    assert!(Item::Macro(0).iguais(&a, &b), "resto de memória");
}

#[test]
fn aberta_separa_vazio_de_faltando() {
    let mut c = conteudo();
    for nome in ["macro3", "sono", "fnMac2"] {
        mudar(&mut c, nome, sem_resposta);
    }
    let t = c.para_a_tela("x.json");
    let de = |n: &str| t.itens.iter().find(|i| i.item == n).unwrap();
    assert_eq!((de("macro3").situacao, de("macro3").motivo.as_deref()), (Situacao::Faltando, Some("sem resposta")));
    assert_eq!((de("macro0").situacao, de("macro0").ressalva), (Situacao::Vazio, None));
    assert!(de("macro1").ressalva.is_some());
    assert!(de("opcoes").ressalva.is_some(), "a captura só traz o eco");
    assert!(de("perfil").ressalva.is_none());
    assert_eq!(t.valores.sono, None);
    assert!(!t.teclas.contains_key("fnMac2"));
    assert_eq!((t.teclas["teclas1"].len(), t.cores["cores1"].len()), (128, 128));
    assert_eq!(t.teclas["teclas1"][77], "0A010000", "Fn");
    assert_eq!((t.resumo.completa, t.resumo.perfil), (false, Some(1)));
    assert_eq!(t.resumo.faltando, ["sono", "fnMac2", "macro3"]);
    let j = serde_json::to_value(&t).unwrap();
    assert_eq!(j["resumo"]["criadaEm"], 1_798_035_909_000u64);
    assert!(j["valores"]["sono"].is_null() && j["valores"]["luzPrincipal"].is_object());
}

#[test]
fn erros_como_a_tela_recebe() {
    let j = |e| serde_json::to_value::<ErroCopia>(e).unwrap();
    assert_eq!(j(ErroCopia::EmAndamento), serde_json::json!({"tipo": "emAndamento"}));
    let e = ErroCopia::Bloqueada { motivo: MotivoBloqueio::SoPeloCabo };
    assert_eq!(j(e), serde_json::json!({"tipo": "bloqueada", "motivo": "soPeloCabo"}));
    let e = ErroCopia::Interrompida { cabo_saiu: true, mensagem: "x".into() };
    assert_eq!(j(e), serde_json::json!({"tipo": "interrompida", "caboSaiu": true, "mensagem": "x"}));
}
