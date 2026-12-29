//! Portas USB em que o receptor cai quando o app fala com ele (docs/PROTOCOLO.md, 3.2).
//! Cada envio ali pode cortar a digitação: o app não envia nada até a pessoa pedir.
use crate::originais::escrever;
use std::collections::BTreeSet;
use std::path::PathBuf;

pub const ARQUIVO: &str = "portas-instaveis.json";

pub struct PortasInstaveis {
    caminho: PathBuf,
    /// Como em `Porta::id`. As mesmas que estão no disco.
    marcadas: BTreeSet<String>,
    /// Marcadas em que a pessoa pediu para tentar de novo.
    em_prova: BTreeSet<String>,
}

impl PortasInstaveis {
    /// Um arquivo ilegível é como nenhum: o pior é uma porta ser marcada de novo.
    pub fn abrir(caminho: PathBuf) -> Self {
        let marcadas = std::fs::read_to_string(&caminho).ok().and_then(|t| serde_json::from_str(&t).ok());
        Self { caminho, marcadas: marcadas.unwrap_or_default(), em_prova: BTreeSet::new() }
    }

    /// Verdadeiro se nada pode ser enviado a esta porta.
    pub fn parada(&self, porta: &str) -> bool {
        self.marcada(porta) && !self.em_prova.contains(porta)
    }

    pub fn marcada(&self, porta: &str) -> bool {
        self.marcadas.contains(porta)
    }

    /// A marca só sai do disco se a porta se mostrar boa.
    pub fn por_a_prova(&mut self, porta: &str) {
        if self.marcada(porta) {
            self.em_prova.insert(porta.into());
        }
    }

    pub fn marcar(&mut self, porta: &str) {
        self.em_prova.remove(porta);
        if self.marcadas.insert(porta.into()) {
            self.salvar();
        }
    }

    pub fn desmarcar(&mut self, porta: &str) {
        self.em_prova.remove(porta);
        if self.marcadas.remove(porta) {
            self.salvar();
        }
    }

    /// Sem conseguir guardar, a marca vale até o app fechar.
    fn salvar(&self) {
        let texto = serde_json::to_string_pretty(&self.marcadas).expect("só textos");
        if let Err(e) = escrever(&self.caminho, &texto) {
            super::historico::falha(&format!("falha ao guardar as portas instáveis: {e}"));
        }
    }
}
