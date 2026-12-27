//! Falhas da F07 e da F08 com canal simulado. A lista está em
//! docs/contratos/F07.md, "Casos de falha a cobrir".
use super::gravacao::*;
use super::testes::{Cena, cena};
use super::*;
use crate::originais::testes::apagar;
use crate::protocolo::luz::{CorPedida, MudancaLuz};
use crate::simulado::{BarramentoSimulado, LUZES, Simulado};
use AlvoLuz::{Lateral, Principal};
use std::sync::Mutex;

pub(super) type Respostas = Arc<Mutex<Vec<(usize, Resultado)>>>;

/// App com a função liberada e o teclado lido pelo cabo.
pub(super) struct Mesa {
    pub c: Cena,
    pub k: Simulado,
    pub respostas: Respostas,
    pub pedidos: usize,
}

impl Drop for Mesa {
    fn drop(&mut self) {
        apagar(&self.c.originais);
    }
}

/// As macros são liberadas por índice, em testes_macros.rs.
pub(super) const LIBERADAS_NOS_TESTES: [Alvo; 7] =
    [Alvo::Principal, Alvo::Lateral, Alvo::Perfil, Alvo::Tecla, Alvo::Sono, Alvo::Debounce, Alvo::Cores];

pub(super) fn mesa() -> Mesa {
    let mut c = cena();
    c.monitor.gravacoes.liberadas = LIBERADAS_NOS_TESTES.to_vec();
    let k = Simulado::cabo();
    c.plugar("k", &k);
    c.ciclos(1);
    k.limpar();
    Mesa { c, k, respostas: Respostas::default(), pedidos: 0 }
}

pub(super) fn brilho(b: u8) -> Operacao {
    Operacao::Mudar(MudancaLuz { brilho: Some(b), ..Default::default() })
}
fn modo(m: u8) -> Operacao {
    Operacao::Mudar(MudancaLuz { modo: Some(m), ..Default::default() })
}
fn cor(hex: &str) -> Operacao {
    Operacao::Mudar(MudancaLuz { cor: Some(CorPedida::Fixa { hex: hex.into() }), ..Default::default() })
}
pub(super) const GRAVOU: Resultado = Ok(Gravacao { gravou: true });
pub(super) const JA_ESTAVA: Resultado = Ok(Gravacao { gravou: false });

impl Mesa {
    /// Só enfileira.
    pub(super) fn pedir(&mut self, alvo: impl Into<Alvo>, op: Operacao) {
        let (n, r) = (self.pedidos, self.respostas.clone());
        self.pedidos += 1;
        self.c.monitor.pedir(alvo, op, Box::new(move |x| r.lock().unwrap().push((n, x))));
    }
    /// Pede com o intervalo já vencido e devolve a resposta.
    pub(super) fn fazer(&mut self, alvo: impl Into<Alvo>, op: Operacao) -> Resultado {
        self.c.relogio.esperar(CICLO);
        self.pedir(alvo, op);
        self.c.monitor.atender_gravacoes();
        self.respostas.lock().unwrap().pop().expect("sem resposta").1
    }
    pub(super) fn gravacoes(&self) -> usize {
        let mut n = 0;
        self.k.ajustar(|e| n = e.gravacoes.len());
        n
    }
    pub(super) fn luz(&self, alvo: AlvoLuz) -> [u8; 7] {
        let mut b = [0; 7];
        self.k.ajustar(|e| b = e.luzes[alvo as usize]);
        b
    }
    fn mexer_no_teclado(&self, alvo: AlvoLuz, b: [u8; 7]) {
        self.k.ajustar(|e| e.luzes[alvo as usize] = b);
    }
    /// Executa algo logo antes do enésimo envio a partir de agora.
    pub(super) fn no_envio(&self, n: usize, f: impl FnOnce() + 'static) {
        self.k.limpar();
        self.k.ajustar(|e| e.no_envio = Some((n, Box::new(f))));
    }
}

