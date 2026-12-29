//! Versões novas, publicadas no GitHub e assinadas. Com o app instalado em pasta, só os
//! arquivos que mudaram são baixados, e o ajudante os troca com a permissão da pessoa.
//! Sem isso, vale o instalador inteiro, que o plugin confere com a mesma chave.

use crate::instalado;
use crate::monitor::Controle;
use crate::monitor::historico::falha;
use akko_ajudante::arquivos::{ASSINATURA, Arquivo, CHAVE, LISTA, Lista};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_updater::{Update, UpdaterExt};

const PRAZO_PARA_PROCURAR: Duration = Duration::from_secs(20);
const PUBLICADOS: &str = "https://github.com/luismarcondesmed-art/akko-native/releases/download";
/// Bem acima da lista real, de poucos kB.
const LISTA_MAX: usize = 1_000_000;

#[derive(Default)]
pub struct Atualizacao(Mutex<Guardada>);

#[derive(Default)]
struct Guardada {
    nova: Option<Update>,
    partes: Option<Partes>,
    baixada: Option<Baixada>,
}

/// O que muda, arquivo por arquivo.
#[derive(Clone)]
struct Partes {
    lista: Vec<u8>,
    assinatura: String,
    versao: String,
    mudaram: Vec<Arquivo>,
}

#[derive(Clone)]
enum Baixada {
    Partes(PathBuf),
    Instalador(Vec<u8>),
}

impl Atualizacao {
    fn guardada(&self) -> std::sync::MutexGuard<'_, Guardada> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn cliente() -> Result<reqwest::Client, String> {
    reqwest::Client::builder().connect_timeout(PRAZO_PARA_PROCURAR).read_timeout(PRAZO_PARA_PROCURAR).build().map_err(|e| e.to_string())
}

/// `avisar` recebe o tamanho de cada pedaço.
async fn baixar(c: &reqwest::Client, versao: &str, nome: &str, max: usize, mut avisar: impl FnMut(usize)) -> Result<Vec<u8>, String> {
    let pedido = c.get(format!("{PUBLICADOS}/v{versao}/{nome}")).send().await;
    let mut r = pedido.and_then(reqwest::Response::error_for_status).map_err(|e| e.to_string())?;
    let mut bytes = vec![];
    while let Some(pedaco) = r.chunk().await.map_err(|e| e.to_string())? {
        if bytes.len() + pedaco.len() > max {
            return Err(format!("{nome} é maior do que o publicado"));
        }
        bytes.extend_from_slice(&pedaco);
        avisar(pedaco.len());
    }
    Ok(bytes)
}

/// Erro se a versão não foi publicada em partes ou se este app não está instalado em pasta.
async fn comparar(versao: &str) -> Result<Partes, String> {
    let app = akko_ajudante::pasta_do_programa().map_err(|e| e.to_string())?;
    Lista::da_pasta(&app)?;
    let c = cliente()?;
    let lista = baixar(&c, versao, LISTA, LISTA_MAX, |_| {}).await?;
    let assinatura = String::from_utf8(baixar(&c, versao, ASSINATURA, LISTA_MAX, |_| {}).await?).map_err(|e| e.to_string())?;
    let nova = Lista::conferida(&lista, &assinatura, CHAVE)?;
    if nova.versao.to_string() != versao || nova.versao <= *instalado::versao() {
        return Err("a lista de arquivos é de outra versão".into());
    }
    Ok(Partes { lista, assinatura, versao: versao.into(), mudaram: nova.a_trocar(&app) })
}

/// A versão nova, se houver.
#[tauri::command]
pub async fn procurar_atualizacao(app: AppHandle, atual: State<'_, Atualizacao>) -> Result<Option<String>, String> {
    let dono = app.clone();
    let mut nova = app
        .updater_builder()
        .timeout(PRAZO_PARA_PROCURAR)
        .version_comparator(|_, publicada| publicada.version > *instalado::versao())
        // O instalador fecha o processo sem passar por `RunEvent::Exit`.
        .on_before_exit(move || {
            dono.state::<Controle>().encerrar();
        })
        .build()
        .map_err(|e| e.to_string())?
        .check()
        .await
        .map_err(|e| e.to_string())?;
    // O prazo é só da consulta: baixar pode demorar mais.
    if let Some(n) = &mut nova {
        n.timeout = None;
    }
    let versao = nova.as_ref().map(|n| n.version.clone());
    let partes = match &versao {
        Some(v) => comparar(v).await.inspect_err(|e| falha(&format!("atualização pelo instalador inteiro: {e}"))).ok(),
        None => None,
    };
    *atual.guardada() = Guardada { nova, partes, baixada: None };
    Ok(versao)
}

