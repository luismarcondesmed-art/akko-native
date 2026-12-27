use super::portas::PortasInstaveis;
use super::*;
use crate::originais::testes::caminho_de_teste;
use crate::protocolo::leitura::Cor;
use crate::simulado::{BarramentoSimulado, RelogioSimulado, Simulado};
use std::cell::RefCell;

pub(super) type Publicar = Box<dyn FnMut(&Estado)>;

pub(super) struct Cena {
    pub barramento: BarramentoSimulado,
    pub relogio: Rc<RelogioSimulado>,
    pub vistos: Rc<RefCell<Vec<Estado>>>,
    pub parar: Arc<AtomicBool>,
    /// A pasta só passa a existir se algo for gravado.
    pub originais: PathBuf,
    pub portas: PathBuf,
    pub monitor: Monitor<BarramentoSimulado, Publicar>,
}

/// Ciclos até a próxima consulta com o painel na tela.
pub(super) const ATE_CONSULTAR: usize = INTERVALO_STATUS_PRONTO.as_secs() as usize + 1;

pub(super) fn cena() -> Cena {
    let originais = caminho_de_teste();
    let portas = caminho_de_teste();
    let barramento = BarramentoSimulado::default();
    let relogio = Rc::new(RelogioSimulado::default());
    let vistos = Rc::new(RefCell::new(vec![]));
    let v = vistos.clone();
    let publicar: Publicar = Box::new(move |e| v.borrow_mut().push(e.clone()));
    let parar = Arc::new(AtomicBool::new(false));
    let monitor = Monitor::novo(barramento.clone(), relogio.clone(), parar.clone(), Guardados { originais: Originais::abrir(originais.clone()), copias: Box::new(|_| vec![]), copias_das_macros: Box::new(|_| vec![]), portas: PortasInstaveis::abrir(portas.clone()) }, publicar);
    Cena { barramento, relogio, vistos, parar, originais, portas, monitor }
}

impl Cena {
    pub fn plugar(&self, nome: &str, s: &Simulado) {
        self.barramento.plugar(nome, s);
    }
    pub fn ciclos(&mut self, n: usize) {
        for _ in 0..n {
            self.relogio.esperar(CICLO);
            self.monitor.passo();
        }
    }
    pub fn atual(&self) -> Estado {
        self.vistos.borrow().last().unwrap().clone()
    }
    fn conexoes(&self) -> Vec<Conexao> {
        let mut c: Vec<_> = self.vistos.borrow().iter().map(|e| e.conexao.clone()).collect();
        c.dedup();
        c
    }
}

#[test]
fn sem_nada_plugado() {
    let mut c = cena();
    c.ciclos(3);
    assert_eq!(c.conexoes(), vec![Conexao::SemDispositivo]);
    assert_eq!(c.vistos.borrow().len(), 1, "não repete o mesmo estado");
}

#[test]
fn cabo_com_as_respostas_reais() {
    let mut c = cena();
    let k = Simulado::cabo();
    c.plugar("k", &k);
    c.ciclos(1);
    assert_eq!(c.conexoes(), vec![Conexao::Identificando, Conexao::Cabo]);
    let e = c.atual();
    assert_eq!(e.teclado, Some(Teclado { id: 3095, modelo: "5087 V3", firmware: "1.09".into() }));
    let cfg = e.configuracao.unwrap();
    assert!(cfg.falhas.is_empty());
    assert_eq!(cfg.luz_principal.unwrap().cor, Some(Cor::ArcoIris));
    assert_eq!(cfg.sono.unwrap().bluetooth_profundo, 900);
    assert_eq!(e.bateria, None);
    assert_eq!(k.enviados(), vec![0x8F, 0x87, 0x88, 0x91, 0x84, 0x89, 0x86, 0x80]);
}

#[test]
fn plugar_e_desplugar() {
    let mut c = cena();
    c.ciclos(1);
    c.plugar("k", &Simulado::cabo());
    c.ciclos(1);
    c.barramento.desplugar("k");
    c.ciclos(1);
    assert_eq!(
        c.conexoes(),
        vec![Conexao::SemDispositivo, Conexao::Identificando, Conexao::Cabo, Conexao::SemDispositivo]
    );
    assert_eq!(c.atual().configuracao, None);
}