// Ordem dos envios de uma gravação: 0 = 8F, 1 = 87, 2 = 07, 3 = 87.
const NA_GRAVACAO: usize = 2;

#[test]
fn so_grava_o_que_foi_liberado() {
    assert_eq!(LIBERADAS, [Alvo::Principal, Alvo::Lateral, Alvo::Perfil, Alvo::Tecla, Alvo::Sono, Alvo::Debounce, Alvo::Cores], "só depois do teste no aparelho");
    let mut m = mesa();
    m.c.monitor.gravacoes.liberadas.clear();
    m.c.ciclos(1);
    assert_eq!(m.c.atual().gravacao.bloqueio, Some(MotivoBloqueio::NaoLiberada));
    m.k.limpar();
    for op in [brilho(3), Operacao::Desfazer, Operacao::VoltarAoOriginal] {
        let r = m.fazer(Principal, op);
        assert_eq!(r, Err(ErroGravacao::Bloqueada { motivo: MotivoBloqueio::NaoLiberada }));
    }
    assert!(m.k.enviados().is_empty());
}

#[test]
fn le_grava_uma_vez_e_confere() {
    let mut m = mesa();
    assert_eq!(m.c.atual().gravacao, EstadoDaGravacao {
        bloqueio: None,
        bloqueio_por_alvo: Alvo::TODOS.into_iter().map(|a| (a, (a == Alvo::Macro).then_some(MotivoBloqueio::NaoLiberada))).collect(),
        por_conexao: PorConexao { cabo: LIBERADAS_NOS_TESTES.to_vec(), receptor: LIBERADAS_PELO_RECEPTOR.to_vec() },
        liberadas: LIBERADAS_NOS_TESTES.to_vec(),
        combinacoes_liberadas: true,
        ..Default::default()
    });
    let antes = m.c.atual().revisao;
    assert_eq!(m.fazer(Principal, brilho(3)), GRAVOU);
    assert_eq!(m.k.enviados(), [0x8F, 0x87, 0x07, 0x87]);
    m.k.ajustar(|e| assert_eq!(e.gravacoes[0][..9], [7, 1, 2, 3, 7, 0xFA, 0xFA, 0xFA, 0xFD]));
    let e = m.c.atual();
    assert!(e.revisao > antes);
    assert_eq!(e.configuracao.unwrap().luz_principal.unwrap().brilho, Some(3));
    assert_eq!(e.gravacao.pode_desfazer, [Alvo::Principal]);
    assert_eq!(e.gravacao.original.principal.unwrap().brilho, Some(4));
    assert!(e.gravacao.em_andamento.is_empty());
}

#[test]
fn o_estado_e_publicado_antes_da_resposta() {
    let mut m = mesa();
    let (vistos, brilho_visto) = (m.c.vistos.clone(), Arc::new(Mutex::new(None)));
    // A resposta precisa ser Send; o estado publicado é lido por um ponteiro só do teste.
    struct SoNesteTeste(Rc<RefCell<Vec<Estado>>>);
    unsafe impl Send for SoNesteTeste {}
    let (v, b) = (SoNesteTeste(vistos), brilho_visto.clone());
    m.c.monitor.pedir(
        Principal,
        brilho(1),
        Box::new(move |_| {
            let v = &v;
            let e = v.0.borrow().last().unwrap().clone();
            *b.lock().unwrap() = e.configuracao.unwrap().luz_principal.unwrap().brilho;
        }),
    );
    assert_eq!(m.c.atual().gravacao.em_andamento, [Alvo::Principal]);
    m.c.monitor.atender_gravacoes();
    assert_eq!(*brilho_visto.lock().unwrap(), Some(1));
}

#[test]
fn sem_mudanca_nao_grava_nem_salva_original() {
    let mut m = mesa();
    assert_eq!(m.fazer(Principal, brilho(4)), JA_ESTAVA);
    assert_eq!(m.fazer(Principal, Operacao::Mudar(MudancaLuz::default())), JA_ESTAVA);
    assert_eq!(m.gravacoes(), 0);
    assert!(!m.c.originais.exists());
}

