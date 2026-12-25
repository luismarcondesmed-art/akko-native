//! As cópias no disco. O app nunca apaga nem sobrescreve uma delas.
use super::{Aparelho, Conteudo, Dado, ErroCopia, Item, Resumo, hex};
use crate::originais::escrever_ao_lado;
use crate::permitidos::ID_SUPORTADO;
use crate::protocolo::macros::MacroCrua;
use crate::protocolo::tecla::Matriz;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::io::{ErrorKind, Read};
use std::path::{Component, Path, PathBuf};

const FORMATO: &str = "akko-native-copia";
const VERSAO: u64 = 1;
const EXTENSAO: &str = "json";
/// Bem acima de uma cópia completa.
const TAMANHO_MAX: u64 = 1024 * 1024;
/// Última data que a tela sabe mostrar.
const DATA_MAX: u64 = 8_640_000_000_000_000;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ConteudoNoArquivo {
    criada_em: u64,
    app: String,
    teclado: Aparelho,
    itens: BTreeMap<String, DadoNoArquivo>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum DadoNoArquivo {
    Bytes(String),
    Faltando(String),
}

/// CRC-32 IEEE, o mesmo do ZIP.
fn crc32(b: &[u8]) -> u32 {
    !b.iter().fold(!0u32, |c, b| {
        (0..8).fold(c ^ u32::from(*b), |c, _| if c & 1 == 1 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 })
    })
}

fn soma(conteudo: &Value) -> String {
    format!("{:08X}", crc32(conteudo.to_string().as_bytes()))
}

fn ler_hex(texto: &str) -> Option<Vec<u8>> {
    let byte = |x: &str| {
        let certo = x.len() == 2 && x.bytes().all(|c| c.is_ascii_hexdigit());
        certo.then(|| u8::from_str_radix(x, 16).ok()).flatten()
    };
    texto.split(' ').map(byte).collect()
}

fn escrever(c: &Conteudo) -> Result<String, String> {
    let dado = |d: &Dado| match d {
        Dado::Lido(b) => DadoNoArquivo::Bytes(hex(b, " ")),
        Dado::Faltando(m) => DadoNoArquivo::Faltando(m.clone()),
    };
    let conteudo = serde_json::to_value(ConteudoNoArquivo {
        criada_em: c.criada_em,
        app: c.app.clone(),
        teclado: c.teclado.clone(),
        itens: c.itens.iter().map(|(i, d)| (i.nome(), dado(d))).collect(),
    })
    .map_err(|e| e.to_string())?;
    let tudo = serde_json::json!({
        "formato": FORMATO, "versao": VERSAO, "crc32": soma(&conteudo), "conteudo": conteudo,
    });
    serde_json::to_string_pretty(&tudo).map_err(|e| e.to_string())
}

