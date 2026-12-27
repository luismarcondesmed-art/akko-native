//! F19 com canal simulado, pelo cabo e pelo receptor.
use super::cores::*;
use super::gravacao::*;
use super::testes_gravacao::{GRAVOU, JA_ESTAVA, Mesa, mesa};
use super::testes_receptor::radio;
use super::*;
use crate::protocolo::luz::MudancaLuz;
use std::collections::BTreeMap;
use std::sync::Mutex;

const ESC: u8 = 0;
const SCRLK: u8 = 90;

fn pintar(padrao: u8, cores: &[(u8, &str)]) -> Operacao {
    let cores: BTreeMap<_, _> = cores.iter().map(|(i, c)| (*i, c.to_string())).collect();
    Operacao::Cores(PedidoDeCores { padrao, acao: AcaoDeCores::Pintar(cores) })
}
fn desfazer(padrao: u8) -> Operacao {
    Operacao::Cores(PedidoDeCores { padrao, acao: AcaoDeCores::Desfazer })
}
fn voltar(padrao: u8) -> Operacao {
    Operacao::Cores(PedidoDeCores { padrao, acao: AcaoDeCores::VoltarAoOriginal })
}

impl Mesa {
    fn ler_cores(&mut self, padrao: u8) -> Result<(), ErroGravacao> {
        let r = Arc::new(Mutex::new(None));
        let destino = r.clone();
        self.c.monitor.ler_cores(padrao, Box::new(move |x| *destino.lock().unwrap() = Some(x)));
        let x = r.lock().unwrap().take();
        x.expect("sem resposta")
    }
    fn cor(&self, indice: u8) -> String {
        self.c.atual().cores.unwrap().valores[indice as usize].clone()
    }
    fn paginas_de_cores(&self) -> usize {
        let mut n = 0;
        self.k.ajustar(|e| n = e.gravacoes.iter().filter(|q| q[0] == 0x0C).count());
        n
    }
}

fn nas_duas() -> [Mesa; 2] {
    [mesa(), radio()]
}

#[test]
fn pinta_confere_desfaz_e_volta() {
    for mut m in nas_duas() {
        assert!(m.c.atual().cores.is_none());
        assert_eq!(m.ler_cores(2), Ok(()));
        let c = m.c.atual().cores.unwrap();
        assert_eq!((c.padrao, c.valores.len(), c.pode_desfazer, c.pode_voltar), (2, 128, false, false));
        let (esc, scrlk, outra) = (m.cor(ESC), m.cor(SCRLK), m.cor(3));
        for op in [desfazer(2), voltar(2)] {
            assert_eq!(m.fazer(Alvo::Cores, op), Err(ErroGravacao::SemVolta));
        }
        assert_eq!(m.fazer(Alvo::Cores, pintar(2, &[(ESC, "#010203"), (SCRLK, "#0A0B0C")])), GRAVOU);
        assert_eq!(m.paginas_de_cores(), 7);
        assert_eq!((m.cor(ESC), m.cor(SCRLK), m.cor(3)), ("#010203".into(), "#0A0B0C".into(), outra));
        assert_eq!(m.fazer(Alvo::Cores, pintar(2, &[(ESC, "#010203")])), JA_ESTAVA);
        assert_eq!(m.fazer(Alvo::Cores, pintar(2, &[(ESC, "#FFFFFF")])), GRAVOU);
        let c = m.c.atual().cores.unwrap();
        assert!(c.pode_desfazer && c.pode_voltar);
        assert_eq!(m.fazer(Alvo::Cores, desfazer(2)), GRAVOU);
        assert_eq!(m.cor(ESC), "#010203");
        assert_eq!(m.fazer(Alvo::Cores, voltar(2)), GRAVOU);
        assert_eq!((m.cor(ESC), m.cor(SCRLK)), (esc, scrlk));
        assert!(!m.c.atual().cores.unwrap().pode_voltar);
        // A luz acesa é outra: não foi mandada de novo.
        assert_eq!(m.gravacoes(), m.paginas_de_cores());
    }
}

#[test]
fn com_o_padrao_aceso_manda_a_luz_de_novo_e_so_ela() {
    for mut m in nas_duas() {
        let acender = MudancaLuz { modo: Some(13), opcao: Some(1), ..Default::default() };
        assert_eq!(m.fazer(Alvo::Principal, Operacao::Mudar(acender)), GRAVOU);
        let luz = m.luz(AlvoLuz::Principal);
        assert_eq!((luz[0], luz[3], &luz[4..]), (13, 0x10, &[0, 0xC8, 0xC8][..]));
        assert_eq!(m.ler_cores(2), Ok(()));
        assert_eq!(m.fazer(Alvo::Cores, pintar(2, &[(ESC, "#010203")])), GRAVOU);
        m.k.ajustar(|e| assert_eq!(e.gravacoes.iter().map(|q| q[0]).collect::<Vec<_>>(), [7, 12, 12, 12, 12, 12, 12, 12, 7]));
        assert_eq!(m.luz(AlvoLuz::Principal), luz);
        assert_eq!(m.ler_cores(3), Ok(()));
        assert_eq!(m.fazer(Alvo::Cores, pintar(3, &[(ESC, "#010203")])), GRAVOU);
        assert_eq!(m.gravacoes(), 9 + 7, "o padrão aceso é outro");
    }
}

