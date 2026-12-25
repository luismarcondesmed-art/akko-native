//! Teste da troca de função de uma tecla no aparelho, um passo por vez. Só pelo
//! cabo, com o app fechado, e sempre a Scroll Lock do perfil ativo.
//!
//!   cargo run --example teste_tecla -- ler
//!   cargo run --example teste_tecla -- identico
//!   cargo run --example teste_tecla -- mudar
//!   cargo run --example teste_tecla -- voltar
//!   cargo run --example teste_tecla -- voltar 77
//!
//! Com `combinacao` antes do passo (`-- combinacao ler`), testa a F14: `mudar`
//! grava Ctrl+C, e os valores ficam em docs/dados/teste-combinacao.txt. Depois de
//! `mudar`, a pessoa precisa apertar a tecla sobre um texto selecionado: tem de
//! copiar sem digitar "c". A releitura não mostra isso.
//!
//! `ler` só lê: guarda o perfil ativo e as suas 128 posições em
//! docs/dados/teste-tecla.txt e nunca os sobrescreve. `identico` grava o valor
//! que já está lá e `mudar` grava Pause; os dois só gravam se o teclado estiver
//! como o arquivo diz. `voltar` grava o valor guardado: exige o modelo e o
//! perfil certos, mas segue mesmo que outra tecla esteja diferente, ou que o
//! perfil tenha ficado sem Fn, e avisa. Com um número, faz o mesmo em outra
//! posição, das que ele apontar. Os outros três perfis também são lidos antes e
//! depois de cada gravação: nada pode mudar neles.
//! Cada passo grava no máximo uma vez.
use akko_native_lib::canal;
use akko_native_lib::copia::Item;
use akko_native_lib::permitidos::ID_SUPORTADO;
use akko_native_lib::protocolo::leitura::{CMD_IDENTIFICACAO, CMD_PERFIL, Identificacao};
use akko_native_lib::protocolo::perfil;
use akko_native_lib::protocolo::tecla::{self, Matriz, VALORES_POR_PAGINA, Valor};
use akko_native_lib::relogio::RelogioReal;
use akko_native_lib::transporte::{Cabo, Transporte};
use std::rc::Rc;

