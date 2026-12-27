//! F09 com canal simulado. Regras em docs/contratos/F09.md.
use super::gravacao::*;
use super::testes_gravacao::{GRAVOU, JA_ESTAVA, Mesa, brilho, mesa};
use super::*;
use crate::simulado::Simulado;
use Alvo::Perfil;
use AlvoLuz::{Lateral, Principal};

// Ordem dos envios: 0 = 8F, 1 = 84, 2 = 04, 3 = 84, depois o painel, em que o 84
// é o quinto (8).
const PAINEL: [u8; 8] = [0x8F, 0x87, 0x88, 0x91, 0x84, 0x89, 0x86, 0x80];
const NA_TROCA: usize = 2;
const NO_PAINEL: usize = 4;

fn ir(numero: u8) -> Operacao {
    Operacao::IrParaPerfil(numero)
}

impl Mesa {
    fn numero(&self) -> u8 {
        self.c.atual().configuracao.unwrap().perfil.unwrap().numero
    }
    fn no_perfil(self, p: u8) -> Self {
        self.k.ajustar(|e| e.perfil = p);
        let mut m = self;
        m.c.monitor.reler();
        m.k.limpar();
        m
    }
    /// Como Fn+F9 a F12: muda sozinho e avisa.
    fn trocar_por_fn(&self, p: u8) {
        self.k.ajustar(|e| {
            e.perfil = p;
            e.avisos_soltos.push([1, p]);
        });
    }
}

#[test]
fn perfil_fora_da_lista_fica_bloqueado() {
    let mut m = mesa();
    m.c.monitor.gravacoes.liberadas = vec![Alvo::Principal, Alvo::Lateral];
    let r = m.fazer(Perfil, ir(2));
    assert_eq!(r, Err(ErroGravacao::Bloqueada { motivo: MotivoBloqueio::NaoLiberada }));
    assert!(m.k.enviados().is_empty());
}

#[test]
fn troca_rele_o_painel_e_so_entao_responde() {
    let mut m = mesa();
    // Se a luz for por perfil, a tela precisa mostrar a do perfil novo.
    let k = m.k.clone();
    m.no_envio(NO_PAINEL, move || k.ajustar(|e| e.luzes[0] = [2, 0, 1, 7, 0, 0, 0]));
    m.c.vistos.borrow_mut().clear();
    assert_eq!(m.fazer(Perfil, ir(2)), GRAVOU);
    assert_eq!(m.k.enviados(), [&[0x8F, 0x84, 0x04, 0x84][..], &PAINEL].concat());
    m.k.ajustar(|e| assert_eq!(e.gravacoes[0][..8], [4, 1, 0, 0, 0, 0, 0, 0xFA]));
    assert_eq!(m.numero(), 2);
    let e = m.c.atual();
    assert_eq!(e.configuracao.unwrap().luz_principal.unwrap().modo, 2);
    assert!(!e.lendo && e.gravacao.em_andamento.is_empty());
    let vistos = m.c.vistos.borrow();
    assert!(vistos.iter().any(|e| e.lendo && e.gravacao.em_andamento == [Perfil]));
}

#[test]
fn perfil_que_ja_esta_ativo_nao_e_gravado() {
    let mut m = mesa();
    assert_eq!(m.fazer(Perfil, ir(1)), JA_ESTAVA);
    assert_eq!(m.k.enviados(), [0x8F, 0x84]);
    // Mudou no teclado sem aviso: não grava, mas o painel é outro.
    m.k.ajustar(|e| e.perfil = 2);
    assert_eq!(m.fazer(Perfil, ir(3)), JA_ESTAVA);
    assert_eq!((m.numero(), m.gravacoes()), (3, 0));
}

#[test]
fn resposta_vazia_antes_da_troca_nao_passa_por_perfil_1() {
    // Está no 3; a leitura de antes da troca vem vazia, como se fosse o 1.
    let mut m = mesa().no_perfil(2);
    m.k.ajustar(|e| e.perfil_so_eco = 1);
    assert_eq!(m.fazer(Perfil, ir(1)), GRAVOU);
    assert_eq!((m.numero(), m.gravacoes()), (1, 1));

    // O app acha que está no 1, mas há um aviso de que não está.
    let mut m = mesa();
    let k = m.k.clone();
    m.c.relogio.esperar(CICLO);
    m.no_envio(1, move || {
        k.ajustar(|e| {
            e.perfil = 2;
            e.perfil_so_eco = 1;
            e.avisos_soltos.push([1, 2]);
        })
    });
    assert_eq!(m.fazer(Perfil, ir(1)), GRAVOU);
    assert_eq!((m.numero(), m.gravacoes()), (1, 1));
}

