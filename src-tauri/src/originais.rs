//! Valores que o teclado tinha antes da primeira gravação do app, guardados em
//! disco para que sempre haja volta. Um valor salvo nunca é sobrescrito.
use crate::protocolo::macros::MacroCrua;
use crate::protocolo::cores::{Cores, PADROES};
use crate::protocolo::debounce;
use crate::protocolo::luz::{AlvoLuz, Bytes, bytes};
use crate::protocolo::perfil;
use crate::protocolo::quadro::Quadro;
use crate::protocolo::sono::{self, Tempos};
use crate::protocolo::tecla::{self, Valor};
use crate::relogio::agora_em_ms;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

pub mod macros;

pub const ARQUIVO: &str = "originais.json";
/// Na mesma pasta.
const ARQUIVO_DAS_TECLAS: &str = "originais-teclas.json";
const ARQUIVO_DO_SONO: &str = "originais-sono.json";
const ARQUIVO_DO_DEBOUNCE: &str = "originais-debounce.json";
const ARQUIVO_DAS_CORES: &str = "originais-cores.json";

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Original {
    id: u32,
    alvo: AlvoLuz,
    /// Resposta inteira do teclado, em hexadecimal.
    bytes: String,
    /// Em ms desde 1970.
    data: u64,
}

// Sem `Debug`: pode trazer o conteúdo de uma macro.
#[derive(Clone, Serialize, Deserialize)]
struct TeclaOriginal {
    id: u32,
    /// De 0 a 3.
    perfil: u8,
    indice: u8,
    valor: String,
    /// O que havia na macro, se a tecla tocava uma: o valor só diz qual.
    #[serde(rename = "macro", default, skip_serializing_if = "Option::is_none")]
    conteudo: Option<String>,
    /// Em ms desde 1970.
    data: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct RespostaOriginal {
    id: u32,
    /// Resposta inteira do teclado, em hexadecimal.
    bytes: String,
    /// Em ms desde 1970.
    data: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct CoresOriginais {
    id: u32,
    /// De 0 a 4.
    padrao: u8,
    /// Em hexadecimal.
    bytes: String,
    /// Em ms desde 1970.
    data: u64,
}

impl CoresOriginais {
    fn cores(&self) -> Option<Cores> {
        bytes_de(&self.bytes)?.try_into().ok()
    }
}

impl RespostaOriginal {
    fn valor<V>(&self, ler: fn(&Quadro) -> Option<V>) -> Option<V> {
        ler(&quadro_de(&self.bytes)?)
    }
}

impl Lista<RespostaOriginal> {
    fn valor<V>(&self, id: u32, ler: fn(&Quadro) -> Option<V>) -> Option<V> {
        self.itens.iter().find(|i| i.id == id)?.valor(ler)
    }

    /// Só se ainda não houver uma.
    fn guardar(&mut self, id: u32, q: &Quadro) -> Result<(), String> {
        if self.itens.iter().any(|i| i.id == id) {
            return Ok(());
        }
        self.acrescentar(RespostaOriginal { id, bytes: hex(q), data: agora_em_ms() })
    }
}

/// O erro do serde pode citar um trecho do arquivo, e alguns guardam macros.
fn sem_citar(e: serde_json::Error) -> String {
    format!("erro na linha {}, coluna {}", e.line(), e.column())
}

/// Um arquivo que só cresce, menos o dos nomes.
struct Lista<T> {
    caminho: PathBuf,
    itens: Vec<T>,
    /// O arquivo existe, mas não pôde ser lido. Gravar por cima dele perderia os
    /// valores que talvez ainda estejam lá.
    ilegivel: Option<String>,
}

impl<T: Clone + Serialize + DeserializeOwned> Lista<T> {
    fn abrir(caminho: PathBuf, serve: impl Fn(&T) -> bool) -> Self {
        let lido = match std::fs::read_to_string(&caminho) {
            Ok(t) => serde_json::from_str::<Vec<T>>(&t).map_err(sem_citar).and_then(|itens| {
                if itens.iter().all(serve) { Ok(itens) } else { Err("há um valor que não é do teclado".into()) }
            }),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(vec![]),
            Err(e) => Err(e.to_string()),
        };
        let (itens, ilegivel) = match lido {
            Ok(i) => (i, None),
            Err(e) => (vec![], Some(format!("{} não pôde ser lido: {e}", caminho.display()))),
        };
        Self { caminho, itens, ilegivel }
    }

    fn acrescentar(&mut self, item: T) -> Result<(), String> {
        let mut itens = self.itens.clone();
        itens.push(item);
        self.trocar(itens)
    }

    fn trocar(&mut self, itens: Vec<T>) -> Result<(), String> {
        if let Some(e) = &self.ilegivel {
            return Err(e.clone());
        }
        escrever(&self.caminho, &serde_json::to_string_pretty(&itens).map_err(|e| e.to_string())?)
            .map_err(|e| format!("{}: {e}", self.caminho.display()))?;
        self.itens = itens;
        Ok(())
    }
}

pub struct Originais {
    luzes: Lista<Original>,
    teclas: Lista<TeclaOriginal>,
    sono: Lista<RespostaOriginal>,
    debounce: Lista<RespostaOriginal>,
    cores: Lista<CoresOriginais>,
    pub macros: macros::MacrosGuardadas,
}

impl Originais {
    /// `caminho` é o arquivo das luzes; os outros ficam ao lado.
    pub fn abrir(caminho: PathBuf) -> Self {
        let teclas = caminho.with_file_name(ARQUIVO_DAS_TECLAS);
        let sono = caminho.with_file_name(ARQUIVO_DO_SONO);
        let debounce = caminho.with_file_name(ARQUIVO_DO_DEBOUNCE);
        let cores = caminho.with_file_name(ARQUIVO_DAS_CORES);
        Self {
            cores: Lista::abrir(cores, |i: &CoresOriginais| i.padrao < PADROES && i.cores().is_some()),
            macros: macros::MacrosGuardadas::abrir(&caminho),
            sono: Lista::abrir(sono, |i: &RespostaOriginal| i.valor(sono::tempos).is_some()),
            debounce: Lista::abrir(debounce, |i: &RespostaOriginal| i.valor(debounce::valor).is_some()),
            luzes: Lista::abrir(caminho, |i: &Original| ler_hex(i).is_some()),
            teclas: Lista::abrir(teclas, |i: &TeclaOriginal| {
                i.perfil < perfil::QUANTOS && tecla::fabrica(i.indice).is_some() && tecla::ler(&i.valor).is_some()
            }),
        }
    }

    pub fn ler(&self, id: u32, alvo: AlvoLuz) -> Option<Bytes> {
        self.luzes.itens.iter().find(|i| i.id == id && i.alvo == alvo).and_then(ler_hex).map(|q| bytes(&q))
    }

    /// Guarda a resposta do teclado, se ainda não houver uma para o alvo.
    pub fn guardar(&mut self, id: u32, alvo: AlvoLuz, q: &Quadro) -> Result<(), String> {
        if self.ler(id, alvo).is_some() {
            return Ok(());
        }
        self.luzes.acrescentar(Original { id, alvo, bytes: hex(q), data: agora_em_ms() })
    }

    pub fn sono(&self, id: u32) -> Option<Tempos> {
        self.sono.valor(id, sono::tempos)
    }

    /// Guarda a resposta do teclado, se ainda não houver uma.
    pub fn guardar_sono(&mut self, id: u32, q: &Quadro) -> Result<(), String> {
        self.sono.guardar(id, q)
    }

    pub fn debounce(&self, id: u32) -> Option<u8> {
        self.debounce.valor(id, debounce::valor)
    }

    /// Guarda a resposta do teclado, se ainda não houver uma.
    pub fn guardar_debounce(&mut self, id: u32, q: &Quadro) -> Result<(), String> {
        self.debounce.guardar(id, q)
    }

    pub fn cores(&self, id: u32, padrao: u8) -> Option<Cores> {
        self.cores.itens.iter().find(|i| i.id == id && i.padrao == padrao)?.cores()
    }

    /// Guarda as cores do padrão, se ainda não houver.
    pub fn guardar_cores(&mut self, id: u32, padrao: u8, c: &Cores) -> Result<(), String> {
        if self.cores(id, padrao).is_some() {
            return Ok(());
        }
        self.cores.acrescentar(CoresOriginais { id, padrao, bytes: hex(c), data: agora_em_ms() })
    }

    /// Índice e valor das teclas do perfil que o app já gravou alguma vez.
    pub fn teclas(&self, id: u32, perfil: u8) -> BTreeMap<u8, Valor> {
        let deste = self.teclas.itens.iter().filter(|i| i.id == id && i.perfil == perfil);
        // De trás para a frente: se houver dois, vale o primeiro.
        deste.rev().filter_map(|i| Some((i.indice, tecla::ler(&i.valor)?))).collect()
    }

    /// O que havia na macro que a tecla tocava antes da primeira gravação.
    pub fn macro_da_tecla(&self, id: u32, perfil: u8, indice: u8) -> Option<MacroCrua> {
        let mut deste = self.teclas.itens.iter().filter(|i| i.id == id && i.perfil == perfil && i.indice == indice);
        MacroCrua::de_hex(deste.next()?.conteudo.as_ref()?)
    }

    /// Guarda o valor da tecla, se ainda não houver um. `conteudo` é o da macro que
    /// ela toca, se tocar uma.
    pub fn guardar_tecla(&mut self, id: u32, perfil: u8, indice: u8, v: &Valor, conteudo: Option<&MacroCrua>) -> Result<(), String> {
        if self.teclas(id, perfil).contains_key(&indice) {
            return Ok(());
        }
        let valor = tecla::escrever(v);
        self.teclas.acrescentar(TeclaOriginal { id, perfil, indice, valor, conteudo: conteudo.map(MacroCrua::hex), data: agora_em_ms() })
    }
}

/// Escreve ao lado e troca, para que uma queda de energia não deixe meio arquivo.
pub(crate) fn escrever(caminho: &Path, texto: &str) -> std::io::Result<()> {
    std::fs::rename(escrever_ao_lado(caminho, texto)?, caminho)
}

/// Devolve o arquivo provisório, já guardado no disco.
pub(crate) fn escrever_ao_lado(caminho: &Path, texto: &str) -> std::io::Result<PathBuf> {
    if let Some(pasta) = caminho.parent() {
        std::fs::create_dir_all(pasta)?;
    }
    let novo = caminho.with_extension("novo");
    let mut f = std::fs::File::create(&novo)?;
    f.write_all(texto.as_bytes())?;
    f.sync_all()?;
    Ok(novo)
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" ")
}

fn quadro_de(texto: &str) -> Option<Quadro> {
    bytes_de(texto)?.try_into().ok()
}

fn bytes_de(texto: &str) -> Option<Vec<u8>> {
    texto.split(' ').map(|x| u8::from_str_radix(x, 16)).collect::<Result<_, _>>().ok()
}

fn ler_hex(o: &Original) -> Option<Quadro> {
    quadro_de(&o.bytes).filter(|q| q[0] == o.alvo.comando_de_leitura())
}

#[cfg(test)]
pub mod testes {
    use super::*;
    use crate::simulado::captura;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// Caminho novo em uma pasta temporária que ainda não existe.
    pub fn caminho_de_teste() -> PathBuf {
        static N: AtomicU32 = AtomicU32::new(0);
        let n = N.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!("akko-native-teste-{}-{n}", std::process::id())).join(ARQUIVO)
    }
    pub fn apagar(caminho: &Path) {
        let _ = std::fs::remove_dir_all(caminho.parent().unwrap());
    }

