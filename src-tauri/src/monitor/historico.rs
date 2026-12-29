//! O que aconteceu com a conexão, com data e hora, para explicar uma queda depois.
//! Só neste computador. Nada do que foi digitado ou configurado entra aqui.
use super::Conexao;
use crate::relogio::data_e_hora_local;
use std::io::Write;
use std::path::PathBuf;
use std::sync::OnceLock;

pub const ARQUIVO: &str = "historico-conexao.txt";
const TAMANHO_MAX: usize = 200_000;

/// Para o que acontece fora do monitor. Nos testes, nenhum.
static GERAL: OnceLock<Historico> = OnceLock::new();

pub fn usar(h: &Historico) {
    let _ = GERAL.set(h.clone());
}

/// O app instalado não tem console: sem isto, uma falha some.
pub fn falha(texto: &str) {
    eprintln!("{texto}");
    if let Some(h) = GERAL.get() {
        h.anotar(texto);
    }
}

/// Só o lugar do código: a mensagem poderia citar um valor da pessoa.
pub fn anotar_travamentos() {
    let antes = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        if let (Some(h), Some(l)) = (GERAL.get(), p.location()) {
            h.anotar(&format!("o app travou em {}:{}", l.file(), l.line()));
        }
        antes(p);
    }));
}

#[derive(Clone)]
pub struct Historico(PathBuf);

impl Historico {
    /// Ao abrir, um arquivo grande perde a metade mais antiga.
    pub fn abrir(caminho: PathBuf) -> Self {
        if let Ok(texto) = std::fs::read_to_string(&caminho)
            && texto.len() > TAMANHO_MAX
        {
            let linhas: Vec<_> = texto.lines().collect();
            let _ = std::fs::write(&caminho, linhas[linhas.len() / 2..].join("\n") + "\n");
        }
        Self(caminho)
    }

    /// Sem conseguir guardar, o app segue normalmente.
    pub fn anotar(&self, texto: &str) {
        if let Some(pasta) = self.0.parent() {
            let _ = std::fs::create_dir_all(pasta);
        }
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&self.0) {
            // De uma vez só: mais de uma thread anota.
            let _ = f.write_all(format!("{}  {texto}\n", data_e_hora_local()).as_bytes());
        }
    }
}

pub fn descrever(c: &Conexao) -> String {
    match c {
        Conexao::Procurando => "procurando".into(),
        Conexao::SemDispositivo => "nem o teclado nem o receptor estão no USB".into(),
        Conexao::Identificando => "identificando".into(),
        Conexao::Cabo => "conectado pelo cabo".into(),
        Conexao::Receptor => "conectado pelo receptor".into(),
        Conexao::ReceptorSemTeclado { detalhe: None } => "receptor no USB, teclado dormindo ou desligado".into(),
        Conexao::ReceptorSemTeclado { detalhe: Some(d) } => format!("receptor no USB, teclado sem resposta: {d}"),
        Conexao::NaoSuportado { .. } => "outro modelo de teclado".into(),
        Conexao::PortaInstavel { em_hub } => match em_hub {
            Some(true) => "parado: o receptor cai neste hub".into(),
            _ => "parado: o receptor não aceita os envios do app".into(),
        },
        Conexao::Erro { mensagem } => format!("erro: {mensagem}"),
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::originais::testes::caminho_de_teste;

    #[test]
    fn acrescenta_e_corta_a_metade_antiga() {
        let caminho = caminho_de_teste();
        Historico::abrir(caminho.clone()).anotar("primeira");
        Historico::abrir(caminho.clone()).anotar("segunda");
        let texto = std::fs::read_to_string(&caminho).unwrap();
        assert_eq!(texto.lines().count(), 2);
        assert!(texto.lines().last().unwrap().ends_with("  segunda"));
        std::fs::write(&caminho, "velha\n".repeat(20_000) + &"nova\n".repeat(20_000)).unwrap();
        Historico::abrir(caminho.clone());
        let texto = std::fs::read_to_string(&caminho).unwrap();
        assert!(!texto.contains("velha") && texto.contains("nova"));
    }
}