#[test]
fn luz_pedida_para_um_perfil_que_nao_veio_e_descartada() {
    let mut m = mesa();
    m.k.ajustar(|e| e.ao_trocar = Some(|_| 0));
    m.c.relogio.esperar(CICLO);
    m.pedir(Perfil, ir(2));
    m.pedir(Principal, brilho(3));
    m.pedir(Perfil, ir(3));
    m.pedir(Lateral, brilho(2));
    m.c.monitor.atender_gravacoes();
    {
        let r = m.respostas.lock().unwrap();
        assert_eq!(r.len(), 2);
        assert!(matches!(r[0], (0, Err(ErroGravacao::NaoConferiu { .. }))), "{:?}", r[0]);
        assert!(matches!(r[1], (1, Err(ErroGravacao::SemResposta { .. }))), "{:?}", r[1]);
    }
    // A outra troca e a luz dela seguem.
    m.k.ajustar(|e| e.ao_trocar = None);
    for _ in 0..2 {
        m.c.relogio.esperar(CICLO);
        m.c.monitor.atender_gravacoes();
    }
    assert_eq!((m.numero(), m.luz(Principal)[2], m.luz(Lateral)[2]), (3, 4, 2));
    assert_eq!(m.respostas.lock().unwrap().len(), 4);
}

#[test]
fn avisos_sem_novidade_nao_viram_releitura_sem_fim() {
    for p in [0, 9, 0xFF] {
        let mut m = mesa();
        m.fazer(Principal, brilho(3)).unwrap();
        m.k.limpar();
        // Um aviso novo a cada segundo, como se a própria leitura o provocasse.
        for _ in 0..60 {
            m.k.ajustar(|e| e.avisos_soltos = vec![[1, p]; 3]);
            m.c.ciclos(1);
        }
        let releituras = m.k.enviados().iter().filter(|c| **c == 0x84).count();
        assert!((2..=9).contains(&releituras), "{p}: {releituras}");
        assert_eq!(m.c.atual().gravacao.pode_desfazer.is_empty(), p != 0, "o mesmo perfil não invalida o desfazer");
        // Passada a enxurrada, a espera volta a ser a mais curta.
        m.k.ajustar(|e| e.avisos_soltos.clear());
        m.c.ciclos(75);
        m.k.ajustar(|e| e.avisos_soltos.push([1, 0]));
        m.c.ciclos(4);
        m.trocar_por_fn(1);
        m.c.ciclos(1);
        assert_eq!(m.numero(), 2);
    }
}

#[test]
fn troca_real_durante_a_espera_nao_se_perde() {
    let mut m = mesa();
    m.fazer(Principal, brilho(3)).unwrap();
    m.k.ajustar(|e| e.avisos_soltos = vec![[1, 0]]);
    m.c.ciclos(1);
    m.trocar_por_fn(2);
    assert_eq!(m.fazer(Principal, Operacao::Desfazer), Err(ErroGravacao::SemVolta), "mesmo antes de reler");
    m.c.ciclos(3);
    assert_eq!(m.numero(), 3);
}

#[test]
fn aviso_e_leitura_que_discordam_sao_conferidos_mais_uma_vez() {
    let mut m = mesa();
    m.fazer(Principal, brilho(3)).unwrap();
    m.trocar_por_fn(2);
    m.k.ajustar(|e| e.perfil_so_eco = 1);
    m.c.ciclos(2);
    assert_eq!(m.numero(), 3);
    assert!(m.c.atual().gravacao.pode_desfazer.is_empty());
    m.k.limpar();
    m.c.ciclos(3);
    assert!(!m.k.enviados().contains(&0x84), "só mais uma");
}

#[test]
fn numero_fora_da_faixa_e_recusado() {
    let mut m = mesa();
    for n in [0, 5, 255] {
        assert!(matches!(m.fazer(Perfil, ir(n)), Err(ErroGravacao::Recusado { .. })), "{n}");
    }
    assert!(m.k.enviados().is_empty());
}

