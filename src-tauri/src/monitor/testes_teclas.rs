//! F12 com canal simulado. Regras em docs/contratos/F12.md.
use super::gravacao::*;
use super::teclas::*;
use super::testes_gravacao::{GRAVOU, JA_ESTAVA, Mesa, brilho, mesa};
use super::*;
use crate::protocolo::tecla::{self, FN, INDICE_DA_FN, Valor};
use AcaoDeTecla::{Desfazer, Restaurar, VoltarAoOriginal};
use std::sync::Mutex;

const SCRLK: u8 = 90;
const CAPS: u8 = 3;
const CAPS_DE_FABRICA: Valor = [0, 0, 0x39, 0];
const ESC: Valor = [0, 0, 0x29, 0];
/// `Ctrl+C` posta pelo site: o app mostra, mas não grava.
const COPIAR: Valor = [0, 0xE0, 6, 0];
const MACRO: Valor = [9, 0, 0, 0];

pub(super) fn para(v: Valor) -> AcaoDeTecla {
    AcaoDeTecla::Mudar(tecla::escrever(&v))
}

impl Mesa {
    /// Com as teclas já na tela.
    pub(super) fn tecla(&mut self, perfil: u8, indice: u8, acao: AcaoDeTecla) -> Resultado {
        let _ = self.ler(perfil);
        self.k.limpar();
        self.sem_ler(perfil, indice, acao)
    }
    pub(super) fn sem_ler(&mut self, perfil: u8, indice: u8, acao: AcaoDeTecla) -> Resultado {
        self.fazer(Alvo::Tecla, Operacao::Tecla(PedidoDeTecla { perfil, indice, acao }))
    }
    pub(super) fn ler(&mut self, perfil: u8) -> Result<(), ErroGravacao> {
        let r = Arc::new(Mutex::new(None));
        let guarda = r.clone();
        self.c.monitor.ler_teclas(perfil, Box::new(move |x| *guarda.lock().unwrap() = Some(x)));
        let x = r.lock().unwrap().take();
        x.expect("sem resposta")
    }
    pub(super) fn no_teclado(&self, perfil: u8) -> Matriz {
        let mut b = vec![];
        self.k.ajustar(|e| (0..8).for_each(|p| b.extend(e.pagina_de_teclas(perfil, p))));
        tecla::matriz(&b).unwrap()
    }
    fn por(&self, indice: u8, v: Valor) {
        self.k.ajustar(|e| e.por_tecla(0, indice, v));
    }
    pub(super) fn copias(&mut self, c: Vec<Matriz>) {
        self.c.monitor.gravacoes.copias = Box::new(move |_| c.iter().copied().map(Some).collect());
    }
    pub(super) fn lidas(&self) -> TeclasLidas {
        self.c.atual().teclas.expect("sem teclas no estado")
    }
}

/// Com uma cópia do perfil 1 como ele está.
fn com_copia() -> Mesa {
    let mut m = mesa();
    let atual = m.no_teclado(0);
    m.copias(vec![atual]);
    m
}

#[test]
fn fora_da_lista_nao_grava_mas_le() {
    let mut m = com_copia();
    m.c.monitor.gravacoes.liberadas = vec![Alvo::Principal, Alvo::Lateral, Alvo::Perfil];
    let r = m.tecla(1, SCRLK, para(ESC));
    assert_eq!(r, Err(ErroGravacao::Bloqueada { motivo: MotivoBloqueio::NaoLiberada }));
    assert!(m.k.enviados().is_empty());
    assert_eq!(m.ler(1), Ok(()));
    let t = m.lidas();
    assert_eq!((t.perfil, t.valores.len(), t.valores[3].as_str()), (1, 128, "00003900"));
    assert_eq!(m.gravacoes(), 0);
}

