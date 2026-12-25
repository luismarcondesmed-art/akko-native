//! Teste da cópia de segurança no aparelho. Só lê: nenhuma gravação é enviada.
//! Só pelo cabo, com o app fechado.
//!
//!   cargo run --example teste_copia
//!
//! Lê tudo duas vezes pelo mesmo caminho do app, mostra cada item, compara as
//! duas leituras e guarda a primeira em
//! docs/dados/Akko Native/Cópias, fora da pasta Documentos da pessoa.
use akko_native_lib::copia::arquivo::PastaDeCopias;
use akko_native_lib::copia::{self, Conteudo, ErroCopia, Situacao, Veredito};
use akko_native_lib::monitor::copia::Finalidade;
use akko_native_lib::monitor::{self, Conexao, Controle};
use akko_native_lib::relogio::data_e_hora_local;
use std::path::Path;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

const DADOS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/dados");
const ESPERA_PELO_TECLADO: Duration = Duration::from_secs(20);
const ESPERA_PELA_LEITURA: Duration = Duration::from_secs(120);

type Falha = Box<dyn std::error::Error>;

fn main() {
    if let Err(e) = executar() {
        eprintln!("\nABORTADO: {e}");
        std::process::exit(1);
    }
    println!("\nTESTE CONCLUÍDO.");
}

fn executar() -> Result<(), Falha> {
    if app_aberto() {
        return Err("feche o Akko Native antes do teste; nada foi enviado".into());
    }
    let (avisar, conexoes) = channel();
    // Sem gravação nenhuma, a pasta dos originais não chega a ser criada.
    let originais = std::env::temp_dir().join("akko-native-teste-copia");
    let controle = monitor::iniciar(originais, monitor::SemCopias, move |e| {
        let _ = avisar.send(e.conexao.clone());
    })?;
    let resultado = esperar_o_cabo(&conexoes).and_then(|_| testar(&controle));
    if !controle.encerrar() {
        eprintln!("a leitura do teclado não terminou a tempo");
    }
    resultado
}

fn esperar_o_cabo(conexoes: &std::sync::mpsc::Receiver<Conexao>) -> Result<(), Falha> {
    let limite = Instant::now() + ESPERA_PELO_TECLADO;
    let mut ultima = Conexao::Procurando;
    while ultima != Conexao::Cabo {
        let resta = limite.saturating_duration_since(Instant::now());
        ultima = conexoes.recv_timeout(resta).map_err(|_| format!("nenhum 5087 V3 no cabo; último estado: {ultima:?}"))?;
    }
    Ok(())
}

fn testar(controle: &Controle) -> Result<(), Falha> {
    let primeira = ler(controle, Finalidade::Criar)?;
    mostrar(&primeira);
    let pasta = PastaDeCopias::em(Path::new(DADOS));
    let resumo = pasta.criar(&primeira, &data_e_hora_local()).map_err(explicar)?;
    println!("\nGuardada: {}", resumo.arquivo);
    println!("Faltando: {}", if resumo.completa { "nada".into() } else { resumo.faltando.join(", ") });

    let guardada = pasta.abrir(&resumo.arquivo).map_err(explicar)?;
    let segunda = ler(controle, Finalidade::Comparar)?;
    let c = copia::comparar(&guardada, &resumo.arquivo, &segunda);
    for i in c.itens.iter().filter(|i| i.resultado != Veredito::Igual) {
        println!("{}: {:?} {}", i.item, i.resultado, i.motivo.as_deref().unwrap_or(""));
        for p in &i.posicoes {
            println!("  índice {}: {} -> {}", p.indice, p.copia, p.atual);
        }
    }
    if c.itens.iter().any(|i| i.resultado == Veredito::Diferente) {
        return Err("as duas leituras diferem: não confie na cópia antes de saber por quê".into());
    }
    println!("As duas leituras {}.", if c.igual { "são iguais" } else { "são iguais no que foi lido" });
    Ok(())
}

fn ler(controle: &Controle, para: Finalidade) -> Result<Conteudo, Falha> {
    let (tx, rx) = channel();
    let inicio = Instant::now();
    controle.ler_tudo(para, Box::new(move |r| {
        let _ = tx.send(r);
    }));
    let c = rx.recv_timeout(ESPERA_PELA_LEITURA)?.map_err(explicar)?;
    println!("\nLeitura completa em {:.1} s", inicio.elapsed().as_secs_f32());
    Ok(c)
}

fn mostrar(c: &Conteudo) {
    println!("Firmware {}", c.teclado.firmware);
    for i in c.para_a_tela("").itens {
        let detalhe = i.motivo.as_deref().or(i.ressalva).unwrap_or("");
        let situacao = match i.situacao {
            Situacao::Lido => "lido",
            Situacao::Vazio => "vazio",
            Situacao::Faltando => "FALTANDO",
        };
        println!("{:<18} {situacao:<9} {detalhe}", i.item);
    }
}

fn explicar(e: ErroCopia) -> Falha {
    format!("{e:?}").into()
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
