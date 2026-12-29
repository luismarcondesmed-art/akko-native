//! Receptor que cai do USB quando o app fala com ele (docs/PROTOCOLO.md, 3.2).
use super::testes::{ATE_CONSULTAR, Cena, Publicar, cena};
use super::*;
use crate::simulado::Simulado;

const NO_HUB: Conexao = Conexao::PortaInstavel { em_hub: Some(true) };

/// Cai a cada envio.
fn ruim() -> Simulado {
    let r = Simulado::receptor();
    r.ajustar(|e| e.envios_ate_desconectar = Some(0));
    r
}

fn boa(r: &Simulado) {
    r.ajustar(|e| e.envios_ate_desconectar = None);
}

/// Um receptor no hub, com a porta já marcada. Daqui em diante um envio daria certo.
fn marcada() -> (Cena, Simulado) {
    let mut c = cena();
    let r = ruim();
    c.plugar("hub", &r);
    c.ciclos(6);
    assert_eq!(c.atual().conexao, NO_HUB);
    boa(&r);
    r.limpar();
    (c, r)
}

fn reabrir(c: &mut Cena) {
    let vistos = c.vistos.clone();
    let publicar: Publicar = Box::new(move |e| vistos.borrow_mut().push(e.clone()));
    let guarda = Guardados {
        originais: Originais::abrir(c.originais.clone()),
        copias: Box::new(|_| vec![]),
        copias_das_macros: Box::new(|_| vec![]),
        portas: PortasInstaveis::abrir(c.portas.clone()),
    };
    c.monitor = Monitor::novo(c.barramento.clone(), c.relogio.clone(), c.parar.clone(), guarda, publicar);
}

#[test]
fn para_na_segunda_queda() {
    let mut c = cena();
    let r = Simulado::receptor();
    c.plugar("hub", &r);
    c.ciclos(1);
    let mut quedas = 0;
    for _ in 0..600 {
        // Como no aparelho: cada envio o derruba, e ele volta sozinho em 1 s.
        r.ajustar(|e| e.envios_ate_desconectar = Some(0));
        let antes = c.monitor.queda.as_ref().map(|q| (q.seguidas, q.livre_em));
        c.ciclos(1);
        if c.monitor.queda.as_ref().map(|q| (q.seguidas, q.livre_em)) != antes {
            quedas += 1;
            c.barramento.desplugar("hub");
            c.ciclos(1);
            c.plugar("hub", &r);
        }
    }
    assert_eq!(quedas, 2);
    boa(&r);
    r.limpar();
    c.ciclos(600);
    assert_eq!(r.enviados(), Vec::<u8>::new());
    let mut vistas: Vec<_> = c.vistos.borrow().iter().map(|e| e.conexao.clone()).collect();
    vistas.dedup();
    assert_eq!(vistas, vec![Conexao::Identificando, Conexao::Receptor, Conexao::Identificando, NO_HUB], "sem piscar");
}

#[test]
fn a_tela_recebe_se_esta_em_um_hub() {
    let json = |em_hub| serde_json::to_value(Conexao::PortaInstavel { em_hub }).unwrap();
    assert_eq!(json(Some(true)), serde_json::json!({ "tipo": "portaInstavel", "emHub": true }));
    assert_eq!(json(None), serde_json::json!({ "tipo": "portaInstavel", "emHub": null }));
}

#[test]
fn reabrir_o_app_nao_envia_nada() {
    let (mut c, r) = marcada();
    reabrir(&mut c);
    c.ciclos(30);
    assert_eq!(c.atual().conexao, NO_HUB);
    assert_eq!(r.enviados(), Vec::<u8>::new());
}

#[test]
fn arquivo_ilegivel_e_como_nenhuma_porta_marcada() {
    let (mut c, _) = marcada();
    std::fs::write(&c.portas, "{").unwrap();
    reabrir(&mut c);
    c.ciclos(1);
    assert_eq!(c.atual().conexao, Conexao::Receptor);
}

