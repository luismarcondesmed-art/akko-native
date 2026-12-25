//! O que o app guarda das macros: a que havia em cada índice, a gravação que ainda
//! não foi conferida e o nome dado pela pessoa. Contrato em docs/contratos/F17.md.
//!
//! Estes arquivos guardam a macro legível. Nenhum erro daqui cita o conteúdo.
use super::{Lista, escrever};
use crate::protocolo::macros::{Forma, MacroCrua, QUANTAS};
use crate::relogio::agora_em_ms;
use serde::{Deserialize, Serialize};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

const ARQUIVO_DOS_ORIGINAIS: &str = "originais-macros.json";
const ARQUIVO_DA_PENDENCIA: &str = "macro-pendente.json";
const ARQUIVO_DOS_NOMES: &str = "nomes-macros.json";
pub const NOME_MAX: usize = 40;

#[derive(Clone, Serialize, Deserialize)]
struct MacroOriginal {
    id: u32,
    indice: u8,
    /// Das repetições até antes dos 4 zeros, em hexadecimal.
    bytes: String,
    /// Em ms desde 1970.
    data: u64,
}

#[derive(Clone, Serialize, Deserialize)]
struct NomeDaMacro {
    id: u32,
    indice: u8,
    nome: String,
    /// A macro a que o nome foi dado. Se o teclado tiver outra, ele não vale.
    bytes: String,
}

#[derive(Serialize, Deserialize)]
struct PendenciaNoArquivo {
    id: u32,
    indice: u8,
    antes: String,
    nova: String,
    data: u64,
}

/// Prova de que estes bytes estão no disco como originais do índice. Só quem lê o
/// arquivo a cria; o canal a exige para devolver uma macro que o app não sabe criar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MacroSalva(u8, MacroCrua);

impl MacroSalva {
    pub fn conteudo(&self) -> &MacroCrua {
        &self.1
    }
    pub fn e_de(&self, indice: u8, m: &MacroCrua) -> bool {
        self.0 == indice && self.1 == *m
    }
}

/// Gravação que começou e ainda não foi conferida.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pendencia {
    pub id: u32,
    pub indice: u8,
    pub antes: MacroCrua,
    pub nova: MacroCrua,
}

pub struct MacrosGuardadas {
    originais: Lista<MacroOriginal>,
    nomes: Lista<NomeDaMacro>,
    caminho_da_pendencia: PathBuf,
    /// O erro diz que há um arquivo que não pôde ser lido: não se sabe de qual
    /// índice é, e nada pode ser gravado.
    pendencia: Result<Option<Pendencia>, String>,
}

fn guardavel(m: &MacroCrua) -> bool {
    m.forma() != Forma::Intocavel
}

fn ler_pendencia(caminho: &Path) -> Result<Option<Pendencia>, String> {
    let ruim = || format!("{} não pôde ser lido", caminho.display());
    let texto = match std::fs::read_to_string(caminho) {
        Ok(t) => t,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("{}: {e}", ruim())),
    };
    let p: PendenciaNoArquivo = serde_json::from_str(&texto).map_err(|_| ruim())?;
    let (antes, nova) = MacroCrua::de_hex(&p.antes).zip(MacroCrua::de_hex(&p.nova)).ok_or_else(ruim)?;
    if p.indice >= QUANTAS || !guardavel(&nova) {
        return Err(ruim());
    }
    Ok(Some(Pendencia { id: p.id, indice: p.indice, antes, nova }))
}

impl MacrosGuardadas {
    /// `vizinho` é um arquivo da mesma pasta.
    pub(super) fn abrir(vizinho: &Path) -> Self {
        let serve = |indice: u8, bytes: &str| {
            indice < QUANTAS && MacroCrua::de_hex(bytes).is_some_and(|m| guardavel(&m))
        };
        let caminho_da_pendencia = vizinho.with_file_name(ARQUIVO_DA_PENDENCIA);
        Self {
            originais: Lista::abrir(vizinho.with_file_name(ARQUIVO_DOS_ORIGINAIS), |i: &MacroOriginal| {
                serve(i.indice, &i.bytes)
            }),
            nomes: Lista::abrir(vizinho.with_file_name(ARQUIVO_DOS_NOMES), |i: &NomeDaMacro| serve(i.indice, &i.bytes)),
            pendencia: ler_pendencia(&caminho_da_pendencia),
            caminho_da_pendencia,
        }
    }

    pub fn original(&self, id: u32, indice: u8) -> Option<MacroSalva> {
        let o = self.originais.itens.iter().find(|i| i.id == id && i.indice == indice)?;
        Some(MacroSalva(indice, MacroCrua::de_hex(&o.bytes)?))
    }

    /// Guarda a macro que está no teclado, se ainda não houver uma do índice.
    pub fn guardar_original(&mut self, id: u32, indice: u8, m: &MacroCrua) -> Result<(), String> {
        if self.original(id, indice).is_some() {
            return Ok(());
        }
        self.originais.acrescentar(MacroOriginal { id, indice, bytes: m.hex(), data: agora_em_ms() })
    }

    pub fn pendencia(&self) -> Result<Option<&Pendencia>, String> {
        self.pendencia.as_ref().map(Option::as_ref).map_err(Clone::clone)
    }