#[test]
fn leitura_e_so_pelo_cabo_e_de_um_perfil_que_existe() {
    let mut m = mesa();
    for p in [0, 5, 255] {
        assert!(matches!(m.ler(p), Err(ErroGravacao::Recusado { .. })));
    }
    assert!(m.k.enviados().is_empty());
    m.c.barramento.desplugar("k");
    m.c.ciclos(1);
    assert_eq!(m.ler(1), Err(ErroGravacao::Bloqueada { motivo: MotivoBloqueio::SemTeclado }));
    assert_eq!(m.c.atual().teclas, None);
}

#[test]
fn le_grava_uma_tecla_e_confere_o_perfil_inteiro() {
    let mut m = com_copia();
    let antes = m.no_teclado(0);
    assert_eq!(m.tecla(1, CAPS, para(ESC)), GRAVOU);
    assert_eq!(m.gravacoes(), 1);
    m.k.ajustar(|e| assert_eq!(e.gravacoes[0][..12], [0x0A, 0, 3, 0, 0, 1, 0, 0xF1, 0, 0, 0x29, 0]));
    let mut esperado = antes;
    esperado[3] = ESC;
    assert_eq!(m.no_teclado(0), esperado);
    // Identificado logo antes; as oito páginas lidas antes e depois.
    let enviados = m.k.enviados();
    let g = enviados.iter().position(|c| *c == 0x0A).unwrap();
    assert_eq!((enviados[0], enviados[g - 1], *enviados.last().unwrap()), (0x84, 0x8F, 0x8F));
    let paginas = |l: &[u8]| l.iter().filter(|c| **c == 0x8A).count();
    assert!(paginas(&enviados[..g]) >= 16 && paginas(&enviados[g..]) >= 18);
    let t = m.lidas();
    assert_eq!((t.valores[3].as_str(), &t.pode_desfazer[..]), ("00002900", &[CAPS][..]));
    assert_eq!(t.originais, [(CAPS, "00003900".to_string())].into());
    assert_eq!(m.tecla(1, CAPS, para(ESC)), JA_ESTAVA);
    assert_eq!(m.gravacoes(), 1);
}

#[test]
fn desfazer_restaurar_e_voltar_ao_original() {
    let mut m = mesa();
    // Já não estava de fábrica quando o app chegou.
    m.por(CAPS, [0, 0, 5, 0]);
    let atual = m.no_teclado(0);
    m.copias(vec![atual]);
    for acao in [Desfazer, VoltarAoOriginal] {
        assert_eq!(m.tecla(1, CAPS, acao), Err(ErroGravacao::SemVolta));
    }
    assert_eq!(m.tecla(1, CAPS, para(ESC)), GRAVOU);
    assert_eq!(m.tecla(1, CAPS, Desfazer), GRAVOU);
    assert_eq!(m.no_teclado(0)[3], [0, 0, 5, 0]);
    assert_eq!(m.tecla(1, CAPS, Restaurar), GRAVOU);
    assert_eq!(m.no_teclado(0)[3], CAPS_DE_FABRICA);
    assert_eq!(m.tecla(1, CAPS, VoltarAoOriginal), GRAVOU);
    assert_eq!(m.no_teclado(0)[3], [0, 0, 5, 0]);
    assert_eq!(m.gravacoes(), 4);
}

#[test]
fn desfazer_nao_passa_por_cima_do_que_mudou_fora_do_app() {
    let mut m = com_copia();
    assert_eq!(m.tecla(1, CAPS, para(ESC)), GRAVOU);
    m.por(CAPS, [0, 0, 7, 0]);
    assert_eq!(m.tecla(1, CAPS, Desfazer), Err(ErroGravacao::MudouNoTeclado));
    assert!(m.lidas().pode_desfazer.is_empty());
    assert_eq!(m.gravacoes(), 1);
}