struct Teste {
    arquivo: &'static str,
    novo: Valor,
}
const TROCA: Teste =
    Teste { arquivo: concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/dados/teste-tecla.txt"), novo: [0, 0, 0x48, 0] };
const COMBINACAO: Teste = Teste {
    arquivo: concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/dados/teste-combinacao.txt"),
    novo: [0, 0xE0, 0x06, 0],
};
const SCROLL_LOCK: u8 = 90;

type Falha = Box<dyn std::error::Error>;

#[derive(PartialEq)]
struct Leitura {
    /// De 0 a 3.
    perfil: u8,
    teclas: Matriz,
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
    let (teste, args) = match &args[..] {
        [c, resto @ ..] if c == "combinacao" => (COMBINACAO, resto),
        todos => (TROCA, todos),
    };
    let (passo, indice) = match args {
        [p] if ["ler", "identico", "mudar", "voltar"].contains(&p.as_str()) => (p.as_str(), SCROLL_LOCK),
        [p, i] if p == "voltar" => (p.as_str(), i.parse()?),
        _ => return Err("use: [combinacao] ler | identico | mudar | voltar [posição]".into()),
    };
    if tecla::fabrica(indice).is_none() {
        return Err(format!("não há tecla na posição {indice}; nada foi enviado").into());
    }
    if app_aberto() {
        return Err("feche o Akko Native antes do teste; nada foi enviado".into());
    }
    let api = hidapi::HidApi::new()?;
    let cabos: Vec<_> = canal::listar(&api).into_iter().filter(|d| d.conhecido && !d.sem_fio).collect();
    let [cabo] = &cabos[..] else { return Err(format!("preciso de um teclado no cabo; encontrei {}", cabos.len()).into()) };
    let mut t = Cabo::novo(Box::new(canal::abrir(&api, cabo)?), Rc::new(RelogioReal::novo()), Rc::new(|| false));

    let antes = ler(&mut t)?;
    let onde = indice as usize;
    let valor = antes.teclas[onde];
    println!("perfil ativo: {}; posição {indice}: {}", antes.perfil + 1, tecla::escrever(&valor));
    if !tecla::tem_fn(&antes.teclas) {
        if passo != "voltar" {
            return Err("o perfil não tem tecla Fn; nada foi gravado".into());
        }
        println!("\nATENÇÃO: o perfil está sem tecla Fn. A posição dela é a {}.", tecla::INDICE_DA_FN);
    }
    if passo == "ler" {
        return guardar_ou_comparar(teste.arquivo, &antes);
    }
    let guardada = abrir_arquivo(teste.arquivo)?.ok_or("rode primeiro o passo ler")?;
    if antes.perfil != guardada.perfil {
        return Err(format!("ative o perfil {} (Fn+F9 a F12); nada foi gravado", guardada.perfil + 1).into());
    }
    let como_esperado = comparar("o teclado não está como no passo ler", &guardada.teclas, &antes.teclas);
    // A forma `00 uso 00 00` vale o mesmo, mas o app só grava a outra.
    let volta = tecla::normal(&guardada.teclas[onde]);
    if passo == "mudar" && tecla::quadro(antes.perfil, indice, &volta).is_none() {
        return Err(format!("o passo voltar não saberia gravar {}; nada foi gravado", tecla::escrever(&volta)).into());
    }
    let novo = match passo {
        "mudar" => teste.novo,
        "voltar" => volta,
        _ => guardada.teclas[onde],
    };
    if passo == "voltar" {
        if let Err(e) = como_esperado {
            println!("\n{e}");
        }
        if tecla::normal(&valor) == novo {
            println!("\nA tecla já está com o valor guardado; nada foi gravado.");
            return comparar("há outra tecla diferente", &guardada.teclas, &antes.teclas);
        }
    } else {
        como_esperado.map_err(|e| format!("{e}\nNada foi gravado."))?;
        if passo == "mudar" && valor == novo {
            return Err("a tecla já tem o valor do teste; nada foi gravado".into());
        }
    }

    let q = tecla::quadro(antes.perfil, indice, &novo).ok_or("o app não grava essa função; nada foi gravado")?;
    let outros_antes = match ler_outros(&mut t, antes.perfil) {
        Ok(o) => Some(o),
        // Voltar não pode depender disso.
        Err(e) if passo == "voltar" => {
            println!("\nos outros perfis não foram lidos: {e}");
            None
        }
        Err(e) => return Err(format!("os outros perfis não foram lidos; nada foi gravado: {e}").into()),
    };
    if t.consultar(CMD_PERFIL)?[1] != antes.perfil {
        return Err("o perfil ativo mudou; nada foi gravado".into());
    }
    // O canal exige uma identificação logo antes de cada gravação.
    identificar(&mut t)?;
    println!("\nGRAVAR {}", hex(&q[..12]));
    t.gravar(&q).map_err(|e| format!("falha no envio, não se sabe se gravou: {e}"))?;
    let enviada = |e: Falha| format!("a gravação FOI ENVIADA, mas não deu para conferir: {e}");
    let pagina = Item::Teclas { perfil: antes.perfil }.paginas()[onde / VALORES_POR_PAGINA];
    let byte = onde % VALORES_POR_PAGINA * 4;
    t.reler_pagina_apos_gravar(&pagina, |r| valor != novo && r[byte..byte + 4] == valor)
        .map_err(|e| enviada(e.into()))?;
    println!("avisos do teclado: {:02X?}", t.avisos());
    let sem_fim = t.avisos().iter().rfind(|a| a[0] == 0x0F).is_some_and(|a| a[1] == 1);
    let depois = ler(&mut t).map_err(enviada)?;
    println!("posição {indice} agora: {}", tecla::escrever(&depois.teclas[onde]));
    if depois.perfil != antes.perfil {
        return Err("a gravação foi enviada, e o perfil ativo mudou durante o teste".into());
    }
    let mut esperado = antes.teclas;
    esperado[onde] = novo;
    comparar("a gravação foi enviada, e o resultado não é o esperado", &esperado, &depois.teclas)?;
    if let Some(outros) = outros_antes {
        for ((p, a), (_, d)) in outros.iter().zip(&ler_outros(&mut t, antes.perfil).map_err(enviada)?) {
            comparar(&format!("a gravação foi enviada e mudou o perfil {}", p + 1), a, d)?;
        }
    }
    if sem_fim {
        return Err("a gravação foi enviada e o teclado não avisou que terminou de guardá-la".into());
    }
    if passo == "mudar" && tecla::combinacao(&novo) {
        println!("\nAGORA: selecione um texto e aperte Scroll Lock. Tem de copiar, sem digitar \"c\".");
    }
    if passo != "voltar" {
        return Ok(());
    }
    let mut inicial = guardada.teclas;
    inicial[onde] = novo;
    comparar("há outra tecla diferente", &inicial, &depois.teclas)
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
    let ativo = t.consultar(CMD_PERFIL)?[1];
    if ativo >= perfil::QUANTOS {
        return Err(format!("perfil fora da faixa: {ativo}").into());
    }
    let teclas = ler_matriz(t, ativo)?;
    // Uma resposta vazia parece o perfil 1: a segunda precisa concordar.
    if t.consultar(CMD_PERFIL)?[1] != ativo {
        return Err("duas leituras do perfil discordam".into());
    }
    Ok(Leitura { perfil: ativo, teclas })
}

fn ler_matriz(t: &mut Cabo, perfil: u8) -> Result<Matriz, Falha> {
    let item = Item::Teclas { perfil };
    let mut b = vec![];
    for pedido in item.paginas() {
        b.extend(t.ler_pagina(&pedido)?);
    }
    identificar(t)?;
    item.conferir(&b)?;
    Ok(tecla::matriz(&b).ok_or("leitura incompleta")?)
}

/// Os três perfis que não estão ativos.
fn ler_outros(t: &mut Cabo, ativo: u8) -> Result<Vec<(u8, Matriz)>, Falha> {
    (0..perfil::QUANTOS).filter(|p| *p != ativo).map(|p| Ok((p, ler_matriz(t, p)?))).collect()
}

fn comparar(contexto: &str, esperado: &Matriz, lido: &Matriz) -> Result<(), Falha> {
    let diferentes: String = esperado
        .iter()
        .zip(lido)
        .enumerate()
        .filter(|(_, (e, l))| e != l)
        .map(|(i, (e, l))| format!("\n  posição {i}: esperado {}, lido {}", tecla::escrever(e), tecla::escrever(l)))
        .collect();
    if diferentes.is_empty() { Ok(()) } else { Err(format!("{contexto}:{diferentes}").into()) }
}

fn guardar_ou_comparar(arquivo: &str, lida: &Leitura) -> Result<(), Falha> {
    if let Some(guardada) = abrir_arquivo(arquivo)? {
        println!("\nJá havia valores guardados em {arquivo}; não foram alterados.");
        if guardada.perfil != lida.perfil {
            return Err(format!("eles são do perfil {}", guardada.perfil + 1).into());
        }
        return comparar("o teclado mudou desde então", &guardada.teclas, &lida.teclas);
    }
    let paginas = lida.teclas.chunks(VALORES_POR_PAGINA).map(|p| hex(&p.concat()) + "\n");
    let texto = format!("perfil {}\n{}", lida.perfil + 1, paginas.collect::<String>());
    std::fs::File::create_new(arquivo).and_then(|mut f| std::io::Write::write_all(&mut f, texto.as_bytes()))?;
    println!("\nGuardado em {arquivo}");
    Ok(())
}

fn abrir_arquivo(arquivo: &str) -> Result<Option<Leitura>, Falha> {
    let texto = match std::fs::read_to_string(arquivo) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    let ruim = "o arquivo do passo ler está incompleto";
    let (primeira, resto) = texto.split_once('\n').ok_or(ruim)?;
    let numero: u8 = primeira.trim().strip_prefix("perfil ").ok_or(ruim)?.parse()?;
    let perfil = numero.checked_sub(1).filter(|p| *p < perfil::QUANTOS).ok_or(ruim)?;
    let b = resto.split_whitespace().map(|x| u8::from_str_radix(x, 16)).collect::<Result<Vec<_>, _>>()?;
    Ok(Some(Leitura { perfil, teclas: tecla::matriz(&b).ok_or(ruim)? }))
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02X}")).collect::<Vec<_>>().join(" ")
}
