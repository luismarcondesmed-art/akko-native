mod atualizacao;
mod diagnostico;
pub mod barramento;
pub mod canal;
pub mod copia;
mod instalado;
pub mod monitor;
pub mod originais;
pub mod permitidos;
pub mod protocolo;
pub mod relogio;
#[cfg(test)]
mod simulado;
pub mod transporte;

use copia::arquivo::{Lista, PastaDeCopias};
use copia::{Comparacao, Conteudo, Copia, ErroCopia, Resumo};
use monitor::copia::Finalidade;
use monitor::historico::falha;
use monitor::gravacao::{Alvo, AlvoComVolta, ErroGravacao, Operacao, Resultado};
use monitor::teclas::{AcaoDeTecla, PedidoDeTecla, RespostaDasTeclas};
use monitor::cores::{AcaoDeCores, PedidoDeCores};
use monitor::macros::{AcaoDeMacro, PedidoDeMacro};
use monitor::{Controle, Copias, Estado};
use protocolo::luz::{self, AlvoLuz, Catalogo, MudancaLuz};
use protocolo::macros::MacroCrua;
use protocolo::sono::MudancaSono;
use protocolo::tecla::{self, Matriz};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use tauri_plugin_window_state::StateFlags;
use tauri::window::{Effect, EffectsBuilder};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WebviewWindowBuilder};

const EVENTO_ESTADO: &str = "estado-teclado";
const JANELA: &str = "main";
const PRIMEIRO_WINDOWS_COM_MICA: u32 = 22000;
const TENTATIVAS_DE_JANELA: u32 = 20;
const ENTRE_TENTATIVAS_DE_JANELA: Duration = Duration::from_millis(250);

/// Cópia do último estado publicado, para a janela que acabou de abrir.
struct EstadoAtual(Arc<Mutex<Estado>>);