#[test]
fn recusado_nao_grava() {
    let mut m = mesa();
    assert!(matches!(m.fazer(Principal, brilho(5)), Err(ErroGravacao::Recusado { .. })));
    assert_eq!(m.gravacoes(), 0);
}

#[test]
fn pedidos_em_um_segundo_viram_uma_gravacao() {
    let mut m = mesa();
    assert_eq!(m.fazer(Principal, brilho(3)), GRAVOU);
    m.pedir(Principal, brilho(2));
    m.pedir(Principal, brilho(9));
    m.pedir(Principal, cor("#010203"));
    m.pedir(Principal, brilho(1));
    m.c.monitor.atender_gravacoes();
    assert_eq!(m.gravacoes(), 1, "ainda não passou 1 s");
    assert!(m.c.monitor.proxima_gravacao().unwrap() > m.c.relogio.agora());
    m.c.relogio.esperar(Duration::from_secs(1));
    m.c.monitor.atender_gravacoes();
    assert_eq!(m.gravacoes(), 2);
    assert_eq!(m.luz(Principal), [1, 2, 1, 8, 1, 2, 3]);
    let r: Vec<_> = m.respostas.lock().unwrap().drain(..).map(|(_, r)| r).collect();
    assert_eq!((&r[0], &r[2], &r[3]), (&GRAVOU, &GRAVOU, &GRAVOU));
    assert!(matches!(r[1], Err(ErroGravacao::Recusado { .. })), "só o pedido ruim é recusado");
    assert_eq!(m.c.monitor.proxima_gravacao(), None);
}

#[test]
fn mudancas_juntadas_valem_na_ordem_em_que_chegaram() {
    let mut m = mesa();
    m.pedir(Principal, cor("#010203"));
    m.pedir(Principal, modo(3));
    m.pedir(Principal, modo(2));
    m.c.monitor.atender_gravacoes();
    assert_eq!(m.luz(Principal), [2, 2, 4, 8, 1, 2, 3]);
    assert_eq!(m.gravacoes(), 1);
}

#[test]
fn desfazer_refazer_e_voltar_ao_original() {
    let mut m = mesa();
    assert_eq!(m.fazer(Principal, Operacao::Desfazer), Err(ErroGravacao::SemVolta));
    assert_eq!(m.fazer(Principal, Operacao::VoltarAoOriginal), Err(ErroGravacao::SemVolta));
    m.fazer(Principal, brilho(3)).unwrap();
    m.fazer(Principal, modo(3)).unwrap();
    let neon = m.luz(Principal);
    assert_eq!(m.fazer(Principal, Operacao::Desfazer), GRAVOU);
    assert_eq!(m.luz(Principal), [1, 2, 3, 7, 0xFA, 0xFA, 0xFA]);
    assert_eq!(m.fazer(Principal, Operacao::Desfazer), GRAVOU);
    assert_eq!(m.luz(Principal), neon);
    assert_eq!(m.fazer(Principal, Operacao::VoltarAoOriginal), GRAVOU);
    assert_eq!(m.luz(Principal), LUZES[0]);
    assert_eq!(m.fazer(Principal, Operacao::VoltarAoOriginal), JA_ESTAVA);
}

#[test]
fn mudanca_por_fn_antes_de_desfazer_e_respeitada() {
    let mut m = mesa();
    m.fazer(Principal, brilho(3)).unwrap();
    m.mexer_no_teclado(Principal, [2, 2, 3, 7, 0, 0, 0]);
    assert_eq!(m.fazer(Principal, Operacao::Desfazer), Err(ErroGravacao::MudouNoTeclado));
    assert_eq!(m.gravacoes(), 1);
    let e = m.c.atual();
    assert_eq!(e.configuracao.unwrap().luz_principal.unwrap().modo, 2, "mostra o que leu");
    assert!(e.gravacao.pode_desfazer.is_empty());
}

