//! Troca só os arquivos que mudaram, com volta atrás se algo falhar.
use crate::arquivos::{ASSINATURA, CHAVE, LISTA, Lista};
use std::fs;
use std::path::{Path, PathBuf};

const VELHO: &str = "velho";

/// Confere tudo de novo: a pasta baixada é de quem usa o computador, e qualquer programa
/// dessa pessoa escreve nela. Daqui só sai o que a assinatura cobre.
pub fn trocar(baixada: &Path, app: &Path, chave: &str) -> Result<Lista, String> {
    let ler = |p: PathBuf| fs::read(&p).map_err(|e| format!("{}: {e}", p.display()));
    let texto = ler(baixada.join(LISTA))?;
    let assinatura = ler(baixada.join(ASSINATURA))?;
    let nova = Lista::conferida(&texto, &String::from_utf8_lossy(&assinatura), chave)?;
    let antiga = Lista::da_pasta(app)?;
    if nova.versao <= antiga.versao {
        return Err(format!("a versão {} não é mais nova que a {}", nova.versao, antiga.versao));
    }
    let mut novos = vec![];
    for a in nova.a_trocar(app) {
        let conteudo = ler(baixada.join(&a.caminho))?;
        if !a.confere(&conteudo) {
            return Err(format!("{} não é o arquivo publicado", a.caminho));
        }
        novos.push((app.join(&a.caminho), conteudo));
    }
    // Por último: é ela que diz qual versão está instalada.
    novos.push((app.join(ASSINATURA), assinatura));
    novos.push((app.join(LISTA), texto));

    let mut feitos = vec![];
    let resultado = por_no_lugar(&novos, &nova.a_apagar(&antiga).iter().map(|p| app.join(p)).collect::<Vec<_>>(), &mut feitos);
    if let Err(e) = resultado {
        desfazer(feitos);
        limpar(app);
        return Err(e);
    }
    limpar(app);
    Ok(nova)
}

/// O que já foi trocado: o lugar e, se havia um arquivo, para onde ele foi.
type Feito = (PathBuf, Option<PathBuf>);

fn por_no_lugar(novos: &[(PathBuf, Vec<u8>)], apagar: &[PathBuf], feitos: &mut Vec<Feito>) -> Result<(), String> {
    let erro = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    // Gravar é o que demora e falha por falta de espaço: antes de tirar qualquer um do lugar.
    for (destino, conteudo) in novos {
        if let Some(pasta) = destino.parent() {
            fs::create_dir_all(pasta).map_err(|e| erro(destino, e))?;
        }
        fs::write(com_final(destino, "novo"), conteudo).map_err(|e| erro(destino, e))?;
    }
    for (destino, _) in novos {
        feitos.push((destino.clone(), guardar(destino).map_err(|e| erro(destino, e))?));
        fs::rename(com_final(destino, "novo"), destino).map_err(|e| erro(destino, e))?;
    }
    for p in apagar {
        feitos.push((p.clone(), guardar(p).map_err(|e| erro(p, e))?));
    }
    Ok(())
}

/// O Windows deixa mudar o nome de um programa em uso, mas não apagá-lo.
fn guardar(p: &Path) -> std::io::Result<Option<PathBuf>> {
    if !p.exists() {
        return Ok(None);
    }
    let velho = (0..).map(|n| com_final(p, &format!("{n}.{VELHO}"))).find(|v| !v.exists()).expect("sem fim");
    fs::rename(p, &velho)?;
    Ok(Some(velho))
}

fn desfazer(feitos: Vec<Feito>) {
    for (lugar, velho) in feitos.into_iter().rev() {
        let _ = fs::remove_file(&lugar);
        if let Some(v) = velho {
            let _ = fs::rename(v, lugar);
        }
    }
}

fn com_final(p: &Path, fim: &str) -> PathBuf {
    let mut nome = p.as_os_str().to_owned();
    nome.push(".");
    nome.push(fim);
    nome.into()
}

/// As sobras. A de um programa ainda aberto fica para a próxima vez.
pub fn limpar(pasta: &Path) {
    let Ok(itens) = fs::read_dir(pasta) else { return };
    for i in itens.flatten() {
        let p = i.path();
        match i.file_type() {
            Ok(t) if t.is_dir() => limpar(&p),
            Ok(_) if p.extension().is_some_and(|e| e == VELHO || e == "novo") => {
                let _ = fs::remove_file(p);
            }
            _ => {}
        }
    }
}

/// `trocar`, com o app fechado e o serviço parado.
pub fn atualizar(baixada: &Path, processo: u32) -> Result<(), String> {
    let app = crate::pasta_do_programa().map_err(|e| e.to_string())?;
    esperar_fechar(processo);
    crate::servico::parar();
    let r = trocar(baixada, &app, CHAVE);
    if let Err(e) = crate::servico::instalar() {
        crate::servico::anotar(&format!("o serviço não voltou depois da atualização (erro {e})"));
    }
    let nova = r.inspect_err(|e| crate::servico::anotar(&format!("atualização desfeita: {e}")))?;
    crate::servico::anotar(&format!("app atualizado para {}", nova.versao));
    registrar_versao(&nova.versao.to_string());
    Ok(())
}

fn esperar_fechar(processo: u32) {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};
    // SAFETY: o processo é fechado logo depois da espera. Nulo: já terminou.
    unsafe {
        let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, processo);
        if !h.is_null() {
            WaitForSingleObject(h, 30_000);
            CloseHandle(h);
        }
    }
}

