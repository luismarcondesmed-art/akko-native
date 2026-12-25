use super::copia::{Finalidade::Criar, Progresso};
use super::gravacao::{MotivoBloqueio, Resultado};
use super::testes::{Cena, cena};
use super::*;
use crate::copia::{Conteudo, Dado, ErroCopia, Item, Situacao as SituacaoDoItem};
use crate::protocolo::luz::MudancaLuz;
use crate::simulado::{Simulado, quadro};

type Lida = Result<Conteudo, ErroCopia>;

struct Mesa {
    c: Cena,
    k: Simulado,
    rx: Receiver<Lida>,
}

/// Teclado no cabo, já identificado, com uma cópia pedida.
fn mesa() -> Mesa {
    let mut c = cena();
    let k = Simulado::cabo();
    c.plugar("k", &k);
    c.ciclos(1);
    k.limpar();
    let rx = pedir(&mut c);
    Mesa { c, k, rx }
}

fn pedir(c: &mut Cena) -> Receiver<Lida> {
    let (tx, rx) = channel();
    c.monitor.pedir_copia(Criar, Box::new(move |r| tx.send(r).unwrap()));
    rx
}

impl Mesa {
    fn itens(&mut self, n: usize) {
        for _ in 0..n {
            self.c.monitor.continuar_copia();
        }
    }
    fn terminar(&mut self) -> Lida {
        self.itens(Item::todos().len());
        assert!(!self.c.monitor.copiando());
        self.rx.try_recv().unwrap()
    }
}

fn faltando(c: &Conteudo) -> Vec<String> {
    c.resumo("x").faltando
}

fn mensagem(r: Lida) -> String {
    match r {
        Err(ErroCopia::Interrompida { mensagem, .. }) => mensagem,
        outro => panic!("{outro:?}"),
    }
}

#[test]
fn le_tudo_e_so_com_leituras() {
    let mut m = mesa();
    let inicio = m.c.relogio.agora();
    let c = m.terminar().unwrap();
    assert_eq!(c.itens, crate::copia::testes::conteudo().itens);
    assert_eq!((c.teclado.id, c.teclado.firmware.as_str()), (3095, "1.09"));
    m.k.ajustar(|e| assert!(e.gravacoes.is_empty()));
    assert!(m.k.enviados().iter().all(|c| *c >= 0x80));
    let (trocas, total) = (m.k.enviados().len(), m.c.relogio.agora() - inicio);
    println!("{trocas} trocas, {total:?} sem contar o USB");
    assert!(total < Duration::from_secs(15));
}

#[test]
fn cada_indice_guarda_o_seu_valor() {
    let mut m = mesa();
    m.k.ajustar(|e| {
        e.paginas.insert([0x8A, 2, 0xFF, 5, 0], quadro(&[1, 2, 3, 4]));
        e.paginas.insert([0x90, 1, 0, 0xFF, 7], quadro(&[5]));
        e.paginas.insert([0x8B, 15, 3, 0, 0], quadro(&[6]));
        e.paginas.insert([0x8C, 4, 0xFF, 5, 0], quadro(&[7]));
    });
    let c = m.terminar().unwrap();
    for (nome, posicao, valor) in [("teclas3", 320, 1), ("fnMac1", 448, 5), ("macro15", 192, 6), ("cores5", 320, 7)] {
        let Dado::Lido(b) = &c.itens.iter().find(|(i, _)| i.nome() == nome).unwrap().1 else { panic!("{nome}") };
        assert_eq!(b[posicao], valor, "{nome}");
    }
}

/// Em qualquer ponto da leitura, com até três respostas atrasadas seguidas.
#[test]
fn resposta_atrasada_nao_entra_na_copia() {
    let certa = mesa().terminar().unwrap().itens;
    for atraso in 1..=3 {
        for envio in (9..60).chain(150..190) {
            let mut m = mesa();
            let k = m.k.clone();
            let atrasar = Box::new(move || k.ajustar(|e| e.paginas_atrasadas = atraso));
            m.k.ajustar(|e| e.no_envio = Some((envio, atrasar)));
            let c = m.terminar().unwrap();
            for ((i, d), (_, certo)) in c.itens.iter().zip(&certa) {
                assert!(d == certo, "atraso {atraso} no envio {envio}: {}", i.nome());
            }
        }
    }
}