#[test]
fn sem_copia_que_sirva_nao_grava() {
    let mut m = mesa();
    let falta = |motivo| Err(ErroGravacao::SemCopia { motivo, perfil: Some(1) });
    assert_eq!(m.tecla(1, CAPS, para(ESC)), falta(FaltaDaCopia::Nenhuma));
    m.c.monitor.gravacoes.copias = Box::new(|_| vec![None]);
    assert_eq!(m.tecla(1, CAPS, para(ESC)), falta(FaltaDaCopia::Incompleta));
    let mut outra = m.no_teclado(0);
    outra[SCRLK as usize] = ESC;
    m.copias(vec![outra]);
    assert_eq!(m.tecla(1, CAPS, para(ESC)), falta(FaltaDaCopia::Antiga), "a cópia é de antes de outra mudança");
    assert_eq!(m.gravacoes(), 0);
    assert!(m.lidas().originais.is_empty());
    let atual = m.no_teclado(0);
    m.copias(vec![outra, atual]);
    assert_eq!(m.tecla(1, CAPS, para(ESC)), GRAVOU);
    // A mesma cópia continua valendo: a diferença é do próprio app.
    assert_eq!(m.tecla(1, SCRLK, para(ESC)), GRAVOU);
    m.por(12, [0, 0, 7, 0]);
    assert_eq!(m.tecla(1, SCRLK, Restaurar), falta(FaltaDaCopia::Antiga), "mudou por fora do app");
}

#[test]
fn recusa_antes_de_falar_com_o_teclado() {
    let mut m = com_copia();
    for (perfil, indice, acao) in [
        (0, CAPS, para(ESC)),
        (5, CAPS, para(ESC)),
        (1, 10, para(ESC)),
        (1, 255, Restaurar),
        (1, CAPS, AcaoDeTecla::Mudar("xyz".into())),
    ] {
        assert!(matches!(m.tecla(perfil, indice, acao), Err(ErroGravacao::Recusado { .. })), "{perfil} {indice}");
    }
    assert!(m.k.enviados().is_empty());
    for (indice, v) in [(CAPS, [0, 0, 0xE0, 6]), (CAPS, [0, 0xE0, 6, 6]), (CAPS, [9, 3, 0, 0]), (CAPS, [9, 0, 16, 0]), (CAPS, [9, 0, 0, 1]), (CAPS, [2, 0, 0x81, 0]), (INDICE_DA_FN, ESC)] {
        assert!(matches!(m.tecla(1, indice, para(v)), Err(ErroGravacao::Recusado { .. })), "{indice} {v:02X?}");
    }
    assert_eq!(m.gravacoes(), 0);
}

#[test]
fn a_ultima_fn_nao_sai() {
    let mut m = mesa();
    // O site deixou a Fn em outra tecla.
    m.por(INDICE_DA_FN, ESC);
    m.por(CAPS, FN);
    let atual = m.no_teclado(0);
    m.copias(vec![atual]);
    for acao in [para(ESC), Restaurar] {
        assert!(matches!(m.tecla(1, CAPS, acao), Err(ErroGravacao::Recusado { .. })));
    }
    assert_eq!(m.gravacoes(), 0);
    assert_eq!(m.tecla(1, INDICE_DA_FN, Restaurar), GRAVOU);
    assert_eq!(m.tecla(1, CAPS, Restaurar), GRAVOU);
}

#[test]
fn funcao_que_o_app_nao_grava_pode_sair_mas_nao_volta() {
    let mut m = mesa();
    m.por(CAPS, MACRO);
    let atual = m.no_teclado(0);
    m.copias(vec![atual]);
    assert_eq!(m.tecla(1, CAPS, para(ESC)), GRAVOU);
    let t = m.lidas();
    assert!(t.pode_desfazer.is_empty() && t.pode_voltar.is_empty());
    assert_eq!(t.originais[&CAPS], "09000000");
    for acao in [Desfazer, VoltarAoOriginal] {
        assert_eq!(m.tecla(1, CAPS, acao), Err(ErroGravacao::Bloqueada { motivo: MotivoBloqueio::NaoLiberada }));
    }
    assert_eq!(m.gravacoes(), 1);
}