    #[test]
    fn guarda_uma_vez_e_sobrevive_ao_reinicio() {
        let c = caminho_de_teste();
        let mut o = Originais::abrir(c.clone());
        assert_eq!(o.ler(3095, AlvoLuz::Principal), None);
        o.guardar(3095, AlvoLuz::Principal, &captura("87")).unwrap();
        let mut outro = captura("87");
        outro[3] = 0;
        o.guardar(3095, AlvoLuz::Principal, &outro).unwrap();
        let o = Originais::abrir(c.clone());
        assert_eq!(o.ler(3095, AlvoLuz::Principal), Some(bytes(&captura("87"))));
        assert_eq!(o.ler(3095, AlvoLuz::Lateral), None);
        assert_eq!(o.ler(1, AlvoLuz::Principal), None);
        apagar(&c);
    }

    #[test]
    fn arquivo_estragado_nao_e_sobrescrito() {
        let c = caminho_de_teste();
        std::fs::create_dir_all(c.parent().unwrap()).unwrap();
        for texto in ["{", r#"[{"id":3095,"alvo":"principal","bytes":"88 01","data":0}]"#] {
            std::fs::write(&c, texto).unwrap();
            assert!(Originais::abrir(c.clone()).guardar(3095, AlvoLuz::Principal, &captura("87")).is_err());
            assert_eq!(std::fs::read_to_string(&c).unwrap(), texto);
        }
        apagar(&c);
    }