#[test]
fn voltar_ao_perfil_1_com_duas_leituras() {
    let mut m = mesa().no_perfil(2);
    assert_eq!(m.fazer(Perfil, ir(1)), GRAVOU);
    assert_eq!(m.numero(), 1);
}

#[test]
fn eco_vazio_nao_confirma_o_perfil_1() {
    // O teclado ignora a troca e devolve só o pedido na primeira leitura.
    let mut m = mesa().no_perfil(2);
    let k = m.k.clone();
    m.no_envio(NA_TROCA, move || {
        k.ajustar(|e| {
            e.ao_trocar = Some(|_| 2);
            e.perfil_so_eco = 1;
        })
    });
    let Err(ErroGravacao::NaoConferiu { lido: Lido::Perfil(p) }) = m.fazer(Perfil, ir(1)) else { panic!() };
    assert_eq!((p.numero, m.numero()), (3, 3));

    // Só a última leitura diz "1": sem um segundo sinal, é incerto.
    for avisos in [vec![], vec![[1, 0]]] {
        let mut m = mesa().no_perfil(2);
        let (k, avisou) = (m.k.clone(), !avisos.is_empty());
        m.no_envio(NA_TROCA, move || {
            k.ajustar(|e| {
                e.perfis_atrasados = 3;
                e.avisos = avisos;
            })
        });
        let r = m.fazer(Perfil, ir(1));
        if avisou {
            assert_eq!(r, GRAVOU, "o aviso é o segundo sinal");
        } else {
            assert!(matches!(r, Err(ErroGravacao::Incerto { cabo_saiu: false, .. })), "{r:?}");
            m.c.ciclos(1);
            assert_eq!(m.k.enviados()[m.k.enviados().len() - 8..], PAINEL, "relê logo depois");
        }
        assert_eq!(m.gravacoes(), 1);
    }
}

#[test]
fn teclado_que_ignora_a_troca_ou_vai_para_outro() {
    for (ajuste, fica) in [((|_| 0) as fn(u8) -> u8, 1), (|_| 3, 4)] {
        let mut m = mesa();
        m.k.ajustar(|e| e.ao_trocar = Some(ajuste));
        let Err(ErroGravacao::NaoConferiu { lido: Lido::Perfil(p) }) = m.fazer(Perfil, ir(2)) else { panic!() };
        assert_eq!((p.numero, m.numero(), m.gravacoes()), (fica, fica, 1));
    }
}

#[test]
fn valor_antigo_por_um_tempo_nao_repete_a_troca() {
    let mut m = mesa();
    let k = m.k.clone();
    m.no_envio(NA_TROCA, move || k.ajustar(|e| e.perfis_atrasados = 2));
    assert_eq!(m.fazer(Perfil, ir(4)), GRAVOU);
    assert_eq!(m.gravacoes(), 1);
}

#[test]
fn trocar_descarta_o_desfazer_das_luzes() {
    let mut m = mesa();
    m.fazer(Principal, brilho(3)).unwrap();
    m.fazer(Lateral, brilho(3)).unwrap();
    assert_eq!(m.c.atual().gravacao.pode_desfazer, [Alvo::Principal, Alvo::Lateral]);
    assert_eq!(m.fazer(Perfil, ir(2)), GRAVOU);
    assert!(m.c.atual().gravacao.pode_desfazer.is_empty());
    assert_eq!(m.fazer(Principal, Operacao::Desfazer), Err(ErroGravacao::SemVolta));
    assert_eq!(m.fazer(Principal, Operacao::VoltarAoOriginal), GRAVOU, "o original continua valendo");
}

#[test]
fn trocas_seguidas_viram_uma() {
    let mut m = mesa();
    m.fazer(Perfil, ir(2)).unwrap();
    for n in [3, 9, 4] {
        m.pedir(Perfil, ir(n));
    }
    m.c.monitor.atender_gravacoes();
    assert_eq!(m.gravacoes(), 1, "ainda não passou 1 s");
    m.c.relogio.esperar(CICLO);
    m.c.monitor.atender_gravacoes();
    assert_eq!((m.numero(), m.gravacoes()), (4, 2));
    let r: Vec<_> = m.respostas.lock().unwrap().drain(..).map(|(_, r)| r).collect();
    assert_eq!((&r[0], &r[2]), (&GRAVOU, &GRAVOU));
    assert!(matches!(r[1], Err(ErroGravacao::Recusado { .. })));
}