#[test]
fn tecla_sozinha_na_forma_do_site_e_a_mesma_tecla() {
    let mut m = mesa();
    m.por(CAPS, [0, 0x29, 0, 0]);
    let atual = m.no_teclado(0);
    m.copias(vec![atual]);
    assert_eq!(m.tecla(1, CAPS, para(ESC)), JA_ESTAVA);
    assert_eq!(m.tecla(1, CAPS, Restaurar), GRAVOU);
    assert_eq!(m.lidas().pode_desfazer, [CAPS]);
    assert_eq!(m.tecla(1, CAPS, Desfazer), GRAVOU);
    assert_eq!(m.no_teclado(0)[3], ESC);
}

#[test]
fn so_grava_no_perfil_ativo() {
    let mut m = com_copia();
    assert_eq!(m.tecla(2, CAPS, para(ESC)), Err(ErroGravacao::PerfilInativo { ativo: 1 }));
    // Mudou por Fn e o aviso se perdeu.
    m.k.ajustar(|e| e.perfil = 1);
    for p in [1, 2] {
        assert!(matches!(m.tecla(p, CAPS, para(ESC)), Err(ErroGravacao::SemResposta { .. })));
    }
    assert_eq!(m.gravacoes(), 0);
    m.c.ciclos(1);
    assert_eq!(m.tecla(1, CAPS, para(ESC)), Err(ErroGravacao::PerfilInativo { ativo: 2 }));
    assert_eq!(m.gravacoes(), 0);
}

/// Em qualquer envio antes da gravação, com ou sem o aviso do teclado.
#[test]
fn perfil_trocado_por_fn_no_meio_nao_grava() {
    let mut medida = com_copia();
    medida.ler(1).unwrap();
    medida.k.limpar();
    assert_eq!(medida.sem_ler(1, CAPS, para(ESC)), GRAVOU);
    // Depois da última leitura do perfil só há a identificação e o envio.
    let ultima = medida.k.enviados().iter().position(|c| *c == 0x0A).unwrap() - 2;
    for envio in 1..=ultima {
        for avisa in [false, true] {
            let mut m = com_copia();
            m.ler(1).unwrap();
            m.k.limpar();
            let k = m.k.clone();
            let trocar = Box::new(move || {
                k.ajustar(|e| {
                    // Com aviso, já voltou ao perfil de antes: só o aviso conta.
                    if avisa { e.avisos_soltos = vec![[1, 2], [1, 0]] } else { e.perfil = 2 }
                })
            });
            m.k.ajustar(|e| e.no_envio = Some((envio, trocar)));
            let r = m.sem_ler(1, CAPS, para(ESC));
            assert!(matches!(r, Err(ErroGravacao::SemResposta { .. })), "envio {envio}, aviso {avisa}: {r:?}");
            assert_eq!(m.gravacoes(), 0);
        }
    }
}

/// O site pôs uma combinação em uma tecla que o app já tinha mudado antes.
#[test]
fn funcao_que_o_app_nao_grava_precisa_estar_na_copia() {
    let mut m = com_copia();
    assert_eq!(m.tecla(1, CAPS, para(ESC)), GRAVOU);
    m.por(CAPS, MACRO);
    let antiga = Err(ErroGravacao::SemCopia { motivo: FaltaDaCopia::Antiga, perfil: Some(1) });
    assert_eq!(m.tecla(1, CAPS, para(ESC)), antiga);
    assert_eq!(m.tecla(1, SCRLK, para(ESC)), GRAVOU, "outra tecla não apaga a macro");
    let atual = m.no_teclado(0);
    m.copias(vec![atual]);
    assert_eq!(m.tecla(1, CAPS, para(ESC)), GRAVOU);
}

