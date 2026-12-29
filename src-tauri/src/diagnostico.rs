//! O que ajuda a explicar um problema: versões, o serviço e os dois históricos. Só vai
//! para a tela, e dela para onde a pessoa colar.
use crate::monitor::historico;
use serde::Serialize;
use std::path::Path;
use tauri::{AppHandle, Manager};

const LINHAS: usize = 200;

#[derive(Serialize)]
pub struct Diagnostico {
    /// O serviço que destrava o receptor está rodando.
    servico: bool,
    texto: String,
}

fn fim_de(caminho: &Path) -> String {
    let Ok(texto) = std::fs::read_to_string(caminho) else { return "nenhum registro\n".into() };
    let linhas: Vec<_> = texto.lines().collect();
    linhas[linhas.len().saturating_sub(LINHAS)..].join("\n") + "\n"
}

/// Não acessa o teclado.
#[tauri::command]
pub async fn diagnostico(app: AppHandle) -> Result<Diagnostico, String> {
    let dados = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let programa = akko_ajudante::pasta_do_programa().map_err(|e| e.to_string())?;
    let servico = akko_ajudante::servico::rodando();
    let texto = format!(
        "Akko Native {} (motor {})\nServiço do receptor: {}\n\nApp\n{}\nServiço\n{}",
        crate::instalado::versao(),
        env!("CARGO_PKG_VERSION"),
        if servico { "rodando" } else { "parado" },
        fim_de(&dados.join(historico::ARQUIVO)),
        fim_de(&programa.join(akko_ajudante::servico::HISTORICO)),
    );
    Ok(Diagnostico { servico, texto })
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn so_as_ultimas_linhas() {
        let c = crate::originais::testes::caminho_de_teste();
        assert_eq!(fim_de(&c), "nenhum registro\n");
        std::fs::create_dir_all(c.parent().unwrap()).unwrap();
        std::fs::write(&c, "velha\n".repeat(50) + &"nova\n".repeat(LINHAS)).unwrap();
        assert_eq!(fim_de(&c), "nova\n".repeat(LINHAS));
    }
}
