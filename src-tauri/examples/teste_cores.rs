//! Teste das cores por tecla no aparelho (F19), pelo cabo ou pelo receptor.
//!
//!   cargo run --example teste_cores -- ler
//!   cargo run --example teste_cores -- testar
//!
//! Com o app fechado. Se o cabo estiver ligado, usa o cabo e nem abre o receptor. `ler`
//! só lê. `testar` guarda os cinco padrões e a luz em docs/dados/teste-cores-<momento>.txt,
//! muda duas teclas do padrão 5, acende esse padrão, e volta a luz e as cores ao que
//! eram, conferindo cada passo. Os outros padrões não podem mudar.
//!
//! Na primeira divergência para e diz o que pode ter ficado alterado.
use akko_native_lib::barramento::{Barramento, BarramentoHid};
use akko_native_lib::canal;
use akko_native_lib::copia::Item;
use akko_native_lib::permitidos::modelo_certo;
use akko_native_lib::protocolo::cores::{self, Cores};
use akko_native_lib::protocolo::leitura::{CMD_IDENTIFICACAO, CMD_LUZ_PRINCIPAL};
use akko_native_lib::protocolo::luz::{self, AlvoLuz, Bytes};
use akko_native_lib::protocolo::quadro::Quadro;
use akko_native_lib::relogio::RelogioReal;
use akko_native_lib::transporte::{Cabo, EnvioParado, Receptor, Transporte};
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime};

const PADRAO: u8 = 4;
const TECLAS: [(u8, &str); 2] = [(0, "#0A64FF"), (90, "#FFFFFF")];

type Falha = Box<dyn std::error::Error>;

enum Ligacao {
    Cabo(Cabo),
    Receptor(Receptor),
}

impl Ligacao {
    fn t(&mut self) -> &mut dyn Transporte {
        match self {
            Self::Cabo(t) => t,
            Self::Receptor(t) => t,
        }
    }

    fn conferir_modelo(&mut self) -> Result<(), Falha> {
        if modelo_certo(&self.t().consultar(CMD_IDENTIFICACAO)?) { Ok(()) } else { Err("não é o 5087 V3 pronto para uso".into()) }
    }

    fn ler_cores(&mut self, padrao: u8) -> Result<Cores, Falha> {
        let mut b = vec![];
        for pedido in Item::Cores(padrao).paginas() {
            b.extend(self.t().ler_pagina(&pedido)?);
        }
        Ok(b.try_into().map_err(|_| "tamanho errado")?)
    }

    fn ler_luz(&mut self) -> Result<Bytes, Falha> {
        Ok(luz::bytes(&self.t().consultar(CMD_LUZ_PRINCIPAL)?))
    }

    fn gravar_cores(&mut self, c: &Cores) -> Result<(), EnvioParado> {
        match self {
            Self::Cabo(t) => t.gravar_cores(PADRAO, c),
            Self::Receptor(t) => t.gravar_cores(PADRAO, c),
        }
    }

    fn gravar(&mut self, q: &Quadro) -> Result<(), EnvioParado> {
        match self {
            Self::Cabo(t) => t.gravar(q).map_err(EnvioParado::de),
            Self::Receptor(t) => t.gravar(q),
        }
    }
}

fn main() {
    if let Err(e) = executar() {
        eprintln!("\nPAROU: {e}\nNão rode de novo sem avisar.");
        std::process::exit(1);
    }
}

fn executar() -> Result<(), Falha> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let testar = match &args[..] {
        [p] if p == "ler" => false,
        [p] if p == "testar" => true,
        _ => return Err("use: ler | testar; nada foi enviado".into()),
    };
    if app_aberto() {
        return Err("feche o Akko Native antes do teste; nada foi enviado".into());
    }
    let mut t = ligar()?;
    t.conferir_modelo()?;
    let luz_antes = t.ler_luz()?;
    println!("luz: {}", hex(&luz_antes));
    let mut padroes = vec![];
    for p in 0..cores::PADROES {
        let inicio = Instant::now();
        let c = t.ler_cores(p)?;
        println!("padrão {}: {} … lido em {:?}", p + 1, hex(&c[..18]), inicio.elapsed());
        padroes.push(c);
    }
    if !testar {
        println!("\nSó leitura: nada foi gravado.");
        return Ok(());
    }
    if !luz::valida(AlvoLuz::Principal, &luz_antes) {
        return Err("a luz tem um valor que o app não conhece; nada foi gravado".into());
    }
    let momento = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH)?.as_secs();
    let arquivo = format!("{}/../docs/dados/teste-cores-{momento}.txt", env!("CARGO_MANIFEST_DIR"));
    let texto: String = std::iter::once(hex(&luz_antes)).chain(padroes.iter().map(|c| hex(c))).map(|l| l + "\n").collect();
    std::fs::File::create_new(&arquivo).and_then(|mut f| std::io::Write::write_all(&mut f, texto.as_bytes()))?;
    println!("Valores de antes guardados em {arquivo}\n");
    rodar(&mut t, &luz_antes, &padroes).map_err(|e| format!("{e}\nPODE TER FICADO ALTERADO: a luz ou o padrão 5. Os valores de antes estão em {arquivo}."))?;
    println!("\nTUDO CONFERIDO, e o teclado está como antes.");
    Ok(())
}