#[test]
fn outro_modelo_nao_recebe_mais_comandos() {
    let mut c = cena();
    let k = Simulado::cabo();
    k.ajustar(|e| e.id = 3265);
    c.plugar("k", &k);
    c.ciclos(30);
    assert_eq!(c.atual().conexao, Conexao::NaoSuportado { id: Some(3265) });
    assert_eq!(k.enviados(), vec![0x8F]);
}

#[test]
fn com_o_cabo_nada_e_enviado_ao_receptor() {
    let mut c = cena();
    let r = Simulado::receptor();
    r.ajustar(|e| (e.bateria, e.byte3) = (100, 1));
    c.plugar("r", &r);
    c.plugar("k", &Simulado::cabo());
    c.ciclos(10);
    let e = c.atual();
    assert_eq!(e.conexao, Conexao::Cabo);
    assert!(e.receptor_presente);
    assert_eq!(e.bateria, None);
    assert_eq!(r.enviados(), Vec::<u8>::new());
}

#[test]
fn tirar_o_cabo_passa_para_o_receptor_e_volta() {
    let mut c = cena();
    c.plugar("r", &Simulado::receptor());
    c.plugar("k", &Simulado::cabo());
    c.ciclos(2);
    c.barramento.desplugar("k");
    c.ciclos(1);
    let e = c.atual();
    assert_eq!(e.conexao, Conexao::Receptor);
    assert_eq!(e.bateria, Some(Bateria { percentual: 80, atual: true }));
    assert!(e.configuracao.unwrap().falhas.is_empty());
    c.plugar("k", &Simulado::cabo());
    c.ciclos(1);
    assert_eq!(c.atual().conexao, Conexao::Cabo);
}

#[test]
fn receptor_acompanha_bateria_e_teclado_desligado() {
    let mut c = cena();
    let r = Simulado::receptor();
    c.plugar("r", &r);
    c.ciclos(1);
    r.ajustar(|e| e.bateria = 79);
    c.ciclos(ATE_CONSULTAR);
    assert_eq!(c.atual().bateria, Some(Bateria { percentual: 79, atual: true }));
    r.ajustar(|e| e.byte3 = 1);
    c.ciclos(ATE_CONSULTAR);
    let e = c.atual();
    assert_eq!(e.conexao, Conexao::ReceptorSemTeclado { detalhe: None });
    assert_eq!(e.bateria, Some(Bateria { percentual: 79, atual: false }));
    r.ajustar(|e| e.byte3 = 0);
    c.ciclos(3);
    assert_eq!(c.atual().conexao, Conexao::Receptor);
}

#[test]
fn receptor_cujo_teclado_nao_responde() {
    let mut c = cena();
    let r = Simulado::receptor();
    r.ajustar(|e| e.radio_pronto = false);
    c.plugar("r", &r);
    c.ciclos(5);
    let detalhe = Some("O receptor não ficou pronto para enviar".to_string());
    assert_eq!(c.conexoes(), vec![Conexao::Identificando, Conexao::ReceptorSemTeclado { detalhe }]);
    assert!(r.enviados().iter().all(|x| *x == 0xF7));
    r.ajustar(|e| e.radio_pronto = true);
    c.ciclos(12);
    assert_eq!(c.atual().conexao, Conexao::Receptor);
}

#[test]
fn leitura_que_falha_e_mostrada_sem_derrubar_as_outras() {
    let mut c = cena();
    let k = Simulado::cabo();
    k.ajustar(|e| e.sempre_errado = vec![0x88]);
    c.plugar("k", &k);
    c.ciclos(1);
    let cfg = c.atual().configuracao.unwrap();
    assert_eq!(cfg.luz_lateral, None);
    assert_eq!(cfg.falhas.len(), 1);
    assert_eq!(cfg.falhas[0].item, "luzLateral");
    assert!(cfg.sono.is_some());
}

#[test]
fn desconexao_no_meio_da_leitura_vira_erro_e_se_recupera() {
    let mut c = cena();
    let k = Simulado::cabo();
    k.ajustar(|e| e.envios_ate_desconectar = Some(3));
    c.plugar("k", &k);
    c.ciclos(1);
    assert!(matches!(c.atual().conexao, Conexao::Erro { .. }));
    assert_eq!(c.atual().configuracao, None);
    k.ajustar(|e| e.envios_ate_desconectar = None);
    c.ciclos(4);
    assert_eq!(c.atual().conexao, Conexao::Cabo);
}

