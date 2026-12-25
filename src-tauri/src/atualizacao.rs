//! Versões novas, publicadas no GitHub e assinadas. O plugin recusa um arquivo
//! que não confere com a chave pública de `tauri.conf.json`.

use crate::monitor::Controle;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_updater::{Update, UpdaterExt};

const PRAZO_PARA_PROCURAR: Duration = Duration::from_secs(20);

#[derive(Default)]
pub struct Atualizacao(Mutex<Guardada>);

#[derive(Default)]
struct Guardada {
    nova: Option<Update>,
    baixada: Option<Vec<u8>>,
}

impl Atualizacao {
    fn guardada(&self) -> std::sync::MutexGuard<'_, Guardada> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A versão nova, se houver.
#[tauri::command]
pub async fn procurar_atualizacao(app: AppHandle, atual: State<'_, Atualizacao>) -> Result<Option<String>, String> {
    let dono = app.clone();
    let mut nova = app
        .updater_builder()
        .timeout(PRAZO_PARA_PROCURAR)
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
    *atual.guardada() = Guardada { nova, baixada: None };
    Ok(versao)
}

/// Baixa e confere a assinatura. `progresso` recebe de 0 a 1.
#[tauri::command]
pub async fn baixar_atualizacao(atual: State<'_, Atualizacao>, progresso: Channel<f64>) -> Result<(), String> {
    let nova = atual.guardada().nova.clone().ok_or("não há versão nova")?;
    let mut recebidos = 0;
    let bytes = nova
        .download(
            |pedaco, total| {
                recebidos += pedaco;
                if let Some(total) = total.filter(|t| *t > 0) {
                    // Só falha se a janela já não existe.
                    let _ = progresso.send(recebidos as f64 / total as f64);
                }
            },
            || {},
        )
        .await
        .map_err(|e| e.to_string())?;
    atual.guardada().baixada = Some(bytes);
    Ok(())
}

/// Fecha o app; o instalador o abre de novo. Só volta se não deu certo.
#[tauri::command]
pub async fn instalar_atualizacao(atual: State<'_, Atualizacao>) -> Result<(), String> {
    let (nova, bytes) = {
        let g = atual.guardada();
        (g.nova.clone().ok_or("não há versão nova")?, g.baixada.clone().ok_or("a versão nova não foi baixada")?)
    };
    nova.install(bytes).map_err(|e| e.to_string())
}