/// O erro explica por que o texto não serve.
fn interpretar(texto: &str) -> Result<Conteudo, String> {
    // O Bloco de Notas pode acrescentar a marca no início ao salvar.
    let tudo: Value = serde_json::from_str(texto.trim_start_matches('\u{feff}'))
        .map_err(|_| "O arquivo está incompleto ou não é uma cópia do Akko Native")?;
    if tudo["formato"] != FORMATO {
        return Err("O arquivo não é uma cópia do Akko Native".into());
    }
    match tudo["versao"].as_u64() {
        Some(VERSAO) => {}
        Some(v) if v > VERSAO => return Err("A cópia foi feita por uma versão mais nova do app".into()),
        _ => return Err("A versão da cópia não é conhecida".into()),
    }
    let conteudo = &tudo["conteudo"];
    if tudo["crc32"] != soma(conteudo) {
        return Err("O arquivo foi alterado ou está estragado: a verificação não confere".into());
    }
    let c = ConteudoNoArquivo::deserialize(conteudo).map_err(|e| format!("Conteúdo inválido: {e}"))?;
    if c.teclado.id != ID_SUPORTADO {
        return Err(format!("A cópia é de outro teclado (modelo {})", c.teclado.id));
    }
    if c.criada_em > DATA_MAX {
        return Err("A data da cópia é inválida".into());
    }
    let mut guardados = c.itens;
    let mut itens = vec![];
    for item in Item::todos() {
        let dado = match guardados.remove(&item.nome()) {
            None => Dado::Faltando("Não está no arquivo".into()),
            Some(DadoNoArquivo::Faltando(m)) => Dado::Faltando(m),
            Some(DadoNoArquivo::Bytes(t)) => {
                let b = ler_hex(&t).ok_or_else(|| format!("Os bytes de {} são inválidos", item.nome()))?;
                item.conferir(&b).map_err(|e| format!("O valor de {} é inválido: {e}", item.nome()))?;
                Dado::Lido(b)
            }
        };
        itens.push((item, dado));
    }
    if let Some(nome) = guardados.keys().next() {
        return Err(format!("A cópia traz um item desconhecido: {nome}"));
    }
    Ok(Conteudo { criada_em: c.criada_em, app: c.app, teclado: c.teclado, itens })
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Recusada {
    pub arquivo: String,
    pub motivo: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Lista {
    pub pasta: String,
    /// Da mais nova para a mais antiga.
    pub copias: Vec<Resumo>,
    pub recusadas: Vec<Recusada>,
}

/// Nome do arquivo e o que há nele, ou por que não serve.
type Lida = (String, Result<Conteudo, String>);

pub struct PastaDeCopias(PathBuf);

impl PastaDeCopias {
    /// Só é criada no disco quando a primeira cópia é guardada.
    pub fn em(documentos: &Path) -> Self {
        Self(documentos.join("Akko Native").join("Cópias"))
    }

    fn erro(&self, e: impl std::fmt::Display) -> ErroCopia {
        ErroCopia::Arquivo { mensagem: format!("{}: {e}", self.0.display()) }
    }

    /// `quando` vai no nome do arquivo.
    pub fn criar(&self, c: &Conteudo, quando: &str) -> Result<Resumo, ErroCopia> {
        let texto = escrever(c).map_err(|e| self.erro(e))?;
        let base = format!("Akko {} {quando}", c.teclado.modelo);
        let novo = escrever_ao_lado(&self.0.join(format!("{base}.{EXTENSAO}")), &texto).map_err(|e| self.erro(e))?;
        let resultado = self.conferir_e_nomear(c, &novo, &base);
        if resultado.is_err() {
            // Se sobrar, não tem a extensão das cópias e não aparece na lista.
            let _ = std::fs::remove_file(&novo);
        }
        resultado
    }

    fn conferir_e_nomear(&self, c: &Conteudo, novo: &Path, base: &str) -> Result<Resumo, ErroCopia> {
        if ler_copia(novo).as_ref() != Ok(c) {
            return Err(self.erro("a cópia não foi guardada como devia"));
        }
        let mut nome = format!("{base}.{EXTENSAO}");
        let mut n = 1;
        while self.0.join(&nome).try_exists().map_err(|e| self.erro(e))? {
            n += 1;
            nome = format!("{base} ({n}).{EXTENSAO}");
        }
        std::fs::rename(novo, self.0.join(&nome)).map_err(|e| self.erro(e))?;
        Ok(c.resumo(&nome))
    }

    /// Todos os arquivos com a extensão das cópias.
    fn ler_todas(&self) -> Result<Vec<Lida>, ErroCopia> {
        let mut lidas = vec![];
        let entradas = match std::fs::read_dir(&self.0) {
            Ok(e) => e,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(lidas),
            Err(e) => return Err(self.erro(e)),
        };
        for entrada in entradas {
            let caminho = entrada.map_err(|e| self.erro(e))?.path();
            if !e_arquivo_comum(&caminho) || !tem_a_extensao(&caminho) {
                continue;
            }
            let arquivo = caminho.file_name().unwrap_or_default().to_string_lossy().into_owned();
            lidas.push((arquivo, ler_copia(&caminho)));
        }
        Ok(lidas)
    }

    pub fn listar(&self) -> Result<Lista, ErroCopia> {
        let mut lista = Lista { pasta: self.0.display().to_string(), copias: vec![], recusadas: vec![] };
        for (arquivo, lida) in self.ler_todas()? {
            match lida {
                Ok(c) => lista.copias.push(c.resumo(&arquivo)),
                Err(motivo) => lista.recusadas.push(Recusada { arquivo, motivo }),
            }
        }
        lista.copias.sort_by(|a, b| b.criada_em.cmp(&a.criada_em).then_with(|| b.arquivo.cmp(&a.arquivo)));
        lista.recusadas.sort_by(|a, b| a.arquivo.cmp(&b.arquivo));
        Ok(lista)
    }

    /// As teclas do perfil, de 0 a 3, em cada cópia íntegra; `None` na que não as
    /// tem. Uma pasta que não pode ser lida é o mesmo que nenhuma cópia.
    pub fn teclas_do_perfil(&self, perfil: u8) -> Vec<Option<Matriz>> {
        let lidas = self.ler_todas().unwrap_or_default();
        lidas.into_iter().filter_map(|(_, c)| c.ok()).map(|c| c.teclas(perfil)).collect()
    }

    /// O mesmo para uma macro, de 0 a 15.
    pub fn macros_do_indice(&self, indice: u8) -> Vec<Option<MacroCrua>> {
        let lidas = self.ler_todas().unwrap_or_default();
        lidas.into_iter().filter_map(|(_, c)| c.ok()).map(|c| c.macro_crua(indice)).collect()
    }

    /// `arquivo` é só o nome: nada fora da pasta das cópias é aberto.
    pub fn abrir(&self, arquivo: &str) -> Result<Conteudo, ErroCopia> {
        let caminho = Path::new(arquivo);
        let so_nome = matches!(caminho.components().collect::<Vec<_>>()[..], [Component::Normal(n)] if n == arquivo);
        if !so_nome || arquivo.contains(':') || !tem_a_extensao(caminho) || e_reservado(arquivo) {
            return Err(ErroCopia::Arquivo { mensagem: "O nome da cópia não é válido".into() });
        }
        let caminho = self.0.join(caminho);
        if !e_arquivo_comum(&caminho) {
            return Err(ErroCopia::Arquivo { mensagem: format!("{arquivo} não está mais na pasta das cópias") });
        }
        ler_copia(&caminho).map_err(|motivo| ErroCopia::Recusada { motivo })
    }
}

fn tem_a_extensao(c: &Path) -> bool {
    c.extension().is_some_and(|e| e.eq_ignore_ascii_case(EXTENSAO))
}

/// Um link levaria para fora da pasta. Um arquivo que o OneDrive ainda não baixou
/// não é um link.
fn e_arquivo_comum(c: &Path) -> bool {
    std::fs::symlink_metadata(c).is_ok_and(|m| m.is_file())
}

/// Nomes que o Windows entende como aparelhos, com qualquer extensão.
fn e_reservado(nome: &str) -> bool {
    let base = nome.split('.').next().unwrap_or_default().trim_end().to_uppercase();
    let numerado = base.strip_prefix("COM").or_else(|| base.strip_prefix("LPT"));
    ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"].contains(&base.as_str())
        || numerado.is_some_and(|n| n.chars().count() == 1 && n.chars().all(|c| c.is_ascii_digit() || "¹²³".contains(c)))
}

fn ler_copia(caminho: &Path) -> Result<Conteudo, String> {
    let arquivo = std::fs::File::open(caminho).map_err(|e| e.to_string())?;
    let mut b = vec![];
    arquivo.take(TAMANHO_MAX + 1).read_to_end(&mut b).map_err(|e| e.to_string())?;
    if b.len() as u64 > TAMANHO_MAX {
        return Err("O arquivo é grande demais para ser uma cópia".into());
    }
    interpretar(&String::from_utf8(b).map_err(|_| "O arquivo não é uma cópia do Akko Native")?)
}

#[cfg(test)]
mod testes {
    use super::super::testes::{conteudo, mudar};
    use super::*;
    use crate::originais::testes::caminho_de_teste;

    /// Apaga a pasta temporária no fim do teste.
    struct Temporaria(PathBuf);
    impl Drop for Temporaria {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn pasta() -> (PastaDeCopias, Temporaria) {
        let raiz = caminho_de_teste().parent().unwrap().to_path_buf();
        (PastaDeCopias::em(&raiz), Temporaria(raiz))
    }

    /// O arquivo de uma cópia com o conteúdo alterado e a soma refeita.
    fn refeito(f: impl FnOnce(&mut Value)) -> String {
        let mut v: Value = serde_json::from_str(&escrever(&conteudo()).unwrap()).unwrap();
        f(&mut v);
        v["crc32"] = soma(&v["conteudo"]).into();
        v.to_string()
    }

    #[test]
    fn crc_conhecido() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn vai_e_volta_com_o_que_falta() {
        let (p, t) = pasta();
        assert_eq!(p.listar().unwrap().copias, [], "sem pasta não é erro");
        assert!(!t.0.exists(), "listar não cria nada");
        let mut c = conteudo();
        mudar(&mut c, "macro3", |d| *d = Dado::Faltando("sem resposta".into()));
        let r = p.criar(&c, "2026-12-23 14h05m09").unwrap();
        assert_eq!(r.arquivo, "Akko 5087 V3 2026-12-23 14h05m09.json");
        assert!(!r.completa);
        assert_eq!(p.abrir(&r.arquivo).unwrap(), c);
        assert_eq!(p.listar().unwrap().copias, [r]);
        assert_eq!(std::fs::read_dir(&p.0).unwrap().count(), 1, "sem provisório");
    }

    #[test]
    fn nome_repetido_nao_sobrescreve() {
        let (p, _t) = pasta();
        let mut c = conteudo();
        let a = p.criar(&c, "x").unwrap();
        c.criada_em += 1;
        let b = p.criar(&c, "x").unwrap();
        assert_eq!(b.arquivo, "Akko 5087 V3 x (2).json");
        assert_eq!(p.abrir(&a.arquivo).unwrap().criada_em + 1, p.abrir(&b.arquivo).unwrap().criada_em);
        assert_eq!(p.listar().unwrap().copias, [b, a], "a mais nova primeiro");
    }

    #[test]
    fn qualquer_valor_mudado_e_percebido() {
        let texto = escrever(&conteudo()).unwrap();
        assert_eq!(interpretar(&texto), Ok(conteudo()));
        for (de, para) in [("00 00 29 00", "00 00 2A 00"), ("1.09", "1.08"), ("1798035909000", "1798035909001")] {
            assert!(texto.contains(de));
            assert!(interpretar(&texto.replacen(de, para, 1)).unwrap_err().contains("não confere"), "{de}");
        }
        for corte in [0, 1, texto.len() / 2, texto.len() - 1] {
            assert!(interpretar(&texto[..corte]).is_err(), "cortado em {corte}");
        }
    }

    #[test]
    fn reformatar_nao_estraga() {
        let v: Value = serde_json::from_str(&escrever(&conteudo()).unwrap()).unwrap();
        assert_eq!(interpretar(&format!("\u{feff}{v}")), Ok(conteudo()));
    }

    #[test]
    fn recusa_o_que_nao_entende_mesmo_com_a_soma_certa() {
        type Mudanca = fn(&mut Value);
        let casos: [(&str, Mudanca); 10] = [
            ("data da cópia", |v| v["conteudo"]["criadaEm"] = u64::MAX.into()),
            ("mais nova", |v| v["versao"] = 2.into()),
            ("não é conhecida", |v| v["versao"] = 0.into()),
            ("não é uma cópia", |v| v["formato"] = "outro".into()),
            ("outro teclado", |v| v["conteudo"]["teclado"]["id"] = 3265.into()),
            ("item desconhecido", |v| v["conteudo"]["itens"]["macro16"] = v["conteudo"]["itens"]["macro0"].clone()),
            ("bytes de macro0", |v| v["conteudo"]["itens"]["macro0"]["bytes"] = "+1 00".into()),
            ("em vez de 256", |v| v["conteudo"]["itens"]["macro0"]["bytes"] = "00 00".into()),
            ("comando 87", |v| v["conteudo"]["itens"]["luzPrincipal"] = v["conteudo"]["itens"]["luzLateral"].clone()),
            ("Conteúdo inválido", |v| v["conteudo"]["extra"] = 1.into()),
        ];
        for (motivo, f) in casos {
            let e = interpretar(&refeito(f)).unwrap_err();
            assert!(e.contains(motivo), "{motivo}: {e}");
        }
    }

    #[test]
    fn item_ausente_e_faltando_e_nao_vazio() {
        let t = refeito(|v| drop(v["conteudo"]["itens"].as_object_mut().unwrap().remove("macro5")));
        let c = interpretar(&t).unwrap();
        assert_eq!(c.resumo("x").faltando, ["macro5"]);
        assert_eq!(c.itens.len(), Item::todos().len());
    }

    #[test]
    fn arquivo_estragado_aparece_e_nao_e_tocado() {
        let (p, _t) = pasta();
        p.criar(&conteudo(), "boa").unwrap();
        std::fs::write(p.0.join("ruim.JSON"), "{").unwrap();
        std::fs::write(p.0.join("resto.novo"), "{").unwrap();
        std::fs::write(p.0.join("nota.txt"), "oi").unwrap();
        std::fs::write(p.0.join("enorme.json"), vec![b' '; TAMANHO_MAX as usize + 1]).unwrap();
        let l = p.listar().unwrap();
        assert_eq!(l.copias.len(), 1);
        assert_eq!(l.recusadas.iter().map(|r| r.arquivo.as_str()).collect::<Vec<_>>(), ["enorme.json", "ruim.JSON"]);
        assert_eq!(std::fs::read(p.0.join("ruim.JSON")).unwrap(), b"{");
        assert!(matches!(p.abrir("ruim.JSON"), Err(ErroCopia::Recusada { .. })));
    }

    #[test]
    fn so_abre_o_que_esta_na_pasta() {
        let (p, t) = pasta();
        p.criar(&conteudo(), "x").unwrap();
        std::fs::write(t.0.join("fora.json"), escrever(&conteudo()).unwrap()).unwrap();
        let fora = t.0.join("fora.json").display().to_string();
        let invalidos = ["", ".", "..", "../../fora.json", "..\\..\\fora.json", "C:fora.json", "x:y.json"];
        for nome in invalidos.into_iter().chain(["./x.json", "nao-ha.json", "x.txt", &fora]) {
            assert!(matches!(p.abrir(nome), Err(ErroCopia::Arquivo { .. })), "{nome}");
        }
    }

    #[test]
    fn nomes_de_aparelhos_nao_sao_abertos() {
        for nome in ["CON.json", "nul.json", "Aux.x.json", "com1.json", "LPT².json", "CONIN$.json", "nul .json"] {
            assert!(e_reservado(nome), "{nome}");
            let (p, _t) = pasta();
            assert!(matches!(p.abrir(nome), Err(ErroCopia::Arquivo { mensagem }) if mensagem.contains("não é válido")));
        }
        for nome in ["Akko 5087 V3 x.json", "console.json", "com.json", "com10.json", "É.json"] {
            assert!(!e_reservado(nome), "{nome}");
        }
    }

    /// O Windows só deixa criar links com o modo de desenvolvedor ou como administrador.
    #[test]
    fn link_nao_e_seguido() {
        let (p, t) = pasta();
        p.criar(&conteudo(), "x").unwrap();
        let fora = t.0.join("fora.json");
        std::fs::write(&fora, escrever(&conteudo()).unwrap()).unwrap();
        if let Err(e) = std::os::windows::fs::symlink_file(&fora, p.0.join("link.json")) {
            return eprintln!("NÃO TESTADO: {e}");
        }
        assert!(matches!(p.abrir("link.json"), Err(ErroCopia::Arquivo { .. })));
        assert_eq!(p.listar().unwrap().copias.len(), 1);
    }

    #[test]
    fn teclas_so_de_copias_que_servem() {
        let (p, _t) = pasta();
        assert!(p.teclas_do_perfil(0).is_empty());
        let mut c = conteudo();
        p.criar(&c, "a").unwrap();
        mudar(&mut c, "teclas1", |d| *d = Dado::Faltando("x".into()));
        p.criar(&c, "b").unwrap();
        std::fs::write(p.0.join("ruim.json"), "{").unwrap();
        let com = |perfil| p.teclas_do_perfil(perfil).iter().filter(|c| c.is_some()).count();
        assert_eq!((p.teclas_do_perfil(0).len(), com(0), com(1)), (2, 1, 2));
        assert_eq!(p.teclas_do_perfil(1)[0].unwrap()[3], [0, 0, 0x39, 0]);
    }

    #[test]
    fn falha_no_disco_vira_erro() {
        let (p, t) = pasta();
        std::fs::create_dir_all(&t.0).unwrap();
        std::fs::write(t.0.join("Akko Native"), "um arquivo no lugar da pasta").unwrap();
        assert!(matches!(p.criar(&conteudo(), "x"), Err(ErroCopia::Arquivo { .. })));
    }
}