#[test]
fn pedidos_seguintes_nao_vao_se_as_teclas_mudaram() {
    let mut m = com_copia();
    m.ler(1).unwrap();
    m.c.relogio.esperar(CICLO);
    m.por(12, [0, 0, 7, 0]);
    for indice in [CAPS, SCRLK] {
        m.pedir(Alvo::Tecla, Operacao::Tecla(PedidoDeTecla { perfil: 1, indice, acao: para(ESC) }));
    }
    let atual = m.no_teclado(0);
    m.copias(vec![atual]);
    for _ in 0..3 {
        m.c.monitor.atender_gravacoes();
        m.c.relogio.esperar(CICLO);
    }
    assert_eq!(m.gravacoes(), 0);
    assert_eq!(m.respostas.lock().unwrap().len(), 2);
}

#[test]
fn outra_tecla_que_mudou_junto_e_apontada() {
    let mut m = com_copia();
    // O teclado gravou na posição vizinha.
    m.k.ajustar(|e| e.ao_gravar_tecla = Some(|q| q[2] += 1));
    let vizinha = ErroGravacao::NaoConferiu {
        lido: Lido::Tecla(TeclaLida { valor: "00003900".into(), outras: vec![CAPS + 1], macro_mudou: false }),
    };
    assert_eq!(m.tecla(1, CAPS, para(ESC)), Err(vizinha));
    assert_eq!(m.gravacoes(), 1, "não tenta de novo");
    // A tela mostra o que ficou no teclado.
    assert_eq!(m.lidas().valores[CAPS as usize + 1], "00002900");
}

#[test]
fn valor_diferente_do_pedido_nao_confere() {
    let mut m = com_copia();
    m.k.ajustar(|e| e.ao_gravar_tecla = Some(|q| q[10] = 4));
    let lido = Lido::Tecla(TeclaLida { valor: "00000400".into(), outras: vec![], macro_mudou: false });
    assert_eq!(m.tecla(1, CAPS, para(ESC)), Err(ErroGravacao::NaoConferiu { lido }));
    assert!(m.lidas().pode_desfazer.is_empty());
}

#[test]
fn espera_o_valor_novo_sem_gravar_de_novo() {
    let mut m = com_copia();
    m.k.ajustar(|e| e.teclas_atrasadas = 5);
    assert_eq!(m.tecla(1, CAPS, para(ESC)), GRAVOU);
    assert_eq!(m.gravacoes(), 1);
}

#[test]
fn cabo_tirado_depois_da_gravacao_fica_incerto() {
    let mut m = com_copia();
    assert_eq!(m.ler(1), Ok(()));
    // Quantos envios há até a gravação, medido em outra mesa.
    let mut medida = com_copia();
    assert_eq!(medida.tecla(1, CAPS, para(ESC)), GRAVOU);
    let g = medida.k.enviados().iter().position(|c| *c == 0x0A).unwrap();
    m.k.limpar();
    m.k.ajustar(|e| e.envios_ate_desconectar = Some(g + 2));
    let r = m.sem_ler(1, CAPS, para(ESC));
    assert!(matches!(r, Err(ErroGravacao::Incerto { cabo_saiu: true, .. })), "{r:?}");
    assert_eq!(m.gravacoes(), 1);
    assert_eq!(m.c.atual().teclas, None);
}

#[test]
fn cabo_tirado_antes_da_gravacao_nao_e_incerto() {
    let mut m = com_copia();
    m.ler(1).unwrap();
    m.k.ajustar(|e| e.envios_ate_desconectar = Some(5));
    assert!(matches!(m.sem_ler(1, CAPS, para(ESC)), Err(ErroGravacao::SemResposta { .. })));
    assert_eq!(m.gravacoes(), 0);
}

#[test]
fn as_teclas_saem_do_estado_quando_o_painel_e_relido() {
    let mut m = mesa();
    assert_eq!(m.ler(3), Ok(()));
    assert_eq!(m.lidas().perfil, 3);
    m.c.monitor.reler();
    assert_eq!(m.c.atual().teclas, None);
}