    /// `None` apaga. Se o disco falhar, continua valendo a de antes.
    pub fn trocar_pendencia(&mut self, p: Option<Pendencia>) -> Result<(), String> {
        let caminho = &self.caminho_da_pendencia;
        let feito = match &p {
            Some(p) => {
                let (antes, nova) = (p.antes.hex(), p.nova.hex());
                let texto = PendenciaNoArquivo { id: p.id, indice: p.indice, antes, nova, data: agora_em_ms() };
                escrever(caminho, &serde_json::to_string_pretty(&texto).map_err(|e| e.to_string())?)
            }
            None => match std::fs::remove_file(caminho) {
                Err(e) if e.kind() != ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            },
        };
        feito.map_err(|e| format!("{}: {e}", caminho.display()))?;
        self.pendencia = Ok(p);
        Ok(())
    }

    pub fn nome(&self, id: u32, indice: u8, m: &MacroCrua) -> Option<&str> {
        let n = self.nomes.itens.iter().find(|n| n.id == id && n.indice == indice)?;
        (n.bytes == m.hex()).then_some(&n.nome)
    }

    /// Um nome vazio apaga o que houver.
    pub fn nomear(&mut self, id: u32, indice: u8, nome: &str, m: &MacroCrua) -> Result<(), String> {
        let mut itens = self.nomes.itens.clone();
        itens.retain(|n| n.id != id || n.indice != indice);
        if !nome.is_empty() {
            itens.push(NomeDaMacro { id, indice, nome: nome.into(), bytes: m.hex() });
        }
        self.nomes.trocar(itens)
    }
}

#[cfg(test)]
mod testes {
    use super::super::testes::{apagar, caminho_de_teste};
    use super::*;
    use crate::protocolo::macros::testes::crua;

    const A: &[u8] = &[1, 0, 4, 0x8A, 4, 10];
    const B: &[u8] = &[1, 0, 5, 0x8A, 5, 10];

    #[test]
    fn original_e_pendencia_sobrevivem_ao_reinicio() {
        let c = caminho_de_teste();
        let mut g = MacrosGuardadas::abrir(&c);
        assert_eq!(g.pendencia(), Ok(None));
        g.guardar_original(3095, 0, &crua(A)).unwrap();
        g.guardar_original(3095, 0, &crua(B)).unwrap();
        let p = Pendencia { id: 3095, indice: 0, antes: crua(A), nova: crua(B) };
        g.trocar_pendencia(Some(p.clone())).unwrap();
        let mut g = MacrosGuardadas::abrir(&c);
        let o = g.original(3095, 0).unwrap();
        assert!(o.e_de(0, &crua(A)) && !o.e_de(1, &crua(A)) && !o.e_de(0, &crua(B)));
        assert_eq!((g.original(3095, 1), g.original(1, 0)), (None, None));
        assert_eq!(g.pendencia(), Ok(Some(&p)));
        g.trocar_pendencia(None).unwrap();
        g.trocar_pendencia(None).unwrap();
        assert_eq!(MacrosGuardadas::abrir(&c).pendencia(), Ok(None));
        apagar(&c);
    }

    #[test]
    fn arquivo_estragado_nao_passa_por_ausente_nem_mostra_o_conteudo() {
        let c = caminho_de_teste();
        std::fs::create_dir_all(c.parent().unwrap()).unwrap();
        for texto in [
            "",
            "\"SEGREDO\"",
            r#"{"id":3095,"indice":16,"antes":"00 00","nova":"01 00 04 8A 04 0A","data":0}"#,
            r#"{"id":3095,"indice":0,"antes":"00 00","nova":"SEGREDO","data":0}"#,
            r#"{"id":3095,"indice":0,"antes":"00 00","nova":"00 00 04 0A","data":0}"#,
        ] {
            std::fs::write(c.with_file_name(ARQUIVO_DA_PENDENCIA), texto).unwrap();
            let e = MacrosGuardadas::abrir(&c).pendencia().map(|p| p.cloned()).unwrap_err();
            assert!(!e.contains("SEGREDO"), "{e}");
        }
        std::fs::write(c.with_file_name(ARQUIVO_DOS_ORIGINAIS), r#"["SEGREDO"]"#).unwrap();
        let e = MacrosGuardadas::abrir(&c).guardar_original(3095, 0, &crua(A)).unwrap_err();
        assert!(!e.contains("SEGREDO"), "{e}");
        apagar(&c);
    }

    #[test]
    fn nome_so_vale_para_a_mesma_macro() {
        let c = caminho_de_teste();
        let mut g = MacrosGuardadas::abrir(&c);
        g.nomear(3095, 0, "Olá", &crua(A)).unwrap();
        g.nomear(3095, 1, "Outra", &crua(A)).unwrap();
        g.nomear(3095, 0, "Assinatura", &crua(A)).unwrap();
        let mut g = MacrosGuardadas::abrir(&c);
        assert_eq!(g.nome(3095, 0, &crua(A)), Some("Assinatura"));
        assert_eq!(g.nome(3095, 0, &crua(B)), None);
        g.nomear(3095, 0, "", &crua(A)).unwrap();
        assert_eq!((g.nome(3095, 0, &crua(A)), g.nome(3095, 1, &crua(A))), (None, Some("Outra")));
        apagar(&c);
    }
}