#[test]
fn recusa_antes_de_enviar() {
    for mut m in nas_duas() {
        for p in [0, 6, 255] {
            assert!(matches!(m.ler_cores(p), Err(ErroGravacao::Recusado { .. })), "{p}");
            assert!(matches!(m.fazer(Alvo::Cores, pintar(p, &[(ESC, "#010203")])), Err(ErroGravacao::Recusado { .. })), "{p}");
        }
        assert_eq!(m.fazer(Alvo::Cores, pintar(1, &[(ESC, "#010203")])), Err(ErroGravacao::MudouNoTeclado), "sem ler antes");
        assert_eq!(m.ler_cores(1), Ok(()));
        assert_eq!(m.fazer(Alvo::Cores, pintar(2, &[(ESC, "#010203")])), Err(ErroGravacao::MudouNoTeclado), "a tela mostrava outro padrão");
        assert_eq!(m.ler_cores(1), Ok(()));
        for (i, c) in [(10, "#010203"), (ESC, "010203"), (ESC, "azul")] {
            assert!(matches!(m.fazer(Alvo::Cores, pintar(1, &[(i, c)])), Err(ErroGravacao::Recusado { .. })), "{i} {c}");
        }
        assert_eq!(m.gravacoes(), 0);
    }
}

#[test]
fn cor_diferente_nao_confere() {
    for mut m in nas_duas() {
        assert_eq!(m.ler_cores(1), Ok(()));
        m.k.ajustar(|e| e.ao_gravar_cores = Some(|q| if q[3] == 0 { q[8] ^= 1 }));
        let r = m.fazer(Alvo::Cores, pintar(1, &[(ESC, "#010203")]));
        assert_eq!(r, Err(ErroGravacao::NaoConferiu { lido: Lido::Cores { cores_diferentes: 1 } }));
        let c = m.c.atual().cores.unwrap();
        assert!(!c.pode_desfazer && c.pode_voltar, "ainda há volta");
        m.k.ajustar(|e| e.ao_gravar_cores = None);
        assert_eq!(m.fazer(Alvo::Cores, voltar(1)), GRAVOU);
        assert_eq!(m.paginas_de_cores(), 14);
    }
}

#[test]
fn canal_que_cai_no_meio_fica_incerto_e_nao_repete() {
    for pagina in [0, 3, 6] {
        for mut m in nas_duas() {
            assert_eq!(m.ler_cores(1), Ok(()));
            m.k.ajustar(|e| e.cores_caem_na_pagina = Some(pagina));
            let r = m.fazer(Alvo::Cores, pintar(1, &[(ESC, "#010203")]));
            assert!(matches!(r, Err(ErroGravacao::Incerto { .. })), "{pagina} {r:?}");
            assert_eq!(m.paginas_de_cores(), pagina as usize);
        }
    }
}

#[test]
fn teclado_que_dorme_no_meio_para_o_envio() {
    let mut m = radio();
    assert_eq!(m.ler_cores(1), Ok(()));
    m.k.ajustar(|e| e.dorme_antes_de = Some(0x0C));
    let r = m.fazer(Alvo::Cores, pintar(1, &[(ESC, "#010203")]));
    assert_eq!(r, Err(ErroGravacao::TecladoDormiu { enviado: true }));
    assert_eq!(m.paginas_de_cores(), 0);
}

#[test]
fn bloqueada_quando_nao_esta_na_lista() {
    let mut m = mesa();
    m.c.monitor.gravacoes.liberadas.clear();
    let bloqueada = ErroGravacao::Bloqueada { motivo: MotivoBloqueio::NaoLiberada };
    assert_eq!(m.fazer(Alvo::Cores, pintar(1, &[(ESC, "#010203")])), Err(bloqueada.clone()));
    assert_eq!(m.ler_cores(1), Err(bloqueada));
}

#[test]
fn original_sobrevive_ao_reinicio() {
    let c = crate::originais::testes::caminho_de_teste();
    let mut o = Originais::abrir(c.clone());
    o.guardar_cores(3095, 2, &[7; 384]).unwrap();
    o.guardar_cores(3095, 2, &[8; 384]).unwrap();
    let o = Originais::abrir(c.clone());
    assert_eq!((o.cores(3095, 2), o.cores(3095, 1), o.cores(1, 2)), (Some([7; 384]), None, None));
    crate::originais::testes::apagar(&c);
}

#[test]
fn formato_combinado_com_a_tela() {
    let e = ErroGravacao::NaoConferiu { lido: Lido::Cores { cores_diferentes: 2 } };
    assert_eq!(serde_json::to_value(e).unwrap(), serde_json::json!({"tipo": "naoConferiu", "lido": {"coresDiferentes": 2}}));
    let cores: BTreeMap<u8, String> = serde_json::from_value(serde_json::json!({"3": "#010203"})).unwrap();
    assert_eq!(cores[&3], "#010203");
}