#[tauri::command]
fn estado_teclado(atual: State<'_, EstadoAtual>) -> Estado {
    atual.0.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

/// Só enfileira: o resultado chega pelo evento de estado.
#[tauri::command]
fn reler_teclado(controle: State<'_, Controle>) -> Result<(), String> {
    if controle.reler() { Ok(()) } else { Err("A comunicação com o teclado parou. Feche e abra o app.".into()) }
}

/// Espera a resposta da thread do HID sem ocupar a janela.
async fn pedir(controle: State<'_, Controle>, alvo: impl Into<Alvo>, operacao: Operacao) -> Resultado {
    let alvo = alvo.into();
    let (tx, mut rx) = tauri::async_runtime::channel(1);
    controle.gravar(alvo, operacao, Box::new(move |r| {
        // Só falha se a janela que pediu já não existe.
        let _ = tx.try_send(r);
    }));
    let r = rx.recv().await.unwrap_or_else(|| {
        Err(ErroGravacao::SemResposta { mensagem: "A comunicação com o teclado parou. Feche e abra o app.".into() })
    });
    r.inspect_err(|e| falha(&format!("gravação de {alvo:?} sem sucesso: {}", e.para_o_historico())))
}

#[tauri::command]
async fn gravar_luz(controle: State<'_, Controle>, alvo: AlvoLuz, mudanca: MudancaLuz) -> Resultado {
    pedir(controle, alvo, Operacao::Mudar(mudanca)).await
}

/// `numero` vai de 1 a 4.
#[tauri::command]
async fn gravar_perfil(controle: State<'_, Controle>, numero: u8) -> Resultado {
    pedir(controle, Alvo::Perfil, Operacao::IrParaPerfil(numero)).await
}

/// Tempos em segundos, em minutos inteiros. Só os campos presentes mudam.
#[tauri::command]
async fn gravar_sono(controle: State<'_, Controle>, mudanca: MudancaSono) -> Resultado {
    pedir(controle, Alvo::Sono, Operacao::MudarSono(mudanca)).await
}

/// De 1, a mais rápida, a 10.
#[tauri::command]
async fn gravar_debounce(controle: State<'_, Controle>, valor: u8) -> Resultado {
    pedir(controle, Alvo::Debounce, Operacao::MudarDebounce(valor)).await
}

#[tauri::command]
async fn desfazer(controle: State<'_, Controle>, alvo: AlvoComVolta) -> Resultado {
    pedir(controle, alvo, Operacao::Desfazer).await
}

#[tauri::command]
async fn voltar_ao_original(controle: State<'_, Controle>, alvo: AlvoComVolta) -> Resultado {
    pedir(controle, alvo, Operacao::VoltarAoOriginal).await
}

async fn pedir_tecla(controle: State<'_, Controle>, perfil: u8, indice: u8, acao: AcaoDeTecla) -> Resultado {
    pedir(controle, Alvo::Tecla, Operacao::Tecla(PedidoDeTecla { perfil, indice, acao })).await
}

/// As teclas chegam pelo evento de estado, antes da resposta. `perfil` vai de 1
/// a 4 em todos os comandos de teclas.
#[tauri::command]
async fn ler_teclas(controle: State<'_, Controle>, perfil: u8) -> Result<(), ErroGravacao> {
    esperar(|responder| controle.ler_teclas(perfil, responder)).await
}

/// Para os pedidos cuja resposta só diz se deu certo.
async fn esperar(pedir: impl FnOnce(RespostaDasTeclas)) -> Result<(), ErroGravacao> {
    let (tx, mut rx) = tauri::async_runtime::channel(1);
    pedir(Box::new(move |r| {
        let _ = tx.try_send(r);
    }));
    rx.recv().await.unwrap_or_else(|| {
        Err(ErroGravacao::SemResposta { mensagem: "A comunicação com o teclado parou. Feche e abra o app.".into() })
    })
}

/// `valor` como em `catalogo_teclas`.
#[tauri::command]
async fn gravar_tecla(controle: State<'_, Controle>, perfil: u8, indice: u8, valor: String) -> Resultado {
    pedir_tecla(controle, perfil, indice, AcaoDeTecla::Mudar(valor)).await
}

#[tauri::command]
async fn desfazer_tecla(controle: State<'_, Controle>, perfil: u8, indice: u8) -> Resultado {
    pedir_tecla(controle, perfil, indice, AcaoDeTecla::Desfazer).await
}

#[tauri::command]
async fn restaurar_tecla(controle: State<'_, Controle>, perfil: u8, indice: u8) -> Resultado {
    pedir_tecla(controle, perfil, indice, AcaoDeTecla::Restaurar).await
}

#[tauri::command]
async fn voltar_tecla_ao_original(controle: State<'_, Controle>, perfil: u8, indice: u8) -> Resultado {
    pedir_tecla(controle, perfil, indice, AcaoDeTecla::VoltarAoOriginal).await
}

/// As cores chegam pelo evento de estado, antes da resposta. `padrao` vai de 1 a 5 em
/// todos os comandos de cores.
#[tauri::command]
async fn ler_cores(controle: State<'_, Controle>, padrao: u8) -> Result<(), ErroGravacao> {
    esperar(|responder| controle.ler_cores(padrao, responder)).await
}

async fn pedir_cores(controle: State<'_, Controle>, padrao: u8, acao: AcaoDeCores) -> Resultado {
    pedir(controle, Alvo::Cores, Operacao::Cores(PedidoDeCores { padrao, acao })).await
}

/// `cores`: só as teclas que mudam, por índice, como "#0A64FF".
#[tauri::command]
async fn gravar_cores(controle: State<'_, Controle>, padrao: u8, cores: BTreeMap<u8, String>) -> Resultado {
    pedir_cores(controle, padrao, AcaoDeCores::Pintar(cores)).await
}

#[tauri::command]
async fn desfazer_cores(controle: State<'_, Controle>, padrao: u8) -> Resultado {
    pedir_cores(controle, padrao, AcaoDeCores::Desfazer).await
}

#[tauri::command]
async fn voltar_cores_ao_original(controle: State<'_, Controle>, padrao: u8) -> Resultado {
    pedir_cores(controle, padrao, AcaoDeCores::VoltarAoOriginal).await
}

/// Não acessa o teclado.
#[tauri::command]
fn catalogo_teclas() -> tecla::Catalogo {
    tecla::catalogo()
}

/// As 16 macros e quem as usa. Chegam pelo evento de estado, antes da resposta.
#[tauri::command]
async fn ler_macros(controle: State<'_, Controle>) -> Result<(), ErroGravacao> {
    esperar(|responder| controle.ler_macros(responder)).await
}

async fn pedir_macro(controle: State<'_, Controle>, indice: u8, acao: AcaoDeMacro) -> Resultado {
    pedir(controle, Alvo::Macro, Operacao::Macro(PedidoDeMacro { indice, acao })).await
}

/// `indice` vai de 0 a 15 em todos os comandos de macro. A macro é interpretada
/// aqui porque o erro do Tauri citaria o valor recebido.
#[tauri::command]
async fn gravar_macro(
    controle: State<'_, Controle>,
    indice: u8,
    r#macro: serde_json::Value,
    ciente_do_risco: bool,
) -> Resultado {
    let nova = serde_json::from_value(r#macro)
        .map_err(|_| ErroGravacao::Recusado { motivo: "A macro tem um valor fora do que o teclado aceita".into() })?;
    pedir_macro(controle, indice, AcaoDeMacro::Gravar { nova, ciente_do_risco }).await
}

/// Só quando a gravação anterior não terminou.
#[tauri::command]
async fn gravar_macro_de_novo(controle: State<'_, Controle>, indice: u8) -> Resultado {
    pedir_macro(controle, indice, AcaoDeMacro::GravarDeNovo).await
}

#[tauri::command]
async fn desfazer_macro(controle: State<'_, Controle>, indice: u8) -> Resultado {
    pedir_macro(controle, indice, AcaoDeMacro::Desfazer).await
}

#[tauri::command]
async fn voltar_macro_ao_original(controle: State<'_, Controle>, indice: u8) -> Resultado {
    pedir_macro(controle, indice, AcaoDeMacro::VoltarAoOriginal).await
}

#[tauri::command]
async fn limpar_macro(controle: State<'_, Controle>, indice: u8) -> Resultado {
    pedir_macro(controle, indice, AcaoDeMacro::Limpar).await
}

/// Não acessa o teclado. Um nome vazio apaga o que houver.
#[tauri::command]
async fn nomear_macro(controle: State<'_, Controle>, indice: u8, nome: String) -> Result<(), ErroGravacao> {
    esperar(|responder| controle.nomear_macro(indice, nome, responder)).await
}

fn pasta_de_copias(app: &AppHandle) -> Result<PastaDeCopias, ErroCopia> {
    let documentos = app.path().document_dir().map_err(|e| ErroCopia::Arquivo { mensagem: e.to_string() })?;
    Ok(PastaDeCopias::em(&documentos))
}

#[derive(Clone)]
struct CopiasDoApp(AppHandle);

impl Copias for CopiasDoApp {
    fn teclas(&self, perfil: u8) -> Vec<Option<Matriz>> {
        pasta_de_copias(&self.0).map(|p| p.teclas_do_perfil(perfil)).unwrap_or_default()
    }
    fn macros(&self, indice: u8) -> Vec<Option<MacroCrua>> {
        pasta_de_copias(&self.0).map(|p| p.macros_do_indice(indice)).unwrap_or_default()
    }
}

async fn ler_teclado_inteiro(controle: State<'_, Controle>, para: Finalidade) -> Result<Conteudo, ErroCopia> {
    let (tx, mut rx) = tauri::async_runtime::channel(1);
    controle.ler_tudo(para, Box::new(move |r| {
        let _ = tx.try_send(r);
    }));
    rx.recv().await.unwrap_or_else(|| {
        Err(ErroCopia::Interrompida {
            cabo_saiu: false,
            mensagem: "A comunicação com o teclado parou. Feche e abra o app.".into(),
        })
    })
}

#[tauri::command]
async fn criar_copia(app: AppHandle, controle: State<'_, Controle>) -> Result<Resumo, ErroCopia> {
    let pasta = pasta_de_copias(&app)?;
    let conteudo = ler_teclado_inteiro(controle, Finalidade::Criar).await?;
    pasta.criar(&conteudo, &relogio::data_e_hora_local())
}

/// Só enfileira: quem criou ou comparou recebe `cancelada`.
#[tauri::command]
fn cancelar_copia(controle: State<'_, Controle>) {
    controle.cancelar_copia();
}

/// Não acessa o teclado. Assíncrona só para não ocupar a janela.
#[tauri::command]
async fn listar_copias(app: AppHandle) -> Result<Lista, ErroCopia> {
    pasta_de_copias(&app)?.listar()
}

/// Não acessa o teclado.
#[tauri::command]
async fn abrir_copia(app: AppHandle, arquivo: String) -> Result<Copia, ErroCopia> {
    Ok(pasta_de_copias(&app)?.abrir(&arquivo)?.para_a_tela(&arquivo))
}

#[tauri::command]
async fn comparar_copia(
    app: AppHandle,
    controle: State<'_, Controle>,
    arquivo: String,
) -> Result<Comparacao, ErroCopia> {
    // Antes da leitura demorada: o arquivo pode nem servir.
    let guardada = pasta_de_copias(&app)?.abrir(&arquivo)?;
    let atual = ler_teclado_inteiro(controle, Finalidade::Comparar).await?;
    Ok(copia::comparar(&guardada, &arquivo, &atual))
}

/// Não acessa o teclado.
#[tauri::command]
fn catalogo_luz() -> Catalogo {
    luz::catalogo()
}

fn trazer_a_frente(app: &AppHandle) {
    // Pode não existir ainda, se o app acabou de ser aberto.
    let Some(janela) = app.get_webview_window(JANELA) else { return };
    for r in [janela.unminimize(), janela.show(), janela.set_focus()] {
        if let Err(e) = r {
            falha(&format!("falha ao trazer a janela à frente: {e}"));
        }
    }
}

/// O fundo que o Windows 11 tira do papel de parede. No 10, a janela segue opaca.
#[cfg(windows)]
fn tem_mica() -> bool {
    use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
    let utf16 = |t: &str| t.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (chave, nome) = (utf16(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion"), utf16("CurrentBuildNumber"));
    let mut b = [0u16; 16];
    let mut n = size_of_val(&b) as u32;
    // SAFETY: textos terminados em zero, e `b` tem os `n` bytes informados.
    let r = unsafe {
        RegGetValueW(HKEY_LOCAL_MACHINE, chave.as_ptr(), nome.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), b.as_mut_ptr().cast(), &mut n)
    };
    let texto = String::from_utf16_lossy(&b);
    r == 0 && texto.trim_end_matches('\0').parse::<u32>().is_ok_and(|v| v >= PRIMEIRO_WINDOWS_COM_MICA)
}

#[cfg(not(windows))]
fn tem_mica() -> bool {
    false
}

/// O WebView2 recusa a janela (0x8007139F) enquanto um processo dele, deixado
/// por uma execução anterior com outras opções, ainda está terminando.
fn criar_janela(app: &AppHandle) -> tauri::Result<()> {
    let config = app.config().app.windows.iter().find(|w| w.label == JANELA).expect("janela em tauri.conf.json");
    let mut tentativa = 1;
    loop {
        let mut janela = WebviewWindowBuilder::from_config(app, config)?;
        if tem_mica() {
            // A página lê isto e deixa o fundo dela transparente.
            janela = janela
                .transparent(true)
                // Sem isto o Windows pinta de branco entre a página e o Mica.
                .no_redirection_bitmap(true)
                .effects(EffectsBuilder::new().effect(Effect::Mica).build())
                .initialization_script("window.MICA = true");
        }
        match janela.build() {
            Ok(_) => return Ok(()),
            Err(e) if tentativa == TENTATIVAS_DE_JANELA => return Err(e),
            Err(e) => falha(&format!("janela, tentativa {tentativa}: {e}")),
        }
        tentativa += 1;
        std::thread::sleep(ENTRE_TENTATIVAS_DE_JANELA);
    }
}

/// Em release não há console: sem isto o app sumiria sem explicação.
fn avisar_que_nao_abriu(erro: &dyn std::fmt::Display) {
    let texto = format!("Não foi possível abrir o Akko Native.\n\n{erro}\n\nReinicie o computador e tente de novo.");
    falha(&texto.replace('\n', " "));
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
        let utf16 = |t: &str| t.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let (texto, titulo) = (utf16(&texto), utf16("Akko Native"));
        // SAFETY: textos terminados em zero, vivos durante a chamada.
        unsafe { MessageBoxW(std::ptr::null_mut(), texto.as_ptr(), titulo.as_ptr(), MB_OK | MB_ICONERROR) };
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    monitor::historico::anotar_travamentos();
    let mut contexto = tauri::generate_context!();
    instalado::usar_a_pasta(&mut contexto);
    let app = tauri::Builder::default()
        // Precisa ser o primeiro plugin. Dois processos falariam com o teclado ao
        // mesmo tempo.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| trazer_a_frente(app)))
        .plugin(tauri_plugin_updater::Builder::new().build())
        // Abre onde e do tamanho que estava. Fora dos monitores de agora, abre no centro.
        .plugin(
            tauri_plugin_window_state::Builder::new()
                .with_state_flags(StateFlags::SIZE | StateFlags::POSITION | StateFlags::MAXIMIZED)
                .build(),
        )
        .manage(atualizacao::Atualizacao::default())
        .setup(|app| {
            let atual = Arc::new(Mutex::new(Estado::default()));
            app.manage(EstadoAtual(atual.clone()));
            let janela = app.handle().clone();
            let pasta = app.path().app_data_dir()?;
            let dono = app.handle().clone();
            let controle = monitor::iniciar(pasta, CopiasDoApp(dono), move |estado| {
                *atual.lock().unwrap_or_else(PoisonError::into_inner) = estado.clone();
                #[cfg(debug_assertions)]
                eprintln!("estado: {}", estado.para_o_log());
                if let Err(e) = janela.emit(EVENTO_ESTADO, estado) {
                    falha(&format!("falha ao avisar a janela: {e}"));
                }
            })?;
            app.manage(controle);
            // Por último: a página usa os estados registrados acima.
            if let Err(e) = criar_janela(app.handle()) {
                app.state::<Controle>().encerrar();
                avisar_que_nao_abriu(&e);
                std::process::exit(1);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            estado_teclado,
            reler_teclado,
            catalogo_luz,
            gravar_luz,
            gravar_perfil,
            gravar_sono,
            gravar_debounce,
            desfazer,
            voltar_ao_original,
            catalogo_teclas,
            ler_teclas,
            gravar_tecla,
            desfazer_tecla,
            restaurar_tecla,
            voltar_tecla_ao_original,
            ler_cores,
            gravar_cores,
            desfazer_cores,
            voltar_cores_ao_original,
            ler_macros,
            gravar_macro,
            gravar_macro_de_novo,
            desfazer_macro,
            voltar_macro_ao_original,
            limpar_macro,
            nomear_macro,
            criar_copia,
            cancelar_copia,
            listar_copias,
            abrir_copia,
            comparar_copia,
            diagnostico::diagnostico,
            atualizacao::procurar_atualizacao,
            atualizacao::baixar_atualizacao,
            atualizacao::instalar_atualizacao
        ])
        .build(contexto);
    match app {
        Ok(app) => app.run(|app, evento| {
            if let RunEvent::Exit = evento
                && !app.state::<Controle>().encerrar()
            {
                falha("a leitura do teclado não terminou a tempo");
            }
        }),
        Err(e) => avisar_que_nao_abriu(&e),
    }
}
