//! Teste dos tempos de sono no aparelho, um passo por vez. Só pelo cabo e com o
//! app fechado.
//!
//!   cargo run --example teste_sono -- ler
//!   cargo run --example teste_sono -- identico
//!   cargo run --example teste_sono -- mudar
//!   cargo run --example teste_sono -- voltar
//!
//! `ler` só lê: guarda a resposta em docs/dados/teste-sono.txt e nunca a
//! sobrescreve. `identico` grava os tempos que já estão lá e `mudar` acrescenta 1
//! minuto ao sono leve do 2,4 GHz; os dois só gravam se o teclado estiver como o
//! arquivo diz. `voltar` grava os tempos guardados, mesmo que o teclado informe
//! agora algo desconhecido ou não responda às leituras: só exige o modelo certo. As
//! duas luzes e o perfil também são lidos antes e depois: nada pode mudar neles.
//! Cada passo grava no máximo uma vez.
use akko_native_lib::canal;
use akko_native_lib::permitidos::ID_SUPORTADO;
use akko_native_lib::protocolo::leitura::{
    CMD_IDENTIFICACAO, CMD_LUZ_LATERAL, CMD_LUZ_PRINCIPAL, CMD_PERFIL, CMD_SONO, Identificacao, Sono, sono,
};
use akko_native_lib::protocolo::quadro::Quadro;
use akko_native_lib::protocolo::sono::{self as tempos, MudancaSono, Tempos};
use akko_native_lib::relogio::RelogioReal;
use akko_native_lib::transporte::{Cabo, Transporte};
use std::rc::Rc;

const ARQUIVO: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/dados/teste-sono.txt");
const MINUTO: u16 = 60;

type Falha = Box<dyn std::error::Error>;

struct Leitura {
    sono: Quadro,
    /// `None` se a resposta traz algo desconhecido.
    tempos: Option<Tempos>,
    /// As duas luzes e o perfil.
    resto: [Quadro; 3],
}

fn main() {
    if let Err(e) = executar() {
        eprintln!("\nABORTADO: {e}\nNão siga para o próximo passo sem avisar.");
        std::process::exit(1);
    }
    println!("\nPASSO CONCLUÍDO.");
}