    /// O arquivo das versões que ainda não conheciam as macros.
    #[test]
    fn teclas_de_antes_das_macros_continuam_abrindo() {
        let caminho = caminho_de_teste();
        std::fs::create_dir_all(caminho.parent().unwrap()).unwrap();
        let antigo = r#"[{"id":3095,"perfil":0,"indice":90,"valor":"00004700","data":1},{"id":3095,"perfil":0,"indice":3,"valor":"09000200","data":1}]"#;
        std::fs::write(caminho.with_file_name(ARQUIVO_DAS_TECLAS), antigo).unwrap();
        let mut o = Originais::abrir(caminho.clone());
        assert_eq!(o.teclas(3095, 0), BTreeMap::from([(90, [0, 0, 0x47, 0]), (3, [9, 0, 2, 0])]));
        assert_eq!(o.macro_da_tecla(3095, 0, 3), None, "não se sabe o que havia nela");
        o.guardar_tecla(3095, 0, 8, &[0, 0, 5, 0], None).unwrap();
        let texto = std::fs::read_to_string(caminho.with_file_name(ARQUIVO_DAS_TECLAS)).unwrap();
        assert!(!texto.contains("macro"), "a versão anterior também abre este");
        assert_eq!(Originais::abrir(caminho.clone()).teclas(3095, 0).len(), 3);
        apagar(&caminho);
    }

