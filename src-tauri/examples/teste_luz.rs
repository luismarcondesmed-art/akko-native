//! Teste de gravação das luzes no aparelho, um passo por vez, com a pessoa
//! olhando o teclado. Só pelo cabo, com o app fechado.
//!
//!   cargo run --example teste_luz -- ler
//!   cargo run --example teste_luz -- identico  principal|lateral
//!   cargo run --example teste_luz -- brilho3   principal|lateral
//!   cargo run --example teste_luz -- voltar    principal|lateral
//!
//! Se um passo deixar a luz em um valor inesperado, `voltar <alvo> mesmo-assim`
//! regrava o original sem exigir que ela esteja como o passo anterior deixou.
//!
//! `ler` guarda os valores em docs/dados/teste-luz.txt e nunca os sobrescreve.
//! Os outros passos só gravam se o teclado estiver como esse arquivo diz.
use akko_native_lib::canal;
use akko_native_lib::protocolo::leitura::{CMD_IDENTIFICACAO, CMD_PERFIL, Identificacao};
use akko_native_lib::protocolo::luz::{AlvoLuz, Bytes, bytes, valida};
use akko_native_lib::protocolo::quadro::Quadro;
use akko_native_lib::permitidos::ID_SUPORTADO;
use akko_native_lib::relogio::RelogioReal;
use akko_native_lib::transporte::{Cabo, Transporte};
use std::rc::Rc;

const ARQUIVO: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/dados/teste-luz.txt");
const BRILHO: usize = 2;

type Falha = Box<dyn std::error::Error>;
/// 8F, 87, 88 e 84, nesta ordem.
type Leitura = [Quadro; 4];

fn main() {
    if let Err(e) = executar() {
        eprintln!("\nABORTADO: {e}\nNão siga para o próximo passo sem avisar.");
        std::process::exit(1);
    }
    println!("\nPASSO CONCLUÍDO.");
}

fn executar() -> Result<(), Falha> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mesmo_assim = args.len() == 3 && args[0] == "voltar" && args[2] == "mesmo-assim";
    if mesmo_assim {
        args.pop();
    }
    let (passo, alvo) = match args[..] {
        ["ler"] => ("ler", AlvoLuz::Principal),
        [p @ ("identico" | "brilho3" | "voltar"), "principal"] => (p, AlvoLuz::Principal),
        [p @ ("identico" | "brilho3" | "voltar"), "lateral"] => (p, AlvoLuz::Lateral),
        _ => return Err("use: ler | identico <alvo> | brilho3 <alvo> | voltar <alvo>, com alvo principal ou lateral".into()),
    };

    if app_aberto() {
        return Err("feche o Akko Native antes do teste; nada foi enviado".into());
    }
    let api = hidapi::HidApi::new()?;
    let cabos: Vec<_> = canal::listar(&api).into_iter().filter(|d| d.conhecido && !d.sem_fio).collect();
    let [cabo] = &cabos[..] else { return Err(format!("preciso de um teclado no cabo; encontrei {}", cabos.len()).into()) };
    let canal = canal::abrir(&api, cabo)?;
    if !canal.recebe_avisos() {
        println!("O canal de avisos não abriu: não dá para ver o fim da gravação na memória.");
    }
    let mut t = Cabo::novo(Box::new(canal), Rc::new(RelogioReal::novo()), Rc::new(|| false));

    let antes = ler(&mut t)?;
    mostrar("ANTES", &antes);
    if passo == "ler" {
        return guardar_ou_comparar(&antes);
    }
    let guardada = abrir_arquivo()?.ok_or("rode primeiro o passo ler")?;

    let indice = 1 + alvo as usize;
    let original = bytes(&guardada[indice]);
    let mut com_brilho_3 = original;
    com_brilho_3[BRILHO] = 3;
    let mut esperado_antes = guardada;
    let novo: Bytes = match passo {
        "identico" => original,
        "brilho3" if original[BRILHO] != 4 => return Err("este passo espera o brilho original em 4".into()),
        "brilho3" => com_brilho_3,
        // Volta tanto do brilho 3 quanto do próprio original.
        _ => {
            if mesmo_assim || bytes(&antes[indice]) == com_brilho_3 {
                esperado_antes[indice] = antes[indice];
            }
            original
        }
    };
    comparar("o teclado não está como esperado; nada foi gravado", &esperado_antes, &antes)?;
    if !valida(alvo, &novo) {
        return Err("o valor lido não está entre os que o app pode gravar; nada foi gravado".into());
    }

    // O canal exige uma identificação logo antes de cada gravação.
    identificar(&mut t)?;
    let q = alvo.quadro(&novo);
    println!("\nGRAVAR {}", hex(&q[..9]));
    t.gravar(&q).map_err(|e| format!("falha no envio, não se sabe se gravou: {e}"))?;
    let antigo = bytes(&antes[indice]);
    let relida = t.reler_apos_gravar(alvo.comando_de_leitura(), |r| antigo != novo && bytes(r) == antigo);
    println!("avisos do teclado: {:02X?}", t.avisos());
    let sem_fim = t.avisos().iter().rfind(|a| a[0] == 0x0F).is_some_and(|a| a[1] == 1);
    let depois = relida
        .map_err(Falha::from)
        .and_then(|_| ler(&mut t))
        .map_err(|e| format!("a gravação FOI ENVIADA, mas não deu para conferir: {e}"))?;
    mostrar("DEPOIS", &depois);
    if sem_fim {
        return Err("a gravação foi enviada e o teclado não avisou que terminou de guardá-la".into());
    }
    let mut esperado = guardada;
    esperado[indice][1..8].copy_from_slice(&novo);
    comparar("o resultado não é o esperado", &esperado, &depois)
}