#[test]
fn sem_conseguir_guardar_para_do_mesmo_jeito() {
    let mut c = cena();
    // Uma pasta no lugar do arquivo.
    std::fs::create_dir_all(&c.portas).unwrap();
    let r = ruim();
    c.plugar("hub", &r);
    c.ciclos(6);
    boa(&r);
    c.ciclos(60);
    assert_eq!(c.atual().conexao, NO_HUB);
    assert_eq!(r.enviados(), Vec::<u8>::new());
}

#[test]
fn em_outra_porta_tenta_na_hora() {
    let (mut c, r) = marcada();
    c.barramento.desplugar("hub");
    c.plugar("direta", &r);
    c.ciclos(1);
    assert_eq!(c.atual().conexao, Conexao::Receptor);
    // De volta à porta marcada, nada sai.
    c.barramento.desplugar("direta");
    c.plugar("hub", &r);
    r.limpar();
    c.ciclos(30);
    assert_eq!((c.atual().conexao, r.enviados().len()), (NO_HUB, 0));
}

/// Travado: recusa todo envio, mas não sai do USB.
fn travado_na_porta_direta() -> (Cena, Simulado) {
    let mut c = cena();
    let r = ruim();
    c.plugar("direta", &r);
    c.ciclos(6);
    assert_eq!(c.atual().conexao, Conexao::PortaInstavel { em_hub: Some(false) });
    boa(&r);
    r.limpar();
    c.ciclos(60);
    assert_eq!(r.enviados(), Vec::<u8>::new(), "parado, não insiste");
    (c, r)
}

#[test]
fn ligar_de_novo_na_mesma_porta_direta_tenta_na_hora() {
    let (mut c, r) = travado_na_porta_direta();
    c.barramento.desplugar("direta");
    c.ciclos(1);
    assert_eq!(c.atual().conexao, Conexao::SemDispositivo);
    c.plugar("direta", &r);
    c.ciclos(1);
    assert_eq!(c.atual().conexao, Conexao::Receptor);
}

#[test]
fn reabrir_o_app_tenta_uma_vez_a_porta_direta() {
    let (mut c, r) = travado_na_porta_direta();
    r.ajustar(|e| e.envios_ate_desconectar = Some(0));
    reabrir(&mut c);
    c.ciclos(600);
    assert_eq!(c.atual().conexao, Conexao::PortaInstavel { em_hub: Some(false) });
    assert!(r.enviados().len() <= 1, "uma tentativa só");
    boa(&r);
    reabrir(&mut c);
    c.ciclos(1);
    assert_eq!(c.atual().conexao, Conexao::Receptor);
}

/// A queda que o próprio app causa não é a pessoa tirando o receptor.
#[test]
fn cair_e_voltar_na_porta_direta_nao_recomeca() {
    let mut c = cena();
    let r = Simulado::receptor();
    c.plugar("direta", &r);
    let mut quedas = 0;
    for _ in 0..600 {
        r.ajustar(|e| e.envios_ate_desconectar = Some(0));
        let antes = c.monitor.queda.as_ref().map(|q| (q.seguidas, q.livre_em));
        c.ciclos(1);
        if c.monitor.queda.as_ref().map(|q| (q.seguidas, q.livre_em)) != antes {
            quedas += 1;
            c.barramento.desplugar("direta");
            c.ciclos(1);
            c.plugar("direta", &r);
        }
    }
    assert_eq!(quedas, 2);
}

#[test]
fn quedas_em_portas_diferentes_nao_se_somam() {
    let mut c = cena();
    for porta in ["hub", "direta"] {
        c.plugar(porta, &ruim());
        c.ciclos(1);
        c.barramento.desplugar(porta);
    }
    assert!(!c.portas.exists());
}