#[test]
fn pedida_antes_da_troca_de_perfil_vai_antes_dela() {
    let mut m = com_copia();
    m.ler(1).unwrap();
    m.c.relogio.esperar(CICLO);
    let op = Operacao::Tecla(PedidoDeTecla { perfil: 1, indice: CAPS, acao: para(ESC) });
    m.pedir(Alvo::Tecla, op);
    m.pedir(Alvo::Perfil, Operacao::IrParaPerfil(2));
    m.pedir(Alvo::Principal, brilho(2));
    for _ in 0..4 {
        m.c.monitor.atender_gravacoes();
        m.c.relogio.esperar(CICLO);
    }
    m.k.ajustar(|e| assert_eq!(e.gravacoes.iter().map(|q| q[0]).collect::<Vec<_>>(), [0x0A, 4, 7]));
    assert!(m.respostas.lock().unwrap().iter().all(|(_, r)| *r == GRAVOU));
}

#[test]
fn nao_grava_sobre_o_que_a_pessoa_nao_viu() {
    let mut m = com_copia();
    // Ninguém leu as teclas.
    assert_eq!(m.sem_ler(1, CAPS, para(ESC)), Err(ErroGravacao::MudouNoTeclado));
    // Outra tecla mudou depois da leitura.
    m.por(SCRLK, ESC);
    assert_eq!(m.sem_ler(1, CAPS, para(ESC)), Err(ErroGravacao::MudouNoTeclado));
    assert_eq!(m.gravacoes(), 0);
    // A tela já mostra o que está no teclado: repetir vale.
    assert_eq!(m.lidas().valores[SCRLK as usize], "00002900");
    let atual = m.no_teclado(0);
    m.copias(vec![atual]);
    assert_eq!(m.sem_ler(1, CAPS, para(ESC)), GRAVOU);
    assert_eq!(m.lidas().pode_voltar, [CAPS]);
}