fn rodar(t: &mut Ligacao, luz_antes: &Bytes, padroes: &[Cores]) -> Result<(), Falha> {
    let antes = padroes[PADRAO as usize];
    let mut pintado = antes;
    for (i, cor) in TECLAS {
        cores::pintar(&mut pintado, i, cor)?;
    }
    por_cores(t, "duas teclas pintadas", &pintado)?;
    let acesa = [13, luz_antes[1], luz_antes[2], PADRAO << 4, 0, 0xC8, 0xC8];
    por_luz(t, "luz no padrão 5", &acesa)?;
    std::thread::sleep(Duration::from_secs(2));
    por_luz(t, "luz de antes", luz_antes)?;
    por_cores(t, "cores de antes", &antes)?;
    for (p, c) in (0..).zip(padroes) {
        if t.ler_cores(p)? != *c {
            return Err(format!("o padrão {} não está como no começo", p + 1).into());
        }
    }
    println!("  os cinco padrões estão como no começo");
    Ok(())
}

fn por_cores(t: &mut Ligacao, nome: &str, c: &Cores) -> Result<(), Falha> {
    t.conferir_modelo()?;
    let inicio = Instant::now();
    t.gravar_cores(c).map_err(|e| format!("{nome}: {e:?}"))?;
    let envio = inicio.elapsed();
    let mut lidas = t.ler_cores(PADRAO)?;
    let mut leituras = 1;
    while lidas != *c && leituras < 4 {
        std::thread::sleep(Duration::from_millis(400));
        lidas = t.ler_cores(PADRAO)?;
        leituras += 1;
    }
    if lidas != *c {
        let outras: Vec<_> = (0..128).filter(|i| lidas[i * 3..i * 3 + 3] != c[i * 3..i * 3 + 3]).collect();
        return Err(format!("{nome}: a releitura difere nos índices {outras:?}").into());
    }
    println!("  {nome}: conferido (envio {envio:?}, tudo {:?}, {leituras} leitura(s))", inicio.elapsed());
    std::thread::sleep(Duration::from_secs(1));
    Ok(())
}

fn por_luz(t: &mut Ligacao, nome: &str, b: &Bytes) -> Result<(), Falha> {
    t.conferir_modelo()?;
    t.gravar(&AlvoLuz::Principal.quadro(b)).map_err(|e| format!("{nome}: {e:?}"))?;
    let lida = t.ler_luz()?;
    if !luz::equivalentes(AlvoLuz::Principal, &lida, b) {
        return Err(format!("{nome}: a releitura trouxe {}", hex(&lida)).into());
    }
    println!("  {nome}: conferido");
    std::thread::sleep(Duration::from_secs(1));
    Ok(())
}

fn ligar() -> Result<Ligacao, Falha> {
    let api = hidapi::HidApi::new()?;
    let vigia = BarramentoHid::default().vigia_do_cabo();
    let conhecidos: Vec<_> = canal::listar(&api).into_iter().filter(|d| d.conhecido).collect();
    let (receptores, cabos): (Vec<_>, Vec<_>) = conhecidos.into_iter().partition(|d| d.sem_fio);
    let relogio = Rc::new(RelogioReal::novo());
    match (&cabos[..], &receptores[..]) {
        ([cabo], _) => {
            println!("Pelo cabo.");
            Ok(Ligacao::Cabo(Cabo::novo(Box::new(canal::abrir(&api, cabo)?), relogio, Rc::new(|| false))))
        }
        ([], _) if !vigia().is_empty() => Err("o cabo está ligado, mas o teclado não abriu por ele; nada foi enviado".into()),
        ([], [receptor]) => {
            println!("Pelo receptor.");
            // Consultado antes de cada envio: com o cabo ligado, nada mais vai ao receptor.
            let interromper = Rc::new(move || !vigia().is_empty());
            Ok(Ligacao::Receptor(Receptor::novo(Box::new(canal::abrir(&api, receptor)?), relogio, interromper)))
        }
        _ => Err(format!(
            "preciso de um teclado no cabo ou de um receptor; encontrei {} e {}; nada foi enviado",
            cabos.len(),
            receptores.len()
        )
        .into()),
    }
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

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02X}")).collect::<Vec<_>>().join(" ")
}