#[test]
fn o_cabo_funciona_com_a_porta_marcada() {
    let (mut c, r) = marcada();
    c.plugar("k", &Simulado::cabo());
    c.ciclos(1);
    assert_eq!(c.atual().conexao, Conexao::Cabo);
    // Com o cabo, "Ler de novo" não é um pedido para o receptor.
    c.monitor.reler();
    c.barramento.desplugar("k");
    c.ciclos(10);
    assert_eq!((c.atual().conexao, r.enviados().len()), (NO_HUB, 0));
}

#[test]
fn tentar_de_novo_e_cair_uma_vez_ja_para() {
    let (mut c, r) = marcada();
    r.ajustar(|e| e.envios_ate_desconectar = Some(2));
    c.monitor.reler();
    assert_eq!(r.enviados().len(), 2);
    assert_eq!(c.atual().conexao, NO_HUB);
    boa(&r);
    c.ciclos(600);
    assert_eq!(r.enviados().len(), 2);
}

#[test]
fn porta_que_fica_boa_perde_a_marca() {
    let (mut c, _) = marcada();
    let guardada = |c: &Cena| std::fs::read_to_string(&c.portas).unwrap().contains("porta de hub");
    c.monitor.reler();
    assert_eq!(c.atual().conexao, Conexao::Receptor);
    assert!(guardada(&c), "ainda não se sabe se ficou boa");
    c.ciclos(ATE_CONSULTAR * STATUS_BONS_PARA_ESQUECER as usize);
    assert!(!guardada(&c));
}

#[test]
fn tirar_o_receptor_nao_conta() {
    let mut c = cena();
    let r = Simulado::receptor();
    for _ in 0..5 {
        c.plugar("hub", &r);
        c.ciclos(1);
        assert_eq!(c.atual().conexao, Conexao::Receptor);
        c.barramento.desplugar("hub");
        c.ciclos(1);
        assert_eq!(c.atual().conexao, Conexao::SemDispositivo);
    }
    assert!(!c.portas.exists());
}

#[test]
fn receptor_tirado_da_porta_marcada_vira_sem_dispositivo() {
    let (mut c, _) = marcada();
    c.barramento.desplugar("hub");
    c.ciclos(20);
    assert_eq!(c.atual().conexao, Conexao::SemDispositivo);
}

#[test]
fn teclado_dormindo_nao_e_queda() {
    let mut c = cena();
    let r = Simulado::receptor();
    r.ajustar(|e| e.byte3 = 1);
    c.plugar("hub", &r);
    c.ciclos(60);
    assert_eq!(c.atual().conexao, Conexao::ReceptorSemTeclado { detalhe: None });
    assert!(!c.portas.exists());
}

/// Travado e ainda no USB: poucas tentativas, bem espaçadas, e volta sozinho.
#[test]
fn travado_na_porta_direta_volta_sozinho() {
    let (mut c, r) = travado_na_porta_direta();
    c.ciclos(5 * 60);
    assert_eq!(c.atual().conexao, Conexao::Receptor);
    assert!(!r.enviados().is_empty());
}

/// Conta as tentativas pelo que ficou anotado, já que o simulado recusa sem registrar.
#[test]
fn travado_para_sempre_so_recebe_mais_duas_tentativas() {
    let (mut c, r) = travado_na_porta_direta();
    r.ajustar(|e| e.envios_ate_desconectar = Some(0));
    let caminho = crate::originais::testes::caminho_de_teste();
    c.monitor.historico = Some(Historico::abrir(caminho.clone()));
    c.ciclos(6 * 3600);
    let texto = std::fs::read_to_string(caminho).unwrap();
    assert_eq!(texto.matches("recusou um envio").count(), 2);
    assert_eq!(c.atual().conexao, Conexao::PortaInstavel { em_hub: Some(false) });
}