#[test]
fn receptor_desconectado_no_meio_da_leitura() {
    let mut c = cena();
    let r = Simulado::receptor();
    r.ajustar(|e| e.envios_ate_desconectar = Some(8));
    c.plugar("r", &r);
    c.ciclos(1);
    assert_eq!(c.atual().conexao, Conexao::Identificando);
    c.barramento.desplugar("r");
    c.ciclos(6);
    assert_eq!(c.atual().conexao, Conexao::SemDispositivo);
}

#[test]
fn trocar_de_teclado_rapido_e_percebido_pelo_batimento() {
    let mut c = cena();
    let k = Simulado::cabo();
    c.plugar("k", &k);
    c.ciclos(1);
    k.ajustar(|e| e.id = 3265);
    c.ciclos(4);
    assert_eq!(c.atual().conexao, Conexao::NaoSuportado { id: Some(3265) });
}

#[test]
fn falha_ao_abrir_mostra_a_mensagem_sem_piscar() {
    let mut c = cena();
    c.barramento.falha_ao_abrir.set(true);
    c.plugar("k", &Simulado::cabo());
    c.ciclos(1);
    assert!(matches!(c.atual().conexao, Conexao::Erro { .. }));
    let antes = c.vistos.borrow().len();
    c.ciclos(10);
    assert_eq!(c.vistos.borrow().len(), antes);
}

#[test]
fn reler_mantem_o_painel_e_sinaliza_a_leitura() {
    let mut c = cena();
    let k = Simulado::cabo();
    c.plugar("k", &k);
    c.ciclos(1);
    k.limpar();
    let antes = c.vistos.borrow().len();
    c.monitor.reler();
    assert_eq!(k.enviados().len(), 8);
    let vistos = c.vistos.borrow();
    assert!(vistos[antes..].iter().all(|e| e.conexao == Conexao::Cabo && e.configuracao.is_some()));
    assert!(vistos[antes].lendo && !vistos.last().unwrap().lendo);
    assert!(vistos.windows(2).all(|p| p[1].revisao > p[0].revisao));
}

#[test]
fn reler_pelo_receptor() {
    let mut c = cena();
    let r = Simulado::receptor();
    c.plugar("r", &r);
    c.ciclos(1);
    r.limpar();
    c.monitor.reler();
    assert!(r.enviados().contains(&0x87));
    assert_eq!(c.atual().conexao, Conexao::Receptor);
}

#[test]
fn retirar_o_receptor_nao_e_tratado_como_defeito() {
    let mut c = cena();
    c.plugar("r", &Simulado::receptor());
    c.ciclos(3);
    c.barramento.desplugar("r");
    c.ciclos(1);
    assert_eq!(c.atual().conexao, Conexao::SemDispositivo);
    c.ciclos(5);
    c.plugar("r", &Simulado::receptor());
    c.ciclos(1);
    assert_eq!(c.atual().conexao, Conexao::Receptor);
}

#[test]
fn cabo_plugado_no_meio_da_leitura_silencia_o_receptor_na_hora() {
    for quando in 1..33 {
        let mut c = cena();
        let r = Simulado::receptor();
        let (b, k) = (c.barramento.clone(), Simulado::cabo());
        r.ajustar(|e| e.no_envio = Some((quando, Box::new(move || b.plugar("k", &k)))));
        c.plugar("r", &r);
        c.ciclos(1);
        // O envio em que o cabo entrou já estava a caminho.
        assert_eq!(r.enviados().len(), quando + 1);
        assert_eq!(c.atual().conexao, Conexao::Cabo, "sem esperar o próximo ciclo");
        c.ciclos(10);
        assert_eq!(r.enviados().len(), quando + 1);
    }
}

#[test]
fn cabo_que_nao_responde_tambem_silencia_o_receptor() {
    let mut c = cena();
    let (r, k) = (Simulado::receptor(), Simulado::cabo());
    k.ajustar(|e| e.ecos_errados = usize::MAX);
    c.plugar("r", &r);
    c.plugar("k", &k);
    c.ciclos(20);
    assert!(matches!(c.atual().conexao, Conexao::Erro { .. }));
    assert_eq!(r.enviados(), Vec::<u8>::new());
}