#[test]
fn o_que_nao_se_le_falta_e_o_resto_segue() {
    let mut m = mesa();
    m.k.ajustar(|e| {
        e.paginas_so_eco = vec![0x8B];
        e.paginas_instaveis = vec![0x90];
        e.sempre_errado = vec![0x91];
    });
    let c = m.terminar().unwrap();
    let falta = |i: &Item| matches!(i, Item::Macro(_) | Item::Fn { .. } | Item::Simples(0x91));
    let esperado: Vec<_> = Item::todos().into_iter().filter(falta).map(Item::nome).collect();
    assert_eq!(faltando(&c), esperado);
    let tela = c.para_a_tela("x");
    let macro0 = tela.itens.iter().find(|i| i.item == "macro0").unwrap();
    assert_eq!(macro0.situacao, SituacaoDoItem::Faltando);
    assert!(macro0.motivo.as_ref().unwrap().contains("8B"));
}

#[test]
fn perfil_sem_nenhuma_tecla_falta() {
    for v in [0, 0xFF] {
        let mut m = mesa();
        m.k.ajustar(|e| e.paginas.extend((0..8).map(|p| ([0x8A, 1, 0xFF, p, 0], [v; 64]))));
        assert_eq!(faltando(&m.terminar().unwrap()), ["teclas2"]);
    }
}

#[test]
fn teclado_que_congela_nao_vira_valor() {
    let mut m = mesa();
    // No meio de teclas1, depois dos 8 itens simples.
    m.k.ajustar(|e| e.congela_em = Some(12));
    let c = m.terminar().unwrap();
    assert_eq!(c.itens.iter().filter(|(_, d)| matches!(d, Dado::Lido(_))).count(), 8);
    assert!(m.k.enviados().len() < 40, "não insiste até o fim: {}", m.k.enviados().len());
}

#[test]
fn teclado_mudo_nao_gera_copia() {
    let mut m = mesa();
    m.k.ajustar(|e| e.congela_em = Some(0));
    assert_eq!(mensagem(m.terminar()), "O teclado não respondeu a nenhuma leitura");
}

#[test]
fn perfil_trocado_no_meio_interrompe() {
    let mut m = mesa();
    m.itens(4);
    m.k.ajustar(|e| e.perfil = 2);
    m.itens(4);
    assert!(mensagem(m.rx.try_recv().unwrap()).contains("perfil"));

    // Depois dos itens do perfil ativo já não importa.
    let mut m = mesa();
    m.itens(8);
    m.k.ajustar(|e| e.perfil = 2);
    m.itens(Item::todos().len() - 8);
    assert!(m.rx.try_recv().unwrap().is_ok());
}

#[test]
fn perfil_que_foi_e_voltou_interrompe() {
    let mut m = mesa();
    m.itens(3);
    m.k.ajustar(|e| e.avisos_soltos = vec![[1, 2], [1, 0]]);
    m.itens(5);
    assert!(mensagem(m.rx.try_recv().unwrap()).contains("perfil"));

    // Um aviso de antes da cópia não conta.
    let mut m = mesa();
    m.k.ajustar(|e| e.avisos_soltos = vec![[1, 0]]);
    assert!(m.terminar().is_ok());
}

#[test]
fn perfil_que_nao_pode_ser_conferido_interrompe() {
    let mut m = mesa();
    m.itens(1);
    m.k.ajustar(|e| e.sempre_errado = vec![0x84]);
    m.itens(7);
    assert!(mensagem(m.rx.try_recv().unwrap()).contains("não confirmou"));

    // Parou de responder logo depois das luzes.
    let mut m = mesa();
    m.itens(3);
    m.k.ajustar(|e| e.sempre_errado = (0x80..0xA0).collect());
    m.itens(5);
    assert!(mensagem(m.rx.try_recv().unwrap()).contains("não confirmou"));
}

#[test]
fn cabo_que_sai_interrompe() {
    let mut m = mesa();
    m.itens(10);
    m.k.ajustar(|e| e.envios_ate_desconectar = Some(5));
    m.itens(1);
    assert!(mensagem(m.rx.try_recv().unwrap()).contains("saiu do cabo"));
    assert_eq!(m.c.atual().copia, None);

    let mut m = mesa();
    m.itens(10);
    m.c.barramento.desplugar("k");
    m.c.ciclos(1);
    m.itens(1);
    assert!(mensagem(m.rx.try_recv().unwrap()).contains("saiu do cabo"));
}

#[test]
fn outro_teclado_no_lugar_interrompe() {
    let mut m = mesa();
    m.itens(9);
    m.k.ajustar(|e| e.id = 3265);
    m.itens(1);
    assert!(mensagem(m.rx.try_recv().unwrap()).contains("mudou"));
    m.k.limpar();
    m.c.ciclos(5);
    assert_eq!(m.c.atual().conexao, Conexao::NaoSuportado { id: Some(3265) });
    assert_eq!(m.k.enviados(), [0x8F]);
}

