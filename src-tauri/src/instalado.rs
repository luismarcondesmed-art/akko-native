//! O app instalado é uma pasta: o programa, a interface em arquivos e a lista deles.
//! Assim uma atualização troca só o que mudou.
use akko_ajudante::arquivos::Lista;
use semver::Version;
use std::borrow::Cow;
use std::path::{Component, Path, PathBuf};
use std::sync::OnceLock;
use tauri::utils::assets::{AssetKey, AssetsIter, CspHash};
use tauri::{Assets, Context, Runtime};

const INTERFACE: &str = "interface";

/// A da lista, porque uma versão pode mudar só a interface e manter este executável.
pub fn versao() -> &'static Version {
    static VERSAO: OnceLock<Version> = OnceLock::new();
    VERSAO.get_or_init(|| {
        let da_lista = akko_ajudante::pasta_do_programa().ok().and_then(|p| Lista::da_pasta(&p).ok());
        da_lista.map_or_else(|| env!("CARGO_PKG_VERSION").parse().expect("versão do Cargo.toml"), |l| l.versao)
    })
}

/// Sem a pasta, vale o que está no executável: a interface, numa compilação comum, ou o
/// aviso de que faltam arquivos, na instalada.
pub fn usar_a_pasta<R: Runtime>(contexto: &mut Context<R>) {
    let Ok(programa) = akko_ajudante::pasta_do_programa() else { return };
    let pasta = programa.join(INTERFACE);
    if pasta.join("index.html").is_file() {
        contexto.set_assets(Box::new(NaPasta(pasta)));
    }
}

struct NaPasta(PathBuf);

impl NaPasta {
    fn caminho(&self, chave: &str) -> Option<PathBuf> {
        let relativo = Path::new(chave.trim_start_matches('/'));
        relativo.components().all(|c| matches!(c, Component::Normal(_))).then(|| self.0.join(relativo))
    }
}

impl<R: Runtime> Assets<R> for NaPasta {
    fn get(&self, chave: &AssetKey) -> Option<Cow<'_, [u8]>> {
        std::fs::read(self.caminho(chave.as_ref())?).ok().map(Cow::Owned)
    }

    fn iter(&self) -> Box<AssetsIter<'_>> {
        Box::new(std::iter::empty())
    }

    /// A página não tem código dentro do HTML.
    fn csp_hashes(&self, _: &AssetKey) -> Box<dyn Iterator<Item = CspHash<'_>> + '_> {
        Box::new(std::iter::empty())
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn nao_sai_da_pasta() {
        let p = NaPasta("C:\\app\\interface".into());
        assert_eq!(p.caminho("/assets/app.js"), Some("C:\\app\\interface\\assets\\app.js".into()));
        for c in ["/../akko-native.exe", "/a/../../x", "/C:/Windows/win.ini", "/a\\..\\..\\x"] {
            assert_eq!(p.caminho(c), None, "{c}");
        }
    }
}