#[test]
fn a_ordem_entre_luz_e_perfil_e_mantida() {
    let mut m = mesa();
    m.fazer(Principal, brilho(1)).unwrap();
    m.k.limpar();
    m.pedir(Principal, brilho(2)); // espera o intervalo de 1 s
    m.pedir(Perfil, ir(2));
    m.pedir(Principal, brilho(3));
    m.pedir(Lateral, brilho(0));
    m.c.monitor.atender_gravacoes();
    assert!(m.k.enviados().is_empty(), "o perfil espera a luz pedida antes dele");
    for _ in 0..4 {
        m.c.relogio.esperar(m.c.monitor.proxima_gravacao().unwrap_or_default().saturating_sub(m.c.relogio.agora()));
        m.c.monitor.atender_gravacoes();
    }
    let gravados: Vec<_> = m.k.enviados().into_iter().filter(|c| *c < 0x80).collect();
    assert_eq!((gravados[0], gravados[1], gravados.len()), (7, 4, 4), "{gravados:?}");
    assert_eq!(m.c.monitor.proxima_gravacao(), None);
}

#[test]
fn cabo_retirado_na_troca_ou_na_releitura() {
    for envios in NA_TROCA..NA_TROCA + 2 + PAINEL.len() {
        let mut m = mesa();
        m.c.relogio.esperar(CICLO);
        m.k.ajustar(|e| e.envios_ate_desconectar = Some(envios));
        m.pedir(Perfil, ir(2));
        m.pedir(Principal, brilho(3));
        m.c.monitor.atender_gravacoes();
        let r: Vec<_> = m.respostas.lock().unwrap().drain(..).map(|(_, r)| r).collect();
        assert_eq!(r.len(), 2, "todos recebem resposta");
        assert!(matches!(r[0], Err(ErroGravacao::Incerto { cabo_saiu: true, .. })), "{envios}: {:?}", r[0]);
        assert!(matches!(r[1], Err(ErroGravacao::SemResposta { .. })), "a luz era para o perfil novo");
        assert!(!m.c.atual().lendo);

        let antes = m.gravacoes();
        m.c.barramento.desplugar("k");
        m.c.ciclos(1);
        m.k.ajustar(|e| e.envios_ate_desconectar = None);
        m.c.plugar("k", &m.k);
        m.c.ciclos(2);
        assert_eq!(m.gravacoes(), antes, "não reenvia");
        let mut p = 0;
        m.k.ajustar(|e| p = e.perfil);
        assert_eq!(m.numero(), p + 1);
    }
}

#[test]
fn cabo_retirado_antes_da_troca() {
    for envios in 0..NA_TROCA {
        let mut m = mesa();
        m.k.ajustar(|e| e.envios_ate_desconectar = Some(envios));
        assert!(matches!(m.fazer(Perfil, ir(2)), Err(ErroGravacao::SemResposta { .. })));
        assert_eq!(m.gravacoes(), 0);
    }
}

#[test]
fn outro_teclado_no_lugar_nao_troca_de_perfil() {
    let mut m = mesa();
    m.k.ajustar(|e| e.id = 3265);
    let r = m.fazer(Perfil, ir(2));
    assert_eq!(r, Err(ErroGravacao::Bloqueada { motivo: MotivoBloqueio::SemTeclado }));
    assert_eq!(m.k.enviados(), [0x8F]);
}

#[test]
fn app_fechando_durante_a_troca() {
    let mut m = mesa();
    let p = m.c.parar.clone();
    m.no_envio(NA_TROCA, move || p.store(true, Ordering::Relaxed));
    let r = m.fazer(Perfil, ir(2));
    assert!(matches!(r, Err(ErroGravacao::Incerto { cabo_saiu: false, .. })), "{r:?}");
    assert_eq!(m.gravacoes(), 1);
}

#[test]
fn item_do_painel_que_falha_nao_desmente_a_troca() {
    let mut m = mesa();
    m.k.ajustar(|e| e.sempre_errado = vec![0x91]);
    assert_eq!(m.fazer(Perfil, ir(2)), GRAVOU);
    let cfg = m.c.atual().configuracao.unwrap();
    assert_eq!((cfg.falhas.len(), cfg.falhas[0].item), (1, "sono"));
}