#[test]
fn json_combinado_com_a_tela() {
    let j = |v: &ErroGravacao| serde_json::to_string(v).unwrap();
    let sem = ErroGravacao::SemCopia { motivo: FaltaDaCopia::Antiga, perfil: Some(1) };
    assert_eq!(j(&sem), r#"{"tipo":"semCopia","motivo":"antiga","perfil":1}"#);
    assert_eq!(j(&ErroGravacao::PerfilInativo { ativo: 2 }), r#"{"tipo":"perfilInativo","ativo":2}"#);
    let lido = Lido::Tecla(TeclaLida { valor: "00002900".into(), outras: vec![4], macro_mudou: false });
    assert_eq!(
        j(&ErroGravacao::NaoConferiu { lido }),
        r#"{"tipo":"naoConferiu","lido":{"valor":"00002900","outras":[4],"macroMudou":false}}"#
    );
    let mut m = com_copia();
    m.tecla(1, CAPS, para(ESC)).unwrap();
    let t = serde_json::to_value(m.c.atual()).unwrap()["teclas"].clone();
    assert_eq!((&t["podeDesfazer"], &t["originais"]), (&serde_json::json!([3]), &serde_json::json!({"3": "00003900"})));
}

/// F14. Regras em docs/contratos/F14.md.
fn com_combinacoes() -> Mesa {
    let mut m = com_copia();
    m.c.monitor.gravacoes.combinacoes = true;
    m
}

#[test]
fn combinacao_sem_liberacao_nao_grava() {
    let bloqueada = Err(ErroGravacao::Bloqueada { motivo: MotivoBloqueio::NaoLiberada });
    let mut m = com_copia();
    m.c.monitor.gravacoes.combinacoes = false;
    m.ler(1).unwrap();
    m.k.limpar();
    assert_eq!(m.sem_ler(1, CAPS, para(COPIAR)), bloqueada);
    assert!(m.k.enviados().is_empty());

    // A que já estava na tecla pode sair, mas também não volta.
    m.por(CAPS, COPIAR);
    let atual = m.no_teclado(0);
    m.copias(vec![atual]);
    assert_eq!(m.tecla(1, CAPS, para(ESC)), GRAVOU);
    let t = m.lidas();
    assert!(t.pode_desfazer.is_empty() && t.pode_voltar.is_empty());
    for acao in [Desfazer, VoltarAoOriginal] {
        assert_eq!(m.tecla(1, CAPS, acao), bloqueada);
    }
    assert_eq!(m.gravacoes(), 1);
    // A troca simples continua como antes.
    assert_eq!(m.tecla(1, CAPS, Restaurar), GRAVOU);
}

#[test]
fn combinacao_grava_desfaz_e_volta() {
    let mut m = com_combinacoes();
    m.por(CAPS, COPIAR);
    let atual = m.no_teclado(0);
    m.copias(vec![atual]);
    assert_eq!(m.tecla(1, CAPS, para(ESC)), GRAVOU);
    assert_eq!((m.lidas().pode_desfazer, m.lidas().pode_voltar), (vec![CAPS], vec![CAPS]));
    assert_eq!(m.tecla(1, CAPS, Desfazer), GRAVOU);
    assert_eq!(m.no_teclado(0)[CAPS as usize], COPIAR);
    let trocar_abas = [0, 0xE0, 0xE1, 0x2B];
    assert_eq!(m.tecla(1, CAPS, para(trocar_abas)), GRAVOU);
    assert_eq!(m.no_teclado(0)[CAPS as usize], trocar_abas);
    assert_eq!(m.tecla(1, CAPS, para(trocar_abas)), JA_ESTAVA);
    assert_eq!(m.tecla(1, CAPS, VoltarAoOriginal), GRAVOU);
    assert_eq!(m.no_teclado(0)[CAPS as usize], COPIAR);
    assert_eq!(m.gravacoes(), 4);
}

#[test]
fn outra_ordem_e_outra_combinacao() {
    let mut m = com_combinacoes();
    m.k.ajustar(|e| e.ao_gravar_tecla = Some(|q| q.swap(9, 10)));
    let lido = Lido::Tecla(TeclaLida { valor: "0006E000".into(), outras: vec![], macro_mudou: false });
    assert_eq!(m.tecla(1, CAPS, para(COPIAR)), Err(ErroGravacao::NaoConferiu { lido }));
    m.k.ajustar(|e| e.ao_gravar_tecla = None);
    assert_eq!(m.tecla(1, CAPS, para(COPIAR)), GRAVOU);
}

#[test]
fn combinacao_tem_as_mesmas_travas() {
    let mut m = com_combinacoes();
    m.copias(vec![]);
    let sem = Err(ErroGravacao::SemCopia { motivo: FaltaDaCopia::Nenhuma, perfil: Some(1) });
    assert_eq!(m.tecla(1, CAPS, para(COPIAR)), sem);
    let mut m = com_combinacoes();
    assert_eq!(m.tecla(2, CAPS, para(COPIAR)), Err(ErroGravacao::PerfilInativo { ativo: 1 }));
    assert!(matches!(m.tecla(1, INDICE_DA_FN, para(COPIAR)), Err(ErroGravacao::Recusado { .. })));
    assert_eq!(m.gravacoes(), 0);
}

#[test]
fn com_combinacoes_liberadas_o_original_basta_como_volta() {
    let mut m = com_combinacoes();
    assert_eq!(m.tecla(1, CAPS, para(ESC)), GRAVOU);
    m.por(CAPS, COPIAR);
    // A cópia tem o valor de fábrica, e a combinação pode ser gravada de novo.
    assert_eq!(m.tecla(1, CAPS, para(ESC)), GRAVOU);
}
