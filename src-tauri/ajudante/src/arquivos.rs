//! A lista dos arquivos de uma versão. Vai na pasta do app e, assinada, na página de
//! versões: comparar as duas diz o que baixar.
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use minisign_verify::{PublicKey, Signature};
use semver::Version;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

pub const LISTA: &str = "arquivos.json";
pub const ASSINATURA: &str = "arquivos.json.sig";
/// A mesma de `tauri.conf.json`.
pub const CHAVE: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDEyRTBCOTI0RENCNDVFODMKUldTRFhyVGNKTG5nRW0zdjdSM2ozMzArUFh2SXBvYnpNL0RGMmU0ME91V1lWS3hRYUR3RHo2V2cK";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Arquivo {
    /// Relativo à pasta do app, com `/`.
    pub caminho: String,
    pub sha256: String,
    pub tamanho: u64,
    /// Comprimido, como é baixado.
    pub baixar: u64,
}

impl Arquivo {
    /// Na página de versões não há pastas.
    pub fn nome_publicado(&self) -> String {
        format!("{}.gz", self.caminho.replace('/', "_"))
    }

    pub fn confere(&self, conteudo: &[u8]) -> bool {
        conteudo.len() as u64 == self.tamanho && resumo(conteudo) == self.sha256
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lista {
    pub versao: Version,
    pub arquivos: Vec<Arquivo>,
}

impl Lista {
    pub fn ler(texto: &[u8]) -> Result<Self, String> {
        let lista: Self = serde_json::from_slice(texto).map_err(|e| format!("lista de arquivos ilegível: {e}"))?;
        match lista.arquivos.iter().find(|a| !caminho_seguro(&a.caminho)) {
            Some(a) => Err(format!("caminho recusado: {}", a.caminho)),
            None => Ok(lista),
        }
    }

    /// Só serve se a assinatura for a de quem publica o app.
    pub fn conferida(texto: &[u8], assinatura: &str, chave: &str) -> Result<Self, String> {
        let decifrar = |t: &str| {
            let bytes = BASE64_STANDARD.decode(t.trim()).map_err(|e| e.to_string())?;
            String::from_utf8(bytes).map_err(|e| e.to_string())
        };
        let chave = PublicKey::decode(&decifrar(chave)?).map_err(|e| e.to_string())?;
        let assinatura = Signature::decode(&decifrar(assinatura)?).map_err(|e| e.to_string())?;
        chave.verify(texto, &assinatura, false).map_err(|_| "a assinatura da lista não confere".to_string())?;
        Self::ler(texto)
    }

    pub fn da_pasta(pasta: &Path) -> Result<Self, String> {
        Self::ler(&std::fs::read(pasta.join(LISTA)).map_err(|e| e.to_string())?)
    }

    /// Os que faltam na pasta ou estão diferentes. Olha os arquivos, e não a lista
    /// antiga: um arquivo estragado também é trocado.
    pub fn a_trocar(&self, pasta: &Path) -> Vec<Arquivo> {
        let igual = |a: &&Arquivo| std::fs::read(pasta.join(&a.caminho)).is_ok_and(|c| a.confere(&c));
        self.arquivos.iter().filter(|a| !igual(a)).cloned().collect()
    }

    /// Da versão antiga, e que esta não tem mais.
    pub fn a_apagar(&self, antiga: &Lista) -> Vec<PathBuf> {
        let ainda = |c: &str| self.arquivos.iter().any(|a| a.caminho.eq_ignore_ascii_case(c));
        antiga.arquivos.iter().filter(|a| !ainda(&a.caminho)).map(|a| PathBuf::from(&a.caminho)).collect()
    }
}

pub fn resumo(conteudo: &[u8]) -> String {
    Sha256::digest(conteudo).iter().map(|b| format!("{b:02x}")).collect()
}

/// Nada que saia da pasta do app, nem os nomes que a troca usa.
fn caminho_seguro(c: &str) -> bool {
    !c.eq_ignore_ascii_case(LISTA)
        && !c.eq_ignore_ascii_case(ASSINATURA)
        && c.split('/').all(|p| {
            !p.is_empty()
                && !p.starts_with('.')
                && !p.ends_with('.')
                && p.chars().all(|x| x.is_ascii_alphanumeric() || "-_.".contains(x))
        })
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn recusa_caminhos_que_saem_da_pasta() {
        for c in ["../x", "a/../b", "C:/x", "/x", "a\\b", "", "a//b", "arquivos.json", "x:y", "a."] {
            assert!(!caminho_seguro(c), "{c}");
        }
        assert!(caminho_seguro("interface/assets/app.js") && caminho_seguro("akko-native.exe"));
    }
}