#[test]
fn troca_por_fn_atualiza_o_painel_e_descarta_o_desfazer() {
    let mut m = mesa();
    m.fazer(Principal, brilho(3)).unwrap();
    m.k.limpar();
    m.trocar_por_fn(1);
    m.k.ajustar(|e| e.luzes[1] = [1, 0, 2, 7, 0, 0, 0]);
    m.c.ciclos(1);
    assert_eq!(m.numero(), 2);
    let e = m.c.atual();
    assert_eq!(e.configuracao.unwrap().luz_lateral.unwrap().modo, 1);
    assert!(e.gravacao.pode_desfazer.is_empty() && !e.lendo);
    assert_eq!(m.k.enviados()[..8], PAINEL);
    m.k.limpar();
    m.c.ciclos(2);
    assert!(!m.k.enviados().contains(&0x84), "um aviso, uma releitura");
}

#[test]
fn fn_logo_antes_do_desfazer_impede_que_ele_va_para_o_perfil_errado() {
    let mut m = mesa();
    m.fazer(Principal, brilho(3)).unwrap();
    // Os dois perfis têm a mesma luz: só o aviso mostra a diferença.
    m.trocar_por_fn(1);
    assert_eq!(m.fazer(Principal, Operacao::Desfazer), Err(ErroGravacao::SemVolta));
    assert_eq!(m.gravacoes(), 1);
}

#[test]
fn aviso_de_perfil_no_meio_de_uma_gravacao_de_luz_nao_se_perde() {
    for envio in 0..4 {
        let mut m = mesa();
        let k = m.k.clone();
        m.no_envio(envio, move || {
            k.ajustar(|e| {
                e.perfil = 3;
                e.avisos_soltos.push([1, 3]);
            })
        });
        m.fazer(Principal, brilho(3)).unwrap();
        m.c.ciclos(1);
        assert_eq!(m.numero(), 4, "envio {envio}");
        assert!(m.c.atual().gravacao.pode_desfazer.is_empty());
    }
}

#[test]
fn outros_avisos_nao_provocam_leitura() {
    let mut m = mesa();
    m.k.ajustar(|e| e.avisos_soltos = vec![[6, 3], [3, 1], [0x0F, 0]]);
    m.c.ciclos(1);
    assert!(!m.k.enviados().contains(&0x84));
}

#[test]
fn pelo_receptor_nao_troca() {
    let mut c = super::testes::cena();
    c.monitor.gravacoes.liberadas = Alvo::TODOS.to_vec();
    c.monitor.gravacoes.pelo_receptor.clear();
    let r = Simulado::receptor();
    c.plugar("r", &r);
    c.ciclos(1);
    let (tx, rx) = channel();
    c.monitor.pedir(Perfil, ir(2), Box::new(move |r| tx.send(r).unwrap()));
    assert_eq!(rx.recv().unwrap(), Err(ErroGravacao::Bloqueada { motivo: MotivoBloqueio::SoPeloCabo }));
}

#[test]
fn formato_do_perfil_que_a_tela_recebe() {
    let lido = Lido::Perfil(leitura::Perfil { numero: 3 });
    assert_eq!(
        serde_json::to_value(ErroGravacao::NaoConferiu { lido }).unwrap(),
        serde_json::json!({"tipo": "naoConferiu", "lido": {"numero": 3}})
    );
    assert_eq!(serde_json::to_value(Alvo::TODOS).unwrap(), serde_json::json!(["principal", "lateral", "perfil", "tecla", "sono", "debounce", "cores", "macro"]));
}

#[test]
fn troca_incerta_tambem_descarta_o_desfazer() {
    let mut m = mesa();
    m.fazer(Principal, brilho(3)).unwrap();
    let k = m.k.clone();
    m.no_envio(NA_TROCA + 1, move || k.ajustar(|e| e.ecos_errados = 3));
    let r = m.fazer(Perfil, ir(2));
    assert!(matches!(r, Err(ErroGravacao::Incerto { cabo_saiu: false, .. })), "{r:?}");
    assert!(m.c.atual().gravacao.pode_desfazer.is_empty(), "antes mesmo da próxima leitura");
    m.c.ciclos(1);
    assert_eq!((m.numero(), m.gravacoes()), (2, 2));
}
