//! F40 com canal simulado. Regras em docs/contratos/F40.md.
use super::gravacao::*;
use super::teclas::*;
use super::testes_gravacao::{GRAVOU, JA_ESTAVA, LIBERADAS_NOS_TESTES, Mesa, Respostas, brilho, mesa};
use super::testes_teclas::para;
use super::*;
use crate::protocolo::quadro::{Checksum, montar};
use crate::protocolo::sono::MudancaSono;
use crate::simulado::Simulado;
use AlvoLuz::{Lateral, Principal};
use Operacao::{Desfazer, IrParaPerfil};

const SCRLK: u8 = 90;
const PAUSE: [u8; 4] = [0, 0, 0x48, 0];

/// O debounce ainda espera o teste no aparelho; aqui ele já está na lista.
fn liberadas() -> Vec<Alvo> {
    LIBERADAS_NOS_TESTES.to_vec()
}

/// App com tudo liberado e o teclado lido pelo receptor, com uma cópia das teclas.
pub(super) fn radio() -> Mesa {
    let mut c = super::testes::cena();
    c.monitor.gravacoes.liberadas = liberadas();
    c.monitor.gravacoes.pelo_receptor = liberadas();
    let k = Simulado::receptor();
    c.plugar("r", &k);
    c.ciclos(1);
    let mut m = Mesa { c, k, respostas: Respostas::default(), pedidos: 0 };
    let atual = m.no_teclado(0);
    m.copias(vec![atual]);
    assert_eq!(m.ler(1), Ok(()));
    m.k.limpar();
    m
}

fn tecla(v: [u8; 4]) -> Operacao {
    Operacao::Tecla(PedidoDeTecla { perfil: 1, indice: SCRLK, acao: para(v) })
}

fn mudancas() -> [(Alvo, Operacao, u8); 7] {
    [
        (Alvo::Principal, brilho(3), 0x07),
        (Alvo::Lateral, brilho(3), 0x08),
        (Alvo::Perfil, IrParaPerfil(2), 0x04),
        (Alvo::Sono, Operacao::MudarSono(MudancaSono { radio_leve: Some(300), ..Default::default() }), 0x11),
        (Alvo::Debounce, Operacao::MudarDebounce(1), 0x06),
        (Alvo::Tecla, tecla(PAUSE), 0x0A),
        (Alvo::Tecla, tecla([0, 0xE0, 6, 0]), 0x0A),
    ]
}

#[test]
fn so_o_que_esta_na_lista_do_receptor() {
    let testadas = [Alvo::Principal, Alvo::Lateral, Alvo::Perfil, Alvo::Tecla, Alvo::Sono, Alvo::Debounce, Alvo::Cores];
    assert_eq!(LIBERADAS_PELO_RECEPTOR, testadas, "só depois do teste no aparelho; macros, nunca");
    let mut m = radio();
    m.c.monitor.gravacoes.pelo_receptor.clear();
    m.c.ciclos(1);
    let g = m.c.atual().gravacao;
    assert_eq!(g.bloqueio, Some(MotivoBloqueio::SoPeloCabo));
    assert_eq!(g.liberadas, liberadas());
    let so_pelo_cabo = ErroGravacao::Bloqueada { motivo: MotivoBloqueio::SoPeloCabo };
    for (alvo, op, _) in mudancas() {
        assert_eq!(m.fazer(alvo, op), Err(so_pelo_cabo.clone()));
    }
    assert_eq!(m.ler(1), Err(so_pelo_cabo));
    assert_eq!(m.gravacoes(), 0);
}

#[test]
fn cada_alvo_e_gravado_uma_vez_e_conferido() {
    // Com e sem uma resposta à própria gravação.
    for responde in [false, true] {
        for (alvo, op, comando) in mudancas() {
            let mut m = radio();
            m.k.ajustar(|e| e.gravacao_responde = responde);
            let g = m.c.atual().gravacao;
            assert_eq!((g.bloqueio, g.bloqueio_por_alvo[&alvo]), (None, None));
            let antes = m.c.relogio.agora();
            assert_eq!(m.fazer(alvo, op.clone()), GRAVOU, "{alvo:?}");
            println!("{alvo:?}: {:?}", m.c.relogio.agora() - antes);
            assert_eq!(m.k.enviados().iter().filter(|c| **c == comando).count(), 1);
            assert_eq!(m.fazer(alvo, op), JA_ESTAVA, "{alvo:?}");
            assert_eq!(m.gravacoes(), 1);
        }
    }
}