/// Se ele sai do USB, cada tentativa corta a digitação: não há tentativa sozinha.
#[test]
fn o_que_cai_do_usb_nao_e_tentado_de_novo() {
    let mut c = cena();
    let r = ruim();
    c.plugar("direta", &r);
    for _ in 0..2 {
        let antes = c.monitor.queda.as_ref().map(|q| q.seguidas);
        while c.monitor.queda.as_ref().map(|q| q.seguidas) == antes {
            c.ciclos(1);
        }
        c.barramento.desplugar("direta");
        c.ciclos(1);
        c.plugar("direta", &r);
    }
    c.ciclos(1);
    assert_eq!(c.atual().conexao, Conexao::PortaInstavel { em_hub: Some(false) });
    boa(&r);
    r.limpar();
    c.ciclos(3 * 3600);
    assert_eq!(r.enviados(), Vec::<u8>::new());
}

#[test]
fn ao_acordar_espera_e_tenta_na_porta_direta_mas_nao_no_hub() {
    let (mut c, r) = travado_na_porta_direta();
    c.monitor.acordou();
    c.ciclos(4);
    assert_eq!(r.enviados(), Vec::<u8>::new(), "o USB ainda se refaz");
    c.ciclos(2);
    assert_eq!(c.atual().conexao, Conexao::Receptor);

    let (mut c, r) = marcada();
    c.monitor.acordou();
    c.ciclos(60);
    assert_eq!((c.atual().conexao, r.enviados().len()), (NO_HUB, 0));
}

/// Cada consulta é um envio, e é o envio que derruba o receptor.
#[test]
fn com_o_painel_lido_consulta_pouco() {
    let mut c = cena();
    let r = Simulado::receptor();
    c.plugar("direta", &r);
    c.ciclos(10);
    assert_eq!(c.atual().conexao, Conexao::Receptor);
    r.limpar();
    c.ciclos(600);
    assert!((18..=21).contains(&r.enviados().len()), "{}", r.enviados().len());
    // Dormindo por horas, também.
    r.ajustar(|e| e.byte3 = 1);
    c.ciclos(200);
    r.limpar();
    c.ciclos(600);
    assert!((36..=41).contains(&r.enviados().len()), "{}", r.enviados().len());
    r.ajustar(|e| e.byte3 = 0);
    c.ciclos(17);
    assert_eq!(c.atual().conexao, Conexao::Receptor);
}

/// O serviço reinicia a porta: o receptor some, volta destravado, e o app nem pisca.
#[test]
fn com_o_servico_o_travado_volta_em_segundos() {
    // Do mais rápido ao mais lento: também antes de o app aceitar tentar de novo.
    for demora in [1, 2, 5, 12] {
        let mut c = cena();
        c.barramento.reinicios.set(Some(0));
        let r = ruim();
        c.plugar("direta", &r);
        while c.barramento.reinicios.get() == Some(0) {
            c.ciclos(1);
        }
        c.ciclos(demora);
        c.barramento.desplugar("direta");
        c.ciclos(1);
        boa(&r);
        c.plugar("direta", &r);
        c.ciclos(5);
        assert_eq!(c.atual().conexao, Conexao::Receptor, "{demora} s");
        assert_eq!(c.barramento.reinicios.get(), Some(1));
        c.ciclos(600);
        assert_eq!(c.atual().conexao, Conexao::Receptor);
    }
}

/// Cada reinício corta a digitação: se não resolve, o app para de pedir.
#[test]
fn reiniciar_sem_resolver_tem_limite_e_no_hub_nem_pede() {
    let mut c = cena();
    c.barramento.reinicios.set(Some(0));
    let r = ruim();
    c.plugar("direta", &r);
    let mut vistos = 0;
    for _ in 0..3000 {
        c.ciclos(1);
        if c.barramento.reinicios.get().unwrap() > vistos {
            vistos = c.barramento.reinicios.get().unwrap();
            c.barramento.desplugar("direta");
            c.ciclos(1);
            c.plugar("direta", &r);
        }
    }
    assert_eq!(vistos, REINICIOS_POR_HORA);

    let mut c = cena();
    c.barramento.reinicios.set(Some(0));
    c.plugar("hub", &ruim());
    c.ciclos(600);
    assert_eq!(c.barramento.reinicios.get(), Some(0));
}