/// A que aparece em Aplicativos instalados.
fn registrar_versao(versao: &str) {
    use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, REG_SZ, RegSetKeyValueW};
    let chave = crate::utf16(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Akko Native");
    let (nome, valor) = (crate::utf16("DisplayVersion"), crate::utf16(versao));
    // SAFETY: textos terminados em zero, e o tamanho é o de `valor` em bytes.
    unsafe { RegSetKeyValueW(HKEY_LOCAL_MACHINE, chave.as_ptr(), nome.as_ptr(), REG_SZ, valor.as_ptr().cast(), valor.len() as u32 * 2) };
}

#[cfg(test)]
mod testes {
    use super::*;

    const LISTA_ASSINADA: &[u8] = include_bytes!("../testes/arquivos.json");
    const DELA: &str = include_str!("../testes/arquivos.json.sig");
    /// Descartável: a parte secreta foi apagada.
    const CHAVE_DE_TESTE: &str = include_str!("../testes/chave.pub");

    /// O app na 1.0.0 e a 2.0.0 baixada, só com o que mudou.
    fn cena(nome: &str) -> (PathBuf, PathBuf) {
        let raiz = std::env::temp_dir().join(format!("akko-troca-{}-{nome}", std::process::id()));
        let _ = fs::remove_dir_all(&raiz);
        let (app, baixada) = (raiz.join("app"), raiz.join("baixada"));
        let por = |p: PathBuf, c: &[u8]| {
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, c).unwrap();
        };
        por(app.join("app.exe"), b"programa");
        por(app.join("interface/app.js"), b"tela velha");
        por(app.join("interface/sobra.js"), b"sobra");
        let a = |c: &str| format!(r#"{{"caminho":"{c}","sha256":"","tamanho":0,"baixar":0}}"#);
        let antiga = format!(r#"{{"versao":"1.0.0","arquivos":[{},{},{}]}}"#, a("app.exe"), a("interface/app.js"), a("interface/sobra.js"));
        por(app.join(LISTA), antiga.as_bytes());
        por(baixada.join("interface/app.js"), b"tela nova");
        por(baixada.join("interface/outro/novo.js"), b"arquivo novo");
        por(baixada.join(LISTA), LISTA_ASSINADA);
        por(baixada.join(ASSINATURA), DELA.as_bytes());
        (app, baixada)
    }

    fn todos(pasta: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        let mut v = vec![];
        for i in fs::read_dir(pasta).unwrap().flatten() {
            if i.path().is_dir() { v.extend(todos(&i.path())) } else { v.push((i.path(), fs::read(i.path()).unwrap())) }
        }
        v.sort();
        v
    }

    #[test]
    fn troca_so_o_que_mudou() {
        let (app, baixada) = cena("certa");
        // A data diz se ele foi regravado.
        let quando = fs::metadata(app.join("app.exe")).unwrap().modified().unwrap();
        let nova = trocar(&baixada, &app, CHAVE_DE_TESTE).unwrap();
        assert_eq!(nova.versao.to_string(), "2.0.0");
        assert_eq!(fs::read(app.join("interface/app.js")).unwrap(), b"tela nova");
        assert_eq!(fs::read(app.join("interface/outro/novo.js")).unwrap(), b"arquivo novo");
        assert_eq!(fs::metadata(app.join("app.exe")).unwrap().modified().unwrap(), quando);
        assert!(!app.join("interface/sobra.js").exists());
        assert_eq!(todos(&app).len(), 5, "sem sobras: {:?}", todos(&app));
        assert_eq!(Lista::da_pasta(&app).unwrap(), nova);
        assert!(trocar(&baixada, &app, CHAVE_DE_TESTE).unwrap_err().contains("não é mais nova"));
    }

    #[test]
    fn recusa_o_que_nao_foi_publicado_sem_tocar_no_app() {
        type Estragar = fn(&Path);
        let casos: [(&str, Estragar); 4] = [
            ("arquivo", |b| fs::write(b.join("interface/app.js"), "tela ruim").unwrap()),
            ("falta", |b| fs::remove_file(b.join("interface/outro/novo.js")).unwrap()),
            ("lista", |b| {
                let t = String::from_utf8(LISTA_ASSINADA.to_vec()).unwrap().replace("2.0.0", "9.0.0");
                fs::write(b.join(LISTA), t).unwrap();
            }),
            ("assinatura", |b| fs::write(b.join(ASSINATURA), "x").unwrap()),
        ];
        for (nome, estragar) in casos {
            let (app, baixada) = cena(nome);
            let antes = todos(&app);
            estragar(&baixada);
            assert!(trocar(&baixada, &app, CHAVE_DE_TESTE).is_err(), "{nome}");
            assert_eq!(todos(&app), antes, "{nome}");
        }
        let (app, baixada) = cena("chave");
        assert!(trocar(&baixada, &app, CHAVE).is_err(), "de outra chave");
    }

    #[test]
    fn se_um_arquivo_nao_sai_do_lugar_volta_tudo() {
        use std::os::windows::fs::OpenOptionsExt;
        let (app, baixada) = cena("preso");
        let antes = todos(&app);
        // Aberto sem deixar ninguém mexer, e é o último a sair.
        let preso = fs::OpenOptions::new().read(true).share_mode(1).open(app.join("interface/sobra.js")).unwrap();
        assert!(trocar(&baixada, &app, CHAVE_DE_TESTE).is_err());
        drop(preso);
        assert_eq!(todos(&app), antes);
    }
}