#[test]
fn mudanca_por_fn_antes_de_gravar_e_mantida() {
    let mut m = mesa();
    m.mexer_no_teclado(Principal, [2, 1, 4, 8, 9, 8, 7]);
    assert_eq!(m.fazer(Principal, brilho(2)), GRAVOU);
    assert_eq!(m.luz(Principal), [2, 1, 2, 8, 9, 8, 7], "parte do lido agora, não do que a tela mostrava");
}

#[test]
fn cabo_retirado_antes_do_envio() {
    let mut m = mesa();
    m.k.ajustar(|e| e.envios_ate_desconectar = Some(1));
    assert!(matches!(m.fazer(Principal, brilho(3)), Err(ErroGravacao::SemResposta { .. })));
    assert_eq!(m.gravacoes(), 0);
    m.c.barramento.desplugar("k");
    m.c.ciclos(1);
    let r = m.fazer(Principal, brilho(3));
    assert_eq!(r, Err(ErroGravacao::Bloqueada { motivo: MotivoBloqueio::SemTeclado }));
}

#[test]
fn cabo_retirado_no_envio_ou_na_releitura() {
    for (envios, gravadas) in [(NA_GRAVACAO, 1), (NA_GRAVACAO + 1, 2)] {
        let mut m = mesa();
        m.fazer(Principal, brilho(3)).unwrap();
        m.c.relogio.esperar(CICLO);
        m.k.ajustar(|e| e.envios_ate_desconectar = Some(envios));
        m.pedir(Principal, brilho(2));
        m.pedir(Principal, Operacao::Desfazer);
        m.c.monitor.atender_gravacoes();
        let r: Vec<_> = m.respostas.lock().unwrap().drain(..).map(|(_, r)| r).collect();
        assert!(matches!(r[0], Err(ErroGravacao::Incerto { cabo_saiu: true, .. })), "{:?}", r[0]);
        assert!(matches!(r[1], Err(ErroGravacao::SemResposta { .. })), "a fila é descartada");
        assert!(m.c.atual().gravacao.pode_desfazer.is_empty());

        // Ao voltar: confere o modelo, relê e não reenvia nada.
        m.c.barramento.desplugar("k");
        m.c.ciclos(1);
        m.k.limpar();
        m.k.ajustar(|e| e.envios_ate_desconectar = None);
        m.c.plugar("k", &m.k);
        m.c.ciclos(3);
        assert_eq!(m.k.enviados()[..2], [0x8F, 0x87]);
        assert_eq!(m.gravacoes(), gravadas);
        let lido = m.c.atual().configuracao.unwrap().luz_principal.unwrap().brilho;
        assert_eq!(lido, Some(m.luz(Principal)[2]));
    }
}

#[test]
fn outro_teclado_no_lugar_nao_recebe_nada() {
    let mut m = mesa();
    m.k.ajustar(|e| e.id = 3265);
    let r = m.fazer(Principal, brilho(3));
    assert_eq!(r, Err(ErroGravacao::Bloqueada { motivo: MotivoBloqueio::SemTeclado }));
    assert_eq!(m.k.enviados(), [0x8F]);
    m.c.ciclos(1);
    assert_eq!(m.c.atual().conexao, Conexao::NaoSuportado { id: Some(3265) });
}

#[test]
fn teclado_que_ajusta_ou_ignora_o_valor() {
    type Ajuste = fn(&mut [u8; 7]);
    for (ajuste, brilho_final) in [((|b| b[2] = 1) as Ajuste, 1), (|b| b[2] = 4, 4)] {
        let mut m = mesa();
        m.k.ajustar(|e| e.ao_gravar = Some(ajuste));
        let Err(ErroGravacao::NaoConferiu { lido: Lido::Luz(lido) }) = m.fazer(Principal, brilho(3)) else { panic!() };
        assert_eq!(lido.brilho, Some(brilho_final));
        assert_eq!(m.gravacoes(), 1, "nunca regrava sozinho");
        let e = m.c.atual();
        assert_eq!(e.configuracao.unwrap().luz_principal, Some(lido));
        assert!(e.gravacao.pode_desfazer.is_empty());
    }
}