/// O plugin de instância única mantém este mutex enquanto o app está aberto.
fn app_aberto() -> bool {
    use windows_sys::Win32::{Foundation::CloseHandle, System::Threading::OpenMutexW};
    const SYNCHRONIZE: u32 = 0x0010_0000;
    let nome: Vec<u16> = "com.akkonative.app-sim\0".encode_utf16().collect();
    // SAFETY: `nome` termina em zero e vive até o fim da chamada.
    let h = unsafe { OpenMutexW(SYNCHRONIZE, 0, nome.as_ptr()) };
    if h.is_null() {
        return false;
    }
    // SAFETY: `h` é válido e não é usado depois.
    unsafe { CloseHandle(h) };
    true
}

fn identificar(t: &mut Cabo) -> Result<Quadro, Falha> {
    let q = t.consultar(CMD_IDENTIFICACAO)?;
    let i = Identificacao::ler(&q);
    if i.id != ID_SUPORTADO || i.bootloader {
        return Err(format!("não é o 5087 V3 pronto para uso: {i:?}").into());
    }
    Ok(q)
}

fn ler(t: &mut Cabo) -> Result<Leitura, Falha> {
    Ok([
        identificar(t)?,
        t.consultar(AlvoLuz::Principal.comando_de_leitura())?,
        t.consultar(AlvoLuz::Lateral.comando_de_leitura())?,
        t.consultar(CMD_PERFIL)?,
    ])
}

fn comparar(contexto: &str, esperado: &Leitura, lido: &Leitura) -> Result<(), Falha> {
    let diferentes: Vec<_> = esperado
        .iter()
        .zip(lido)
        .filter(|(e, l)| e != l)
        .map(|(e, l)| format!("\n  esperado {}\n  lido     {}", hex(&e[..16]), hex(&l[..16])))
        .collect();
    if diferentes.is_empty() { Ok(()) } else { Err(format!("{contexto}:{}", diferentes.concat()).into()) }
}

fn guardar_ou_comparar(lida: &Leitura) -> Result<(), Falha> {
    if let Some(guardada) = abrir_arquivo()? {
        println!("\nJá havia valores guardados em {ARQUIVO}; não foram alterados.");
        return comparar("o teclado mudou desde então", &guardada, lida);
    }
    let texto: String = lida.iter().map(|q| hex(q) + "\n").collect();
    std::fs::File::create_new(ARQUIVO).and_then(|mut f| std::io::Write::write_all(&mut f, texto.as_bytes()))?;
    println!("\nGuardado em {ARQUIVO}");
    Ok(())
}

fn abrir_arquivo() -> Result<Option<Leitura>, Falha> {
    let texto = match std::fs::read_to_string(ARQUIVO) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    let mut linhas = vec![];
    for l in texto.lines() {
        let b = l.split_whitespace().map(|x| u8::from_str_radix(x, 16)).collect::<Result<Vec<_>, _>>()?;
        linhas.push(Quadro::try_from(b).map_err(|_| "teste-luz.txt está incompleto")?);
    }
    let l: Leitura = linhas.try_into().map_err(|_| "teste-luz.txt está incompleto")?;
    if [l[0][0], l[1][0], l[2][0], l[3][0]] != [0x8F, 0x87, 0x88, 0x84] {
        return Err("teste-luz.txt não tem as leituras 8F, 87, 88 e 84".into());
    }
    Ok(Some(l))
}

fn mostrar(titulo: &str, l: &Leitura) {
    println!("\n{titulo}");
    for q in l {
        println!("  {}", hex(&q[..16]));
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02X}")).collect::<Vec<_>>().join(" ")
}