    #[test]
    fn tecla_guarda_o_primeiro_valor_por_perfil() {
        let caminho = caminho_de_teste();
        let mut o = Originais::abrir(caminho.clone());
        o.guardar_tecla(3095, 0, 90, &[0, 0, 0x47, 0], None).unwrap();
        o.guardar_tecla(3095, 0, 90, &[0, 0, 4, 0], None).unwrap();
        o.guardar_tecla(3095, 1, 90, &[0, 0, 5, 0], None).unwrap();
        let o = Originais::abrir(caminho.clone());
        assert_eq!(o.teclas(3095, 0), BTreeMap::from([(90, [0, 0, 0x47, 0])]));
        assert_eq!(o.teclas(3095, 1), BTreeMap::from([(90, [0, 0, 5, 0])]));
        assert!(o.teclas(3095, 2).is_empty() && o.teclas(1, 0).is_empty());
        assert!(!caminho.exists(), "o das luzes é outro arquivo");
        apagar(&caminho);
    }

    /// Escrito pela versão que só gravava luzes e perfil.
    #[test]
    fn le_o_arquivo_da_versao_anterior() {
        let caminho = caminho_de_teste();
        std::fs::create_dir_all(caminho.parent().unwrap()).unwrap();
        let q = captura("87");
        let texto = format!(
            "[\n  {{\n    \"id\": 3095,\n    \"alvo\": \"principal\",\n    \"bytes\": \"{}\",\n    \"data\": 1798035909000\n  }}\n]",
            hex(&q)
        );
        std::fs::write(&caminho, &texto).unwrap();
        let mut o = Originais::abrir(caminho.clone());
        assert_eq!(o.ler(3095, AlvoLuz::Principal), Some(bytes(&q)));
        o.guardar_tecla(3095, 0, 90, &[0, 0, 0x47, 0], None).unwrap();
        assert_eq!(std::fs::read_to_string(&caminho).unwrap(), texto, "gravar uma tecla não mexe nele");
        apagar(&caminho);
    }