#[test]
fn sequencia_da_luz() {
    let mut m = radio();
    assert_eq!(m.fazer(Principal, brilho(3)), GRAVOU);
    let esperada = [0xF7, 0x84, 0xF7, 0xFC, 0xF7, 0x87, 0xF7, 0xFC, 0xF7, 0x07, 0xF7, 0x80, 0xF7, 0xFC, 0xF7, 0x87, 0xF7, 0xFC];
    assert_eq!(m.k.enviados(), esperada);
    assert_eq!(m.fazer(Principal, Desfazer), GRAVOU);
    assert_eq!(m.luz(Principal)[2], 4);
}

#[test]
fn o_aviso_de_fim_encurta_a_espera() {
    let tempo = |avisos: Vec<[u8; 2]>| {
        let mut m = radio();
        m.k.ajustar(|e| e.avisos = avisos);
        let antes = m.c.relogio.agora();
        assert_eq!(m.fazer(Principal, brilho(3)), GRAVOU);
        m.c.relogio.agora() - antes
    };
    assert!(tempo(vec![[0x0F, 1], [0x0F, 0]]) < tempo(vec![]));
    assert_eq!(tempo(vec![[0x0F, 1]]), tempo(vec![]), "sem o fim, espera tudo");
}

#[test]
fn valor_errado_nao_passa_por_gravado_nem_e_repetido() {
    for (alvo, op, _) in mudancas() {
        let mut m = radio();
        m.k.ajustar(|e| {
            e.ao_gravar = Some(|b| b[2] = 1);
            e.ao_trocar = Some(|_| 2);
            e.ao_gravar_sono = Some(|q| q[10] ^= 1);
            e.ao_gravar_debounce = Some(|q| q[1] = 2);
            e.ao_gravar_tecla = Some(|q| q[10] ^= 1);
        });
        let r = m.fazer(alvo, op);
        assert!(matches!(r, Err(ErroGravacao::NaoConferiu { .. })), "{alvo:?}: {r:?}");
        m.c.ciclos(5);
        assert_eq!(m.gravacoes(), 1);
    }
}

#[test]
fn resposta_atrasada_nao_confirma_a_gravacao() {
    // A gravação se perde, e aparece uma leitura antiga igual ao valor pedido.
    let mut antiga = montar(0x87, &[], Checksum::Bit7);
    antiga[1..8].copy_from_slice(&[1, 2, 3, 7, 0xFA, 0xFA, 0xFA]);
    // Do quinto F7 (preparo do envio) ao sétimo (a pergunta que tira a dúvida).
    for atraso in 5..=7 {
        let mut m = radio();
        m.k.ajustar(|e| {
            e.ao_gravar = Some(|b| b[2] = 4);
            (e.atrasadas, e.atraso) = (vec![antiga], atraso);
        });
        let r = m.fazer(Principal, brilho(3));
        assert!(matches!(r, Err(ErroGravacao::NaoConferiu { .. })), "{atraso}: {r:?}");
        assert_eq!(m.gravacoes(), 1);
    }
}

#[test]
fn dormindo_antes_do_envio_nada_sai() {
    for (alvo, op, _) in mudancas() {
        for caso in 0..3 {
            let mut m = radio();
            m.k.ajustar(|e| match caso {
                0 => e.dormindo = true,
                1 => e.byte3 = 1,
                _ => e.byte6 = 0,
            });
            assert_eq!(m.fazer(alvo, op.clone()), Err(ErroGravacao::TecladoDormiu { enviado: false }), "{alvo:?} {caso}");
            assert_eq!(m.gravacoes(), 0);
            assert!(matches!(m.c.atual().conexao, Conexao::ReceptorSemTeclado { .. }));
        }
    }
}

