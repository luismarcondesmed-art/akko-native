//! Teste da troca de perfil no aparelho, um passo por vez, com a pessoa olhando
//! o teclado. Só pelo cabo, com o app fechado.
//!
//!   cargo run --example teste_perfil -- ler
//!   cargo run --example teste_perfil -- identico
//!   cargo run --example teste_perfil -- ir 2
//!   cargo run --example teste_perfil -- voltar
//!
//! `ler` guarda os valores em docs/dados/teste-perfil.txt e nunca os
//! sobrescreve. `identico` e `ir` só gravam se o teclado estiver como esse
//! arquivo diz. `voltar` só exige o modelo certo: mostra o que estiver
//! diferente e volta ao perfil guardado assim mesmo. Se nem ele funcionar,
//! Fn+F9 a F12 trocam de perfil no próprio teclado.
use akko_native_lib::canal::{self, Canal, CanalHid, Erro, Evento};
use akko_native_lib::permitidos::ID_SUPORTADO;
use akko_native_lib::protocolo::leitura::{
    CMD_IDENTIFICACAO, CMD_LUZ_LATERAL, CMD_LUZ_PRINCIPAL, CMD_PERFIL, Identificacao,
};
use akko_native_lib::protocolo::perfil;
use akko_native_lib::protocolo::quadro::{Checksum, Quadro, montar};
use akko_native_lib::relogio::RelogioReal;
use akko_native_lib::transporte::{Cabo, Transporte};
use std::rc::Rc;
use std::time::Duration;

const ARQUIVO: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/dados/teste-perfil.txt");
const CMD_TECLAS: u8 = 0x8A;
const PAGINAS: usize = 8;
const PERFIL: usize = 1;
const NOMES: [&str; 4] = ["modelo", "perfil", "luz principal", "luz lateral"];

type Falha = Box<dyn std::error::Error>;
/// 8F, 84, 87, 88 e as 8 páginas de teclas do perfil 1, nesta ordem.
type Leitura = [Quadro; NOMES.len() + PAGINAS];

/// O `Cabo` fica com o canal; as páginas de teclas, sem eco, são lidas direto.
struct Dividido(Rc<CanalHid>);

impl Canal for Dividido {
    fn enviar(&self, q: &Quadro) -> Result<(), Erro> {
        self.0.enviar(q)
    }
    fn ler(&self) -> Result<Quadro, Erro> {
        self.0.ler()
    }
    fn eventos(&self) -> Vec<Evento> {
        self.0.eventos()
    }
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
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let (passo, destino) = match args[..] {
        [p @ ("ler" | "identico" | "voltar")] => (p, None),
        ["ir", n @ ("1" | "2" | "3" | "4")] => ("ir", Some(n.parse::<u8>()? - 1)),
        _ => return Err("use: ler | identico | ir <1 a 4> | voltar".into()),
    };
    if app_aberto() {
        return Err("feche o Akko Native antes do teste; nada foi enviado".into());
    }
    let api = hidapi::HidApi::new()?;
    let cabos: Vec<_> = canal::listar(&api).into_iter().filter(|d| d.conhecido && !d.sem_fio).collect();
    let [cabo] = &cabos[..] else { return Err(format!("preciso de um teclado no cabo; encontrei {}", cabos.len()).into()) };
    let canal = Rc::new(canal::abrir(&api, cabo)?);
    if !canal.recebe_avisos() {
        println!("O canal de avisos não abriu: não dá para ver os avisos do teclado.");
    }
    let mut t = Cabo::novo(Box::new(Dividido(canal.clone())), Rc::new(RelogioReal::novo()), Rc::new(|| false));

    let antes = ler(&mut t, &canal)?;
    mostrar("ANTES", &antes);
    if passo == "ler" {
        return guardar_ou_comparar(&antes);
    }
    let guardada = abrir_arquivo()?.ok_or("rode primeiro o passo ler")?;
    let original = guardada[PERFIL][1];
    // Uma resposta vazia parece o perfil 1: qualquer outro número vale mais.
    let atual = antes[PERFIL][1].max(t.consultar(CMD_PERFIL)?[1]);
    let novo = destino.unwrap_or(original);

    let como_esperado = comparar("o teclado não está como no passo ler", &guardada, &antes);
    if passo == "voltar" {
        if let Err(e) = como_esperado {
            println!("\n{e}");
        }
    } else {
        como_esperado.map_err(|e| format!("{e}\nNada foi gravado."))?;
        if atual != original {
            return Err(format!("duas leituras do perfil discordam ({} e {}); nada foi gravado", original + 1, atual + 1).into());
        }
    }
    if passo == "ir" && novo == atual {
        return Err("o teclado já está nesse perfil; escolha outro. Nada foi gravado".into());
    }