#[test]
fn outro_programa_gravando_ao_mesmo_tempo() {
    let mut m = mesa();
    let k = m.k.clone();
    m.no_envio(NA_GRAVACAO + 1, move || k.ajustar(|e| e.luzes[0] = [5, 0, 4, 7, 0, 0, 0]));
    let Err(ErroGravacao::NaoConferiu { lido: Lido::Luz(lido) }) = m.fazer(Principal, brilho(3)) else { panic!() };
    assert_eq!(lido.modo, 5);
}

#[test]
fn valor_antigo_por_um_tempo_e_relido_sem_regravar() {
    for (atrasadas, esperado) in [(2, true), (3, false)] {
        let mut m = mesa();
        let k = m.k.clone();
        m.no_envio(NA_GRAVACAO, move || k.ajustar(|e| e.leituras_atrasadas = atrasadas));
        let r = m.fazer(Principal, brilho(3));
        assert_eq!(r == GRAVOU, esperado, "{r:?}");
        assert_eq!(m.k.enviados(), [0x8F, 0x87, 0x07, 0x87, 0x87, 0x87]);
    }
}

#[test]
fn eco_errado_na_releitura_nao_repete_a_gravacao() {
    let mut m = mesa();
    let k = m.k.clone();
    m.no_envio(NA_GRAVACAO + 1, move || k.ajustar(|e| e.ecos_errados = 2));
    assert_eq!(m.fazer(Principal, brilho(3)), GRAVOU);
    assert_eq!(m.gravacoes(), 1);
}

#[test]
fn pedido_devolvido_nao_confirma_que_a_lateral_apagou() {
    let mut m = mesa();
    let k = m.k.clone();
    // O teclado ignora a gravação e só repete os pedidos seguintes.
    m.k.ajustar(|e| e.ao_gravar = Some(|b| *b = LUZES[1]));
    m.no_envio(NA_GRAVACAO + 1, move || k.ajustar(|e| e.so_eco = 3));
    let r = m.fazer(Lateral, modo(0));
    assert!(matches!(r, Err(ErroGravacao::Incerto { cabo_saiu: false, .. })), "{r:?}");
    assert_eq!(m.gravacoes(), 1);
    m.c.ciclos(1);
    assert_eq!(m.c.atual().configuracao.unwrap().luz_lateral.unwrap().modo, LUZES[1][0]);
}

#[test]
fn pedido_devolvido_nao_vira_original_nem_base_da_gravacao() {
    for alvo in AlvoLuz::TODOS {
        let mut m = mesa();
        m.k.ajustar(|e| e.so_eco = 3);
        let r = m.fazer(alvo, modo(2));
        assert!(matches!(r, Err(ErroGravacao::SemResposta { .. })), "{r:?}");
        assert_eq!(m.gravacoes(), 0);
        assert!(!m.c.originais.exists());
        m.k.ajustar(|e| e.so_eco = 1);
        assert_eq!(m.fazer(alvo, modo(2)), GRAVOU, "um só é relido");
        assert_eq!(m.fazer(alvo, Operacao::VoltarAoOriginal), GRAVOU);
        assert_eq!(m.luz(alvo), LUZES[alvo as usize]);
    }
}

#[test]
fn desfazer_devolve_cada_byte_inclusive_o_branco_do_teclado() {
    for antes in [[2, 3, 4, 8, 0xFF, 0xFF, 0xFF], [2, 3, 4, 8, 0xFA, 0xFF, 0xFA], [4, 0, 1, 3, 9, 8, 7]] {
        for alvo in AlvoLuz::TODOS {
            let mut antes = antes;
            if alvo == Principal && antes[0] == 4 {
                antes[3] |= 0x20;
            }
            let mut m = mesa();
            m.mexer_no_teclado(alvo, antes);
            for volta in [Operacao::Desfazer, Operacao::VoltarAoOriginal] {
                assert_eq!(m.fazer(alvo, brilho(2)), GRAVOU);
                let mut esperado = antes;
                esperado[2] = 2;
                assert_eq!(m.luz(alvo), esperado, "só o brilho muda");
                assert_eq!(m.fazer(alvo, volta), GRAVOU);
                assert_eq!(m.luz(alvo), antes);
            }
        }
    }
}