async fn baixar_partes(p: &Partes, pasta: &Path, progresso: &Channel<f64>) -> Result<(), String> {
    let erro = |e: std::io::Error| e.to_string();
    if pasta.exists() {
        std::fs::remove_dir_all(pasta).map_err(erro)?;
    }
    std::fs::create_dir_all(pasta).map_err(erro)?;
    let c = cliente()?;
    let total: u64 = p.mudaram.iter().map(|a| a.baixar).sum();
    let mut recebidos = 0;
    for a in &p.mudaram {
        let comprimido = baixar(&c, &p.versao, &a.nome_publicado(), a.baixar as usize, |n| {
            recebidos += n as u64;
            // Só falha se a janela já não existe.
            let _ = progresso.send(recebidos as f64 / total.max(1) as f64);
        })
        .await?;
        let mut conteudo = vec![];
        flate2::read::GzDecoder::new(&comprimido[..]).take(a.tamanho + 1).read_to_end(&mut conteudo).map_err(erro)?;
        if !a.confere(&conteudo) {
            return Err(format!("{} não chegou inteiro", a.caminho));
        }
        let destino = pasta.join(&a.caminho);
        std::fs::create_dir_all(destino.parent().expect("dentro da pasta")).map_err(erro)?;
        std::fs::write(destino, conteudo).map_err(erro)?;
    }
    std::fs::write(pasta.join(ASSINATURA), &p.assinatura).map_err(erro)?;
    std::fs::write(pasta.join(LISTA), &p.lista).map_err(erro)
}

/// Baixa e confere. `progresso` recebe de 0 a 1.
#[tauri::command]
pub async fn baixar_atualizacao(app: AppHandle, atual: State<'_, Atualizacao>, progresso: Channel<f64>) -> Result<(), String> {
    let partes = atual.guardada().partes.clone();
    if let Some(p) = partes {
        let pasta = app.path().app_cache_dir().map_err(|e| e.to_string())?.join("atualizacao");
        baixar_partes(&p, &pasta, &progresso).await.inspect_err(|e| falha(&format!("a atualização não foi baixada: {e}")))?;
        atual.guardada().baixada = Some(Baixada::Partes(pasta));
        return Ok(());
    }
    let nova = atual.guardada().nova.clone().ok_or("não há versão nova")?;
    let mut recebidos = 0;
    let bytes = nova
        .download(
            |pedaco, total| {
                recebidos += pedaco;
                if let Some(total) = total.filter(|t| *t > 0) {
                    let _ = progresso.send(recebidos as f64 / total as f64);
                }
            },
            || {},
        )
        .await
        .map_err(|e| e.to_string())?;
    atual.guardada().baixada = Some(Baixada::Instalador(bytes));
    Ok(())
}

/// Fecha o app; quem instala o abre de novo. Só volta se não deu certo.
#[tauri::command]
pub async fn instalar_atualizacao(app: AppHandle, atual: State<'_, Atualizacao>) -> Result<(), String> {
    let (nova, baixada) = {
        let g = atual.guardada();
        (g.nova.clone(), g.baixada.clone().ok_or("a versão nova não foi baixada")?)
    };
    match baixada {
        Baixada::Instalador(bytes) => nova.ok_or("não há versão nova")?.install(bytes).map_err(|e| e.to_string()),
        Baixada::Partes(pasta) => {
            tauri::async_runtime::spawn_blocking(move || abrir_ajudante(&pasta)).await.map_err(|e| e.to_string())??;
            app.exit(0);
            Ok(())
        }
    }
}

/// O Windows pede a permissão aqui. O ajudante espera este processo fechar.
fn abrir_ajudante(pasta: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let utf16 = |t: &std::ffi::OsStr| t.encode_wide().chain([0]).collect::<Vec<u16>>();
    let exe = akko_ajudante::pasta_do_programa().map_err(|e| e.to_string())?.join("akko-ajudante.exe");
    let args = format!("atualizar \"{}\" {}", pasta.display(), std::process::id());
    let (verbo, exe, args) = (utf16("runas".as_ref()), utf16(exe.as_os_str()), utf16(args.as_ref()));
    // SAFETY: textos terminados em zero, vivos durante a chamada.
    let r = unsafe { ShellExecuteW(std::ptr::null_mut(), verbo.as_ptr(), exe.as_ptr(), args.as_ptr(), std::ptr::null(), SW_SHOWNORMAL) };
    // Até 32 é erro, inclusive a pessoa dizer não.
    if r as usize > 32 { Ok(()) } else { Err("a atualização não teve permissão".into()) }
}