#[test]
fn outro_teclado_no_cabo_nao_impede_o_receptor() {
    let mut c = cena();
    let k = Simulado::cabo();
    k.ajustar(|e| e.id = 3265);
    c.plugar("k", &k);
    let r = Simulado::receptor();
    c.plugar("r", &r);
    c.ciclos(2);
    assert_eq!(c.atual().conexao, Conexao::Receptor);
    r.ajustar(|e| e.byte3 = 1);
    c.ciclos(ATE_CONSULTAR);
    assert_eq!(c.atual().conexao, Conexao::ReceptorSemTeclado { detalhe: None });
}

#[test]
fn outro_produto_do_fabricante_nao_e_aberto() {
    let mut c = cena();
    c.barramento.plugar_desconhecido("mouse");
    c.ciclos(5);
    assert_eq!(c.conexoes(), vec![Conexao::NaoSuportado { id: None }]);
    c.plugar("k", &Simulado::cabo());
    c.ciclos(1);
    assert_eq!(c.atual().conexao, Conexao::Cabo);
}

#[test]
fn item_que_falhou_e_relido_sozinho_sem_tocar_nos_outros() {
    let mut c = cena();
    let k = Simulado::cabo();
    k.ajustar(|e| e.sempre_errado = vec![0x88]);
    c.plugar("k", &k);
    c.ciclos(1);
    k.limpar();
    k.ajustar(|e| e.sempre_errado = vec![]);
    c.ciclos(8);
    let cfg = c.atual().configuracao.unwrap();
    assert!(cfg.falhas.is_empty() && cfg.luz_lateral.is_some() && cfg.sono.is_some());
    let lidos: Vec<_> = k.enviados().into_iter().filter(|x| *x != 0x8F).collect();
    assert_eq!(lidos, vec![0x88]);
}

#[test]
fn item_que_nunca_responde_nao_e_pedido_para_sempre() {
    for s in [Simulado::cabo(), Simulado::receptor()] {
        let mut c = cena();
        s.ajustar(|e| e.sempre_errado = vec![0x88]);
        c.plugar("x", &s);
        c.ciclos(300);
        let vezes = s.enviados().iter().filter(|x| **x == 0x88).count();
        assert_eq!(vezes, 3 * (1 + ESPERA_PARA_COMPLETAR.len()), "3 pedidos por leitura");
        assert_eq!(c.atual().configuracao.unwrap().falhas.len(), 1);
    }
}

#[test]
fn status_invalido_isolado_nao_conta_como_queda() {
    let mut c = cena();
    let r = Simulado::receptor();
    c.plugar("r", &r);
    c.ciclos(1);
    r.ajustar(|e| e.status_invalidos = 3);
    let antes = c.vistos.borrow().len();
    c.ciclos(ATE_CONSULTAR + 9);
    assert_eq!(c.vistos.borrow().len(), antes, "nada muda na tela");
    r.ajustar(|e| e.status_invalidos = usize::MAX);
    c.ciclos(ATE_CONSULTAR + 9);
    assert!(matches!(c.atual().conexao, Conexao::Erro { .. }));
}

#[test]
fn resposta_sem_modelo_e_tentada_de_novo() {
    let mut c = cena();
    let k = Simulado::cabo();
    k.ajustar(|e| e.id = 0);
    c.plugar("k", &k);
    c.ciclos(1);
    assert!(matches!(c.atual().conexao, Conexao::Erro { .. }));
    k.ajustar(|e| e.id = 3095);
    c.ciclos(4);
    assert_eq!(c.atual().conexao, Conexao::Cabo);
}

#[test]
fn ao_fechar_nao_envia_mais_nada() {
    let mut c = cena();
    let r = Simulado::receptor();
    let p = c.parar.clone();
    r.ajustar(|e| e.no_envio = Some((3, Box::new(move || p.store(true, Ordering::Relaxed)))));
    c.plugar("r", &r);
    c.ciclos(3);
    assert_eq!(r.enviados().len(), 4);
}

#[test]
fn encerrar_termina_a_thread() {
    let c = iniciar_com(BarramentoSimulado::default, caminho_de_teste(), SemCopias, |_| {}).unwrap();
    assert!(c.reler());
    let inicio = Instant::now();
    assert!(c.encerrar());
    assert!(inicio.elapsed() < Duration::from_millis(500));
    assert!(!c.reler());
}