#[test]
fn releitura_que_falha_com_o_cabo_ligado() {
    let mut m = mesa();
    let k = m.k.clone();
    m.no_envio(NA_GRAVACAO + 1, move || k.ajustar(|e| e.ecos_errados = 3));
    let r = m.fazer(Principal, brilho(3));
    assert!(matches!(r, Err(ErroGravacao::Incerto { cabo_saiu: false, .. })), "{r:?}");
    m.c.ciclos(1);
    assert_eq!(m.c.atual().configuracao.unwrap().luz_principal.unwrap().brilho, Some(3), "relido logo depois");
    assert_eq!(m.gravacoes(), 1);
}

#[test]
fn espera_o_fim_da_gravacao_na_memoria() {
    let mut m = mesa();
    m.k.ajustar(|e| e.avisos = vec![[0x0F, 1], [6, 3], [6, 3], [0x0F, 0]]);
    let inicio = m.c.relogio.agora();
    assert_eq!(m.fazer(Principal, brilho(3)), GRAVOU);
    let com_avisos = m.c.relogio.agora() - inicio;
    m.k.ajustar(|e| assert!(e.avisos.is_empty()));
    let inicio = m.c.relogio.agora();
    assert_eq!(m.fazer(Principal, brilho(2)), GRAVOU);
    assert_eq!(com_avisos - (m.c.relogio.agora() - inicio), Duration::from_millis(60));

    // Um início sem fim não prende o app.
    m.k.ajustar(|e| e.avisos = vec![[0x0F, 1]]);
    let inicio = m.c.relogio.agora();
    assert_eq!(m.fazer(Principal, brilho(1)), GRAVOU);
    assert!(m.c.relogio.agora() - inicio < Duration::from_millis(2300));
}

#[test]
fn inicio_avisado_com_atraso_tambem_e_esperado() {
    let mut m = mesa();
    // O primeiro aviso é visto logo após a gravação; o início, só na releitura.
    m.k.ajustar(|e| e.avisos = vec![[6, 3], [0x0F, 1], [0x0F, 0]]);
    assert_eq!(m.fazer(Principal, brilho(3)), GRAVOU);
    m.k.ajustar(|e| assert!(e.avisos.is_empty(), "releu antes do fim: {:?}", e.avisos));
}

#[test]
fn fechar_o_app_nao_encurta_a_espera_pela_memoria() {
    let mut m = mesa();
    let p = m.c.parar.clone();
    m.k.ajustar(|e| e.avisos = vec![[0x0F, 1], [6, 3], [0x0F, 0]]);
    m.no_envio(NA_GRAVACAO, move || p.store(true, Ordering::Relaxed));
    assert!(matches!(m.fazer(Principal, brilho(3)), Err(ErroGravacao::Incerto { .. })));
    m.k.ajustar(|e| assert!(e.avisos.is_empty(), "saiu antes do fim: {:?}", e.avisos));
}

#[test]
fn app_fechando_antes_e_depois_do_envio() {
    let mut m = mesa();
    let p = m.c.parar.clone();
    // O sinal é visto antes do envio seguinte.
    m.no_envio(NA_GRAVACAO - 1, move || p.store(true, Ordering::Relaxed));
    assert!(matches!(m.fazer(Principal, brilho(3)), Err(ErroGravacao::SemResposta { .. })));
    assert_eq!(m.gravacoes(), 0);

    let mut m = mesa();
    let p = m.c.parar.clone();
    m.no_envio(NA_GRAVACAO, move || p.store(true, Ordering::Relaxed));
    let inicio = m.c.relogio.agora();
    let r = m.fazer(Principal, brilho(3));
    assert!(matches!(r, Err(ErroGravacao::Incerto { cabo_saiu: false, .. })), "{r:?}");
    assert_eq!(m.gravacoes(), 1);
    assert!(m.c.relogio.agora() - inicio >= CICLO + Duration::from_millis(100), "espera o teclado terminar");
}