#[test]
fn dormiu_depois_do_envio_nao_repete_e_rele_ao_acordar() {
    for (alvo, op, comando) in mudancas() {
        for chegou in [true, false] {
            let mut m = radio();
            m.k.ajustar(|e| {
                let quando = if chegou { &mut e.dorme_ao_receber } else { &mut e.dorme_antes_de };
                *quando = Some(comando);
            });
            // Pedido logo atrás, do mesmo alvo: não pode sair depois.
            m.c.relogio.esperar(CICLO);
            m.pedir(alvo, op.clone());
            if alvo == Alvo::Tecla {
                m.pedir(alvo, op.clone());
            }
            m.c.monitor.atender_gravacoes();
            let r = m.respostas.lock().unwrap().remove(0).1;
            assert_eq!(r, Err(ErroGravacao::TecladoDormiu { enviado: true }), "{alvo:?}");
            let quantas = chegou as usize;
            m.c.ciclos(12);
            assert_eq!(m.gravacoes(), quantas);
            m.k.ajustar(|e| (e.dormindo, e.dorme_ao_receber, e.dorme_antes_de) = (false, None, None));
            m.c.ciclos(12);
            m.c.monitor.atender_gravacoes();
            let e = m.c.atual();
            assert_eq!((e.conexao, m.gravacoes()), (Conexao::Receptor, quantas));
            assert!(e.gravacao.pode_desfazer.is_empty());
            if alvo == Alvo::Principal {
                let lida = e.configuracao.unwrap().luz_principal.unwrap().brilho;
                assert_eq!(lida, Some(if chegou { 3 } else { 4 }));
            }
        }
    }
}

/// Repete a gravação com `f` executado antes de cada envio. Recebe o número do envio
/// e o do SET.
fn em_cada_envio(preparar: impl Fn(&Mesa, usize), conferir: impl Fn(&mut Mesa, Resultado, usize, usize, usize)) {
    for (alvo, op, comando) in mudancas() {
        let mut m = radio();
        assert_eq!(m.fazer(alvo, op.clone()), GRAVOU);
        let envios = m.k.enviados();
        let set = envios.iter().position(|c| *c == comando).unwrap();
        for n in 0..envios.len() {
            let mut m = radio();
            preparar(&m, n);
            let r = m.fazer(alvo, op.clone());
            conferir(&mut m, r, n, set, envios.len());
        }
    }
}

#[test]
fn cabo_no_meio() {
    em_cada_envio(
        |m, n| {
            let b = m.c.barramento.clone();
            m.no_envio(n, move || b.plugar("k", &Simulado::cabo()));
        },
        |m, r, n, set, total| {
            // O envio em que o cabo entrou já estava a caminho.
            assert_eq!(m.k.enviados().len(), n + 1);
            assert_eq!(m.gravacoes(), (n >= set) as usize);
            match r {
                Err(ErroGravacao::SemResposta { .. }) => assert!(n < set),
                Err(ErroGravacao::Incerto { cabo_saiu: false, causa: Some(Causa::CaboLigado), .. }) => assert!(n >= set),
                r => assert_eq!((r, n), (GRAVOU, total - 1)),
            }
            m.c.ciclos(2);
            assert_eq!(m.c.atual().conexao, Conexao::Cabo);
            assert_eq!(m.k.enviados().len(), n + 1, "nada mais vai ao receptor");
        },
    );
}

#[test]
fn receptor_cai_no_meio() {
    em_cada_envio(
        |m, n| m.k.ajustar(|e| e.envios_ate_desconectar = Some(n)),
        |m, r, n, set, _| {
            match r {
                Err(ErroGravacao::SemResposta { .. }) => assert!(n < set),
                Err(ErroGravacao::Incerto { cabo_saiu: false, causa: Some(Causa::ReceptorCaiu), .. }) => assert!(n >= set),
                r => panic!("envio {n}: {r:?}"),
            }
            assert_eq!(m.k.enviados().len(), n, "não insiste");
        },
    );
}