    #[test]
    fn tecla_que_nao_existe_torna_o_arquivo_ilegivel() {
        for (perfil, indice) in [(4, 90), (0, 10), (0, 200)] {
            let caminho = caminho_de_teste();
            std::fs::create_dir_all(caminho.parent().unwrap()).unwrap();
            let item = format!(r#"[{{"id":3095,"perfil":{perfil},"indice":{indice},"valor":"00000400","data":0}}]"#);
            std::fs::write(caminho.with_file_name(ARQUIVO_DAS_TECLAS), item).unwrap();
            let mut o = Originais::abrir(caminho.clone());
            assert!(o.teclas(3095, perfil).is_empty());
            assert!(o.guardar_tecla(3095, 0, 90, &[0; 4], None).is_err(), "{perfil} {indice}");
            apagar(&caminho);
        }
    }

    #[test]
    fn arquivo_de_teclas_estragado_nao_e_sobrescrito_nem_derruba_o_das_luzes() {
        let caminho = caminho_de_teste();
        let teclas = caminho.with_file_name(ARQUIVO_DAS_TECLAS);
        std::fs::create_dir_all(caminho.parent().unwrap()).unwrap();
        std::fs::write(&teclas, "[{").unwrap();
        let mut o = Originais::abrir(caminho.clone());
        assert!(o.guardar_tecla(3095, 0, 90, &[0; 4], None).is_err());
        assert_eq!(std::fs::read_to_string(&teclas).unwrap(), "[{");
        o.guardar(3095, AlvoLuz::Principal, &captura("87")).unwrap();
        apagar(&caminho);
    }

    #[test]
    fn sono_guarda_o_primeiro_valor() {
        let caminho = caminho_de_teste();
        let mut o = Originais::abrir(caminho.clone());
        let mut outro = captura("91");
        outro[8] = 0;
        o.guardar_sono(3095, &captura("91")).unwrap();
        o.guardar_sono(3095, &outro).unwrap();
        let o = Originais::abrir(caminho.clone());
        assert_eq!((o.sono(3095), o.sono(1)), (sono::tempos(&captura("91")), None));
        // Um valor que o app não gravaria não serve de volta, e o arquivo fica como está.
        let arquivo = caminho.with_file_name(ARQUIVO_DO_SONO);
        let ruim = std::fs::read_to_string(&arquivo).unwrap().replace("84 03 58 02", "00 00 58 02");
        std::fs::write(&arquivo, &ruim).unwrap();
        let mut o = Originais::abrir(caminho.clone());
        assert_eq!(o.sono(3095), None);
        assert!(o.guardar_sono(3095, &captura("91")).is_err());
        assert_eq!(std::fs::read_to_string(&arquivo).unwrap(), ruim);
        apagar(&caminho);
    }
}