#[test]
fn as_duas_luzes_sao_independentes() {
    let mut m = mesa();
    m.pedir(Principal, brilho(3));
    m.pedir(Lateral, brilho(2));
    assert_eq!(m.c.atual().gravacao.em_andamento, [Alvo::Principal, Alvo::Lateral]);
    m.c.monitor.atender_gravacoes();
    assert_eq!(m.gravacoes(), 2, "o intervalo é de cada alvo");
    assert_eq!(m.luz(Lateral), [4, 3, 2, 7, 0xFF, 0xFF, 0xFF]);
    assert_eq!(m.c.atual().gravacao.pode_desfazer, [Alvo::Principal, Alvo::Lateral]);
    assert_eq!(m.fazer(Lateral, Operacao::Desfazer), GRAVOU);
    assert_eq!((m.luz(Principal)[2], m.luz(Lateral)), (3, LUZES[1]));
    assert_eq!(m.fazer(Lateral, Operacao::VoltarAoOriginal), JA_ESTAVA);
}

#[test]
fn lateral_desligada_e_religada_pelo_app() {
    let mut m = mesa();
    assert_eq!(m.fazer(Lateral, modo(0)), GRAVOU);
    assert_eq!(m.luz(Lateral), [0, 0, 0, 8, 0xFA, 0xFF, 0xFA]);
    assert!(matches!(m.fazer(Lateral, brilho(2)), Err(ErroGravacao::Recusado { .. })));
    m.c.ciclos(3);
    assert_eq!(m.fazer(Lateral, modo(5)), GRAVOU);
    assert_eq!(m.luz(Lateral), [5, 3, 4, 7, 0xFF, 0xFF, 0xFF]);
    assert_eq!(m.fazer(Lateral, Operacao::VoltarAoOriginal), GRAVOU);
    assert_eq!(m.luz(Lateral), LUZES[1]);
}

#[test]
fn lateral_apagada_no_teclado_religa_como_o_app_a_viu() {
    let mut m = mesa();
    m.mexer_no_teclado(Lateral, [0, 0, 0, 8, 0, 0, 0]);
    assert_eq!(m.fazer(Lateral, modo(4)), GRAVOU);
    assert_eq!(m.luz(Lateral), LUZES[1]);
}

#[test]
fn liberar_uma_luz_nao_libera_a_outra() {
    let mut m = mesa();
    m.c.monitor.gravacoes.liberadas = vec![Principal.into()];
    let r = m.fazer(Lateral, brilho(3));
    assert_eq!(r, Err(ErroGravacao::Bloqueada { motivo: MotivoBloqueio::NaoLiberada }));
    assert_eq!(m.fazer(Principal, brilho(3)), GRAVOU);
}

#[test]
fn quem_esta_na_fila_recebe_resposta_ao_fechar() {
    let mut m = mesa();
    m.fazer(Principal, brilho(3)).unwrap();
    m.pedir(Principal, brilho(2));
    m.pedir(Principal, Operacao::Desfazer);
    m.c.monitor.descartar_gravacoes();
    let r = m.respostas.lock().unwrap();
    assert_eq!(r.len(), 2);
    assert!(r.iter().all(|(_, r)| matches!(r, Err(ErroGravacao::SemResposta { .. }))));
}