/// A segunda queda pode ser a de uma gravação: ela falha uma vez, e nada mais sai.
#[test]
fn queda_na_gravacao_tambem_para_o_app() {
    let mut m = radio();
    for _ in 0..2 {
        m.c.monitor.reler();
        m.c.ciclos(4);
        assert_eq!(m.c.atual().conexao, Conexao::Receptor);
        m.k.ajustar(|e| e.envios_ate_desconectar = Some(0));
        assert!(m.fazer(Lateral, brilho(3)).is_err());
        m.k.ajustar(|e| e.envios_ate_desconectar = None);
    }
    m.k.limpar();
    assert!(m.fazer(Lateral, brilho(3)).is_err());
    m.c.ciclos(60);
    assert_eq!(m.c.atual().conexao, Conexao::PortaInstavel { em_hub: Some(false) });
    assert_eq!(m.k.enviados(), Vec::<u8>::new());
}

#[test]
fn desfazer_depois_de_trocar_o_perfil_por_fn() {
    let mut m = radio();
    assert_eq!(m.fazer(Lateral, brilho(3)), GRAVOU);
    m.k.ajustar(|e| e.perfil = 2);
    assert_eq!(m.fazer(Lateral, Desfazer), Err(ErroGravacao::MudouNoTeclado));
    assert_eq!(m.gravacoes(), 1);
    assert_eq!(m.c.atual().configuracao.unwrap().perfil.unwrap().numero, 3);
}

#[test]
fn mudar_depois_de_trocar_o_perfil_por_fn() {
    for (alvo, op, _) in mudancas().into_iter().filter(|(a, ..)| *a != Alvo::Perfil) {
        let mut m = radio();
        m.k.ajustar(|e| e.perfil = 2);
        assert!(m.fazer(alvo, op).is_err(), "{alvo:?}");
        assert_eq!(m.gravacoes(), 0);
        m.c.ciclos(1);
        assert_eq!(m.c.atual().configuracao.unwrap().perfil.unwrap().numero, 3);
    }
}

#[test]
fn tecla_de_macro_so_pelo_cabo() {
    let so_pelo_cabo = Err(ErroGravacao::Bloqueada { motivo: MotivoBloqueio::SoPeloCabo });
    let mut m = radio();
    m.c.monitor.gravacoes.macros_liberadas = vec![0];
    m.c.monitor.gravacoes.tipos_de_macro = vec![0];
    assert_eq!(m.fazer(Alvo::Tecla, tecla([9, 0, 0, 0])), so_pelo_cabo);
    // A que está lá toca uma macro: o app não teria como guardar o que há nela.
    m.k.ajustar(|e| e.por_tecla(0, SCRLK, [9, 0, 0, 0]));
    let atual = m.no_teclado(0);
    m.copias(vec![atual]);
    assert_eq!(m.ler(1), Ok(()));
    assert_eq!(m.fazer(Alvo::Tecla, tecla(PAUSE)), so_pelo_cabo);
    assert_eq!(m.gravacoes(), 0);
}

#[test]
fn com_o_cabo_ligado_grava_por_ele() {
    let mut m = mesa();
    m.c.monitor.gravacoes.pelo_receptor = LIBERADAS_NOS_TESTES.to_vec();
    let r = Simulado::receptor();
    m.c.plugar("r", &r);
    m.c.ciclos(1);
    assert_eq!(m.fazer(Principal, brilho(3)), GRAVOU);
    assert_eq!((m.gravacoes(), r.enviados().len()), (1, 0));
}

#[test]
fn valor_novo_que_demora_e_relido_sem_gravar_de_novo() {
    for (alvo, op, _) in mudancas() {
        let mut m = radio();
        m.k.ajustar(|e| {
            (e.leituras_atrasadas, e.perfis_atrasados, e.sonos_atrasados, e.teclas_atrasadas) = (3, 3, 3, 3);
        });
        assert_eq!(m.fazer(alvo, op), GRAVOU, "{alvo:?}");
        assert_eq!(m.gravacoes(), 1);
    }
}