    if passo == "voltar" && novo == atual {
        println!("\nO teclado já está no perfil {}; nada foi gravado.", original + 1);
        return comparar("o teclado não está como no começo", &guardada, &antes);
    }
    // O canal exige uma identificação logo antes de cada gravação.
    identificar(&mut t)?;
    let q = perfil::quadro(novo).ok_or("perfil guardado fora da faixa; nada foi gravado")?;
    println!("\nGRAVAR {}  (perfil {})", hex(&q[..8]), novo + 1);
    t.gravar(&q).map_err(|e| format!("falha no envio, não se sabe se gravou: {e}"))?;
    let relido = t.reler_apos_gravar(CMD_PERFIL, |r| atual != novo && r[1] == atual);
    println!("avisos do teclado: {:02X?}", t.avisos());
    let sem_fim = t.avisos().iter().rfind(|a| a[0] == 0x0F).is_some_and(|a| a[1] == 1);
    let enviada = |e: Falha| format!("a gravação FOI ENVIADA, mas não deu para conferir: {e}");
    let relido = relido.map_err(|e| enviada(e.into()))?;
    let depois = ler(&mut t, &canal).map_err(enviada)?;
    mostrar("DEPOIS", &depois);

    if sem_fim {
        return Err("a gravação foi enviada e o teclado não avisou que terminou de guardá-la".into());
    }
    // Duas leituras: "perfil 1" é igual ao pedido, e uma só não provaria nada.
    if [relido[1], depois[PERFIL][1]] != [novo; 2] {
        let lidos = format!("{} e {}", relido[1] + 1, depois[PERFIL][1] + 1);
        return Err(format!("esperado o perfil {}; lidos {lidos}", novo + 1).into());
    }
    if novo == original {
        if novo == 0 && atual == 0 {
            println!("\nO perfil 1 responde igual ao pedido: confirme no teclado que nada mudou.");
        }
        return comparar("o resultado não é o esperado", &guardada, &depois);
    }
    // A luz pode ser de cada perfil: a diferença é informação, não erro.
    for i in PERFIL + 1..NOMES.len() {
        let igual = depois[i] == guardada[i];
        println!("{}: {}", NOMES[i], if igual { "igual nos dois perfis" } else { "DIFERENTE neste perfil" });
    }
    let mut esperado = guardada;
    esperado[PERFIL..NOMES.len()].copy_from_slice(&depois[PERFIL..NOMES.len()]);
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

fn ler(t: &mut Cabo, canal: &CanalHid) -> Result<Leitura, Falha> {
    let mut l = [[0; 64]; NOMES.len() + PAGINAS];
    l[0] = identificar(t)?;
    for (i, comando) in [CMD_PERFIL, CMD_LUZ_PRINCIPAL, CMD_LUZ_LATERAL].into_iter().enumerate() {
        l[PERFIL + i] = t.consultar(comando)?;
    }
    for pagina in 0..PAGINAS {
        std::thread::sleep(Duration::from_millis(10));
        canal.enviar(&montar(CMD_TECLAS, &[0, 0xFF, pagina as u8], Checksum::Bit7))?;
        std::thread::sleep(Duration::from_millis(30));
        l[NOMES.len() + pagina] = canal.ler()?;
    }
    Ok(l)
}

fn comparar(contexto: &str, esperado: &Leitura, lido: &Leitura) -> Result<(), Falha> {
    let diferentes: Vec<_> = esperado
        .iter()
        .zip(lido)
        .enumerate()
        .filter(|(_, (e, l))| e != l)
        .map(|(i, (e, l))| format!("\n {}\n  esperado {}\n  lido     {}", nome(i), hex(e), hex(l)))
        .collect();
    if diferentes.is_empty() { Ok(()) } else { Err(format!("{contexto}:{}", diferentes.concat()).into()) }
}

fn nome(i: usize) -> String {
    NOMES.get(i).map_or_else(|| format!("teclas do perfil 1, página {}", i - NOMES.len()), |n| n.to_string())
}

fn guardar_ou_comparar(lida: &Leitura) -> Result<(), Falha> {
    if let Some(guardada) = abrir_arquivo()? {
        println!("\nJá havia valores guardados em {ARQUIVO}; não foram alterados.");
        return comparar("o teclado mudou desde então", &guardada, lida);
    }
    if perfil::quadro(lida[PERFIL][1]).is_none() {
        return Err("o teclado informou um perfil fora da faixa; nada foi guardado".into());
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
        linhas.push(Quadro::try_from(b).map_err(|_| "teste-perfil.txt está incompleto")?);
    }
    let l: Leitura = linhas.try_into().map_err(|_| "teste-perfil.txt está incompleto")?;
    if [l[0][0], l[1][0], l[2][0], l[3][0]] != [CMD_IDENTIFICACAO, CMD_PERFIL, CMD_LUZ_PRINCIPAL, CMD_LUZ_LATERAL] {
        return Err("teste-perfil.txt não tem as leituras 8F, 84, 87 e 88".into());
    }
    Ok(Some(l))
}

fn mostrar(titulo: &str, l: &Leitura) {
    println!("\n{titulo}");
    for q in &l[..NOMES.len()] {
        println!("  {}", hex(&q[..16]));
    }
    println!("  e {PAGINAS} páginas de teclas do perfil 1");
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02X}")).collect::<Vec<_>>().join(" ")
}