fn executar() -> Result<(), Falha> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let passo = match &args[..] {
        [p] if ["ler", "identico", "mudar", "voltar"].contains(&p.as_str()) => p.as_str(),
        _ => return Err("use: ler | identico | mudar | voltar".into()),
    };
    if app_aberto() {
        return Err("feche o Akko Native antes do teste; nada foi enviado".into());
    }
    let api = hidapi::HidApi::new()?;
    let cabos: Vec<_> = canal::listar(&api).into_iter().filter(|d| d.conhecido && !d.sem_fio).collect();
    let [cabo] = &cabos[..] else { return Err(format!("preciso de um teclado no cabo; encontrei {}", cabos.len()).into()) };
    let mut t = Cabo::novo(Box::new(canal::abrir(&api, cabo)?), Rc::new(RelogioReal::novo()), Rc::new(|| false));

    let antes = match ler(&mut t) {
        Ok(l) => Some(l),
        // Tempos zerados são iguais ao pedido e contam como falta de resposta. É
        // justamente quando voltar faz falta.
        Err(e) if passo == "voltar" => {
            println!("\nATENÇÃO: a leitura falhou: {e}");
            None
        }
        Err(e) => return Err(e),
    };
    if let Some(l) = &antes {
        println!("perfil ativo: {}\nlido: {}\n{:?}", l.resto[2][1] + 1, hex(&l.sono[..16]), sono(&l.sono));
        if passo != "voltar" && l.tempos.is_none() {
            return Err(format!("resposta desconhecida; nada foi gravado: {}", hex(&l.sono)).into());
        }
    }
    let tempos_antes = antes.as_ref().and_then(|l| l.tempos);
    let guardados = abrir_arquivo()?;
    if let ("ler", Some(antes)) = (passo, &antes) {
        match guardados {
            Some(g) if Some(g) == antes.tempos => println!("\nIgual ao já guardado em {ARQUIVO}."),
            Some(g) => return Err(format!("o teclado mudou desde {ARQUIVO}, que diz {:?}", Sono::de(&g)).into()),
            None => {
                let texto = hex(&antes.sono) + "\n";
                std::fs::File::create_new(ARQUIVO)
                    .and_then(|mut f| std::io::Write::write_all(&mut f, texto.as_bytes()))?;
                println!("\nGuardado em {ARQUIVO}");
            }
        }
        return Ok(());
    }
    let guardados = guardados.ok_or("rode primeiro o passo ler")?;
    if passo != "voltar" && tempos_antes != Some(guardados) {
        return Err("o teclado não está como no passo ler; nada foi gravado".into());
    }
    if passo == "voltar" && tempos_antes == Some(guardados) {
        println!("\nOs tempos já são os guardados; nada foi gravado.");
        return Ok(());
    }
    let novo = if passo == "mudar" {
        let leve = Sono::de(&guardados).radio_leve;
        let radio_leve = Some((leve / MINUTO + 1) * MINUTO);
        tempos::aplicar(&guardados, &MudancaSono { radio_leve, ..Default::default() })?
    } else {
        guardados
    };

    let q = tempos::quadro(&novo).ok_or("tempo fora da faixa; nada foi gravado")?;
    // O canal exige uma identificação logo antes de cada gravação.
    identificar(&mut t)?;
    println!("\nGRAVAR {}", hex(&q[..16]));
    t.gravar(&q).map_err(|e| format!("falha no envio, não se sabe se gravou: {e}"))?;
    let enviada = |e: Falha| format!("a gravação FOI ENVIADA, mas não deu para conferir: {e}");
    t.reler_apos_gravar(CMD_SONO, |r| tempos::tempos(r) != Some(novo)).map_err(|e| enviada(e.into()))?;
    println!("avisos do teclado: {:02X?}", t.avisos());
    let sem_fim = t.avisos().iter().rfind(|a| a[0] == 0x0F).is_some_and(|a| a[1] == 1);
    let depois = ler(&mut t).map_err(enviada)?;
    println!("lido: {}\n{:?}", hex(&depois.sono[..16]), sono(&depois.sono));
    if depois.tempos != Some(novo) {
        return Err(format!("a gravação foi enviada, e o esperado era {:?}", Sono::de(&novo)).into());
    }
    if antes.is_some_and(|l| l.resto != depois.resto) {
        return Err("a gravação foi enviada, e uma das luzes ou o perfil mudou".into());
    }
    if sem_fim {
        return Err("a gravação foi enviada e o teclado não avisou que terminou de guardá-la".into());
    }
    Ok(())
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

fn identificar(t: &mut Cabo) -> Result<(), Falha> {
    let i = Identificacao::ler(&t.consultar(CMD_IDENTIFICACAO)?);
    if i.id != ID_SUPORTADO || i.bootloader {
        return Err(format!("não é o 5087 V3 pronto para uso: {i:?}").into());
    }
    Ok(())
}

fn ler(t: &mut Cabo) -> Result<Leitura, Falha> {
    identificar(t)?;
    let sono = t.consultar(CMD_SONO)?;
    let resto = [t.consultar(CMD_LUZ_PRINCIPAL)?, t.consultar(CMD_LUZ_LATERAL)?, t.consultar(CMD_PERFIL)?];
    if t.consultar(CMD_SONO)? != sono {
        return Err("duas leituras do sono discordam".into());
    }
    Ok(Leitura { sono, tempos: tempos::tempos(&sono), resto })
}

fn abrir_arquivo() -> Result<Option<Tempos>, Falha> {
    let texto = match std::fs::read_to_string(ARQUIVO) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    let b = texto.split_whitespace().map(|x| u8::from_str_radix(x, 16)).collect::<Result<Vec<_>, _>>()?;
    let q: Quadro = b.try_into().map_err(|_| "teste-sono.txt está incompleto")?;
    Ok(Some(tempos::tempos(&q).ok_or("teste-sono.txt não traz tempos válidos")?))
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02X}")).collect::<Vec<_>>().join(" ")
}
