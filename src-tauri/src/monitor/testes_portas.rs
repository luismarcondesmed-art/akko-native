//! Receptor que cai do USB quando o app fala com ele (docs/PROTOCOLO.md, 3.2).
use super::testes::{Cena, Publicar, cena};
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
    c.ciclos(2 * STATUS_BONS_PARA_ESQUECER as usize);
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