#[test]
fn progresso_aparece_e_some() {
    let mut m = mesa();
    let total = Item::todos().len();
    assert_eq!(m.c.atual().copia, Some(Progresso { operacao: Criar, feitos: 0, total }));
    m.itens(3);
    assert_eq!(m.c.atual().copia, Some(Progresso { operacao: Criar, feitos: 3, total }));
    m.itens(total - 3);
    assert_eq!(m.c.atual().copia, None);
    assert!(m.rx.try_recv().unwrap().is_ok());
}

#[test]
fn gravacao_no_meio_e_atendida_e_a_copia_continua() {
    let mut m = mesa();
    m.itens(12);
    let (tx, rx) = channel::<Resultado>();
    let mudanca = MudancaLuz { brilho: Some(1), ..Default::default() };
    m.c.monitor.pedir(AlvoLuz::Principal, Operacao::Mudar(mudanca), Box::new(move |r| tx.send(r).unwrap()));
    m.c.monitor.atender_gravacoes();
    assert!(rx.try_recv().unwrap().unwrap().gravou);
    m.itens(Item::todos().len() - 12);
    assert!(m.rx.try_recv().unwrap().unwrap().resumo("x").completa);
}

#[test]
fn uma_copia_por_vez_e_so_pelo_cabo() {
    let mut m = mesa();
    assert_eq!(pedir(&mut m.c).try_recv().unwrap(), Err(ErroCopia::EmAndamento));
    assert!(m.terminar().is_ok());

    let mut c = cena();
    let bloqueio = |c: &mut Cena| pedir(c).try_recv().unwrap();
    assert_eq!(bloqueio(&mut c), Err(ErroCopia::Bloqueada { motivo: MotivoBloqueio::SemTeclado }));
    let r = Simulado::receptor();
    c.plugar("r", &r);
    c.ciclos(1);
    r.limpar();
    assert_eq!(bloqueio(&mut c), Err(ErroCopia::Bloqueada { motivo: MotivoBloqueio::SoPeloCabo }));
    c.monitor.continuar_copia();
    assert!(r.enviados().is_empty());
}

#[test]
fn ao_fechar_o_app_a_copia_responde_e_para() {
    let mut m = mesa();
    m.itens(9);
    let p = m.c.parar.clone();
    let n = m.k.enviados().len();
    m.k.ajustar(|e| e.no_envio = Some((n + 2, Box::new(move || p.store(true, Ordering::Relaxed)))));
    m.itens(1);
    assert!(mensagem(m.rx.try_recv().unwrap()).contains("fechando"));
    assert_eq!(m.k.enviados().len(), n + 3);

    let mut m = mesa();
    m.c.monitor.descartar_copia();
    assert!(mensagem(m.rx.try_recv().unwrap()).contains("fechando"));
}

#[test]
fn cancelar_para_na_hora_e_permite_outra() {
    let mut m = mesa();
    m.itens(9);
    let n = m.k.enviados().len();
    m.c.monitor.cancelar_copia();
    assert_eq!(m.rx.try_recv().unwrap(), Err(ErroCopia::Cancelada));
    assert_eq!(m.c.atual().copia, None);
    m.itens(3);
    assert_eq!(m.k.enviados().len(), n);
    m.c.monitor.cancelar_copia();
    m.rx = pedir(&mut m.c);
    assert!(m.terminar().is_ok());
}

#[test]
fn espera_o_teclado_terminar_de_guardar_antes_de_pedir_paginas() {
    let mut m = mesa();
    m.itens(8);
    m.k.ajustar(|e| e.avisos_soltos = vec![[0x0F, 1]]);
    let antes = m.c.relogio.agora();
    m.itens(1);
    assert!(m.c.relogio.agora() - antes > Duration::from_secs(1), "esperou o fim que não veio");
}

/// Pela thread, com os tempos de verdade.
#[test]
fn fechar_no_meio_nao_deixa_quem_pediu_sem_resposta() {
    let caminho = crate::originais::testes::caminho_de_teste();
    let barramento = || {
        let b = crate::simulado::BarramentoSimulado::default();
        b.plugar("k", &Simulado::cabo());
        b
    };
    let (vi, visto) = channel();
    let publicar = move |e: &Estado| {
        if let Some(p) = &e.copia {
            let _ = vi.send(p.feitos);
        }
    };
    let c = iniciar_com(barramento, caminho.parent().unwrap().into(), SemCopias, publicar).unwrap();
    let (tx, rx) = channel();
    c.ler_tudo(Criar, Box::new(move |r| tx.send(r).unwrap()));
    while visto.recv_timeout(Duration::from_secs(5)).unwrap() < 9 {}
    assert!(c.encerrar());
    assert!(mensagem(rx.recv_timeout(Duration::from_secs(1)).unwrap()).contains("fechando"));
}