#[test]
fn sem_salvar_o_original_nao_grava() {
    let mut m = mesa();
    // Um arquivo no lugar da pasta impede a escrita, como um disco cheio.
    let pasta = m.c.originais.parent().unwrap().to_owned();
    std::fs::write(&pasta, "").unwrap();
    let r = m.fazer(Principal, brilho(3));
    std::fs::remove_file(&pasta).unwrap();
    assert!(matches!(r, Err(ErroGravacao::OriginalNaoSalvo { .. })), "{r:?}");
    assert_eq!(m.gravacoes(), 0);
    assert_eq!(m.fazer(Principal, brilho(3)), GRAVOU, "volta a gravar quando dá para salvar");
}

#[test]
fn pelo_receptor_so_leitura() {
    let mut c = cena();
    c.monitor.gravacoes.liberadas = LIBERADAS_NOS_TESTES.to_vec();
    c.monitor.gravacoes.pelo_receptor.clear();
    let r = Simulado::receptor();
    c.plugar("r", &r);
    c.ciclos(1);
    assert_eq!(c.atual().gravacao.bloqueio, Some(MotivoBloqueio::SoPeloCabo));
}

#[test]
fn controle_atende_pela_thread() {
    let caminho = crate::originais::testes::caminho_de_teste();
    let c = iniciar_com(BarramentoSimulado::default, caminho.parent().unwrap().into(), SemCopias, |_| {}).unwrap();
    let (tx, rx) = channel();
    c.gravar(Principal, brilho(3), Box::new(move |r| tx.send(r).unwrap()));
    let r = rx.recv_timeout(Duration::from_secs(2)).unwrap();
    assert_eq!(r, Err(ErroGravacao::Bloqueada { motivo: MotivoBloqueio::SemTeclado }));
    assert!(c.encerrar());
}

#[test]
fn formato_que_a_tela_recebe() {
    let json = |e: &ErroGravacao| serde_json::to_value(e).unwrap();
    let e = ErroGravacao::Incerto { cabo_saiu: true, causa: None, mensagem: "x".into() };
    assert_eq!(json(&e), serde_json::json!({"tipo": "incerto", "caboSaiu": true, "causa": null, "mensagem": "x"}));
    let e = ErroGravacao::Incerto { cabo_saiu: false, causa: Some(Causa::CaboLigado), mensagem: "x".into() };
    assert_eq!(json(&e)["causa"], "caboLigado");
    assert_eq!(serde_json::to_value(Causa::ReceptorCaiu).unwrap(), "receptorCaiu");
    let e = ErroGravacao::TecladoDormiu { enviado: true };
    assert_eq!(json(&e), serde_json::json!({"tipo": "tecladoDormiu", "enviado": true}));
    let e = ErroGravacao::Bloqueada { motivo: MotivoBloqueio::SoPeloCabo };
    assert_eq!(json(&e), serde_json::json!({"tipo": "bloqueada", "motivo": "soPeloCabo"}));
    assert_eq!(json(&ErroGravacao::MudouNoTeclado), serde_json::json!({"tipo": "mudouNoTeclado"}));
    let estado = serde_json::to_value(mesa().c.atual()).unwrap();
    assert_eq!(
        estado["gravacao"],
        serde_json::json!({
            "bloqueio": null,
            "bloqueioPorAlvo": {"principal": null, "lateral": null, "perfil": null, "tecla": null, "sono": null, "debounce": null, "cores": null, "macro": "naoLiberada"},
            "porConexao": {"cabo": ["principal", "lateral", "perfil", "tecla", "sono", "debounce", "cores"], "receptor": ["principal", "lateral", "perfil", "tecla", "sono", "debounce", "cores"]},
            "liberadas": ["principal", "lateral", "perfil", "tecla", "sono", "debounce", "cores"], "combinacoesLiberadas": true,
            "macrosLiberadas": [], "limparLiberado": false, "tiposDeMacroLiberados": [],
            "emAndamento": [], "podeDesfazer": [], "original": {"principal": null, "lateral": null, "sono": null, "debounce": null}
        })
    );
    assert!(estado["configuracao"].get("luzes").is_none());
}
