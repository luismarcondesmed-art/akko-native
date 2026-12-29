#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use akko_ajudante::{servico, troca};
use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let certo = match args[..] {
        ["servico"] => servico::rodar().is_ok(),
        ["instalar-servico"] => servico::instalar().is_ok(),
        ["parar-servico"] => servico::parar(),
        ["remover-servico"] => servico::remover().is_ok(),
        ["atualizar", baixada, processo] => atualizar(Path::new(baixada), processo.parse().unwrap_or(0)),
        _ => false,
    };
    if certo { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

fn atualizar(baixada: &Path, processo: u32) -> bool {
    let r = troca::atualizar(baixada, processo);
    // Pelo Explorer, o app volta sem as permissões de administrador daqui.
    if let Ok(pasta) = akko_ajudante::pasta_do_programa() {
        let _ = std::process::Command::new("explorer.exe").arg(pasta.join("akko-native.exe")).spawn();
    }
    if let Err(e) = &r {
        avisar(&format!("A atualização não foi instalada. O app continua na versão que estava.\n\n{e}"));
    }
    r.is_ok()
}

fn avisar(texto: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONWARNING, MB_OK, MessageBoxW};
    let utf16 = |t: &str| t.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (texto, titulo) = (utf16(texto), utf16("Akko Native"));
    // SAFETY: textos terminados em zero, vivos durante a chamada.
    unsafe { MessageBoxW(std::ptr::null_mut(), texto.as_ptr(), titulo.as_ptr(), MB_OK | MB_ICONWARNING) };
}
