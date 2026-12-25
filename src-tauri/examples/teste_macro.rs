//! Teste das macros no aparelho, um passo por vez. Só pelo cabo e com o app fechado.
//! Roteiro e resultados esperados: docs/contratos/F17.md e F18.md.
//!
//! F17, etapa A. Só a macro 0 (a "Macro 1" da tela):
//!   cargo run --example teste_macro -- ler
//!   cargo run --example teste_macro -- gravar a
//!   cargo run --example teste_macro -- identico
//!   cargo run --example teste_macro -- paginas 2
//!   cargo run --example teste_macro -- paginas 2 longo
//!   cargo run --example teste_macro -- paginas 4
//!   cargo run --example teste_macro -- gravar a
//!
//! F18, etapa A. Na Scroll Lock do perfil ativo, com "a" na macro 0:
//!   cargo run --example teste_macro -- atribuir 0
//!   cargo run --example teste_macro -- voltar
//!
//! As outras etapas só rodam com a autorização escrita no fim do comando, e só depois
//! de o coordenador liberar cada uma:
//!   gravar b | gravar c              --aceito-perder-as-macros-1-e-2
//!   limpar 0                         --liberado-limpar
//!   lento | atribuir 1 | atribuir 2  --liberado-tipos-1-e-2
//!   atribuir 0 macro 1               --liberado-macro-1
//!
//! `ler` só lê: guarda as 16 macros, as teclas dos 4 perfis e as 4 camadas Fn em
//! docs/dados/teste-macro.txt e nunca os sobrescreve. Só guarda se todas as macros
//! vierem vazias e nenhuma tecla tocar uma. Todo passo lê tudo antes e depois, grava no
//! máximo uma macro ou uma tecla, e nunca repete sozinho. Os passos que gravam uma
//! macro abortam se alguma tecla tocar uma, e só passam por cima de macros deste teste.
//! `voltar` não lê tudo antes: precisa servir também com uma macro tocando sem parar.
use akko_native_lib::canal;
use akko_native_lib::copia::Item;
use akko_native_lib::permitidos::ID_SUPORTADO;
use akko_native_lib::protocolo::leitura::{CMD_IDENTIFICACAO, CMD_PERFIL, Identificacao};
use akko_native_lib::protocolo::macros::{self, Evento, Forma, Macro, MacroCrua};
use akko_native_lib::protocolo::perfil;
use akko_native_lib::protocolo::tecla::{self, VALORES_POR_PAGINA, Valor};
use akko_native_lib::relogio::RelogioReal;
use akko_native_lib::transporte::{Cabo, MacroParada, Transporte};
use std::rc::Rc;

const ARQUIVO: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/dados/teste-macro.txt");
const SCROLL_LOCK: u8 = 90;
const USO: &str = "passo desconhecido, ou sem a autorização que ele exige; veja o início de examples/teste_macro.rs";

type Falha = Box<dyn std::error::Error>;

#[derive(Clone, Copy, PartialEq)]
enum Passo {
    Ler,
    /// Índice e macro do teste.
    Macro(u8, Teste),
    Identico,
    /// Tipo e índice da macro.
    Atribuir(u8, u8),
    Voltar,
}

#[derive(Clone, Copy, PartialEq)]
enum Teste {
    Vazia,
    A,
    B,
    C,
    Lento,
    Paginas2,
    Paginas2Longo,
    Paginas4,
}

const TESTES: [(Teste, &str); 8] = [
    (Teste::Vazia, "vazia"),
    (Teste::A, "\"a\""),
    (Teste::B, "\"b\""),
    (Teste::C, "\"c\""),
    (Teste::Lento, "\"a\" lento"),
    (Teste::Paginas2, "13 toques"),
    (Teste::Paginas2Longo, "13 toques e um longo"),
    (Teste::Paginas4, "53 toques e um longo"),
];

fn toque(codigo: u8, atraso: u16) -> [Evento; 2] {
    [Evento { codigo, aperta: true, atraso: 10 }, Evento { codigo, aperta: false, atraso }]
}

impl Teste {
    fn conteudo(self) -> MacroCrua {
        // De "a" a "z", repetindo.
        let toques = |n: u8| (0..n).flat_map(|i| toque(4 + i % 26, 10)).collect::<Vec<_>>();
        // O atraso longo fica no aperto, que assim cruza a borda da primeira página.
        let longo = [Evento { codigo: 4, aperta: true, atraso: 500 }, Evento { codigo: 4, aperta: false, atraso: 10 }];
        let eventos = match self {
            Self::Vazia => return MacroCrua::vazia(),
            Self::A => toque(4, 10).to_vec(),
            Self::B => toque(5, 10).to_vec(),
            Self::C => toque(6, 10).to_vec(),
            Self::Lento => toque(4, 500).to_vec(),
            Self::Paginas2 => toques(13),
            Self::Paginas2Longo => [toques(13), longo.to_vec()].concat(),
            Self::Paginas4 => [toques(53), longo.to_vec()].concat(),
        };
        macros::montar(&Macro { repeticoes: 1, eventos }).expect("macro do teste")
    }
}

/// O conteúdo de uma macro que não é do teste não é mostrado.
fn descrever(m: &MacroCrua) -> String {
    match TESTES.iter().find(|(t, _)| t.conteudo() == *m) {
        Some((_, nome)) => nome.to_string(),
        None => format!("DESCONHECIDA, {} bytes de eventos", m.bytes_dos_eventos()),
    }
}

fn escolher(args: &[String]) -> Option<Passo> {
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    Some(match args[..] {
        ["ler"] => Passo::Ler,
        ["gravar", "a"] => Passo::Macro(0, Teste::A),
        ["identico"] => Passo::Identico,
        ["paginas", "2"] => Passo::Macro(0, Teste::Paginas2),
        ["paginas", "2", "longo"] => Passo::Macro(0, Teste::Paginas2Longo),
        ["paginas", "4"] => Passo::Macro(0, Teste::Paginas4),
        ["atribuir", "0"] => Passo::Atribuir(0, 0),
        ["voltar"] => Passo::Voltar,
        ["gravar", "b", "--aceito-perder-as-macros-1-e-2"] => Passo::Macro(1, Teste::B),
        ["gravar", "c", "--aceito-perder-as-macros-1-e-2"] => Passo::Macro(2, Teste::C),
        ["limpar", "0", "--liberado-limpar"] => Passo::Macro(0, Teste::Vazia),
        ["lento", "--liberado-tipos-1-e-2"] => Passo::Macro(0, Teste::Lento),
        ["atribuir", "1", "--liberado-tipos-1-e-2"] => Passo::Atribuir(1, 0),
        ["atribuir", "2", "--liberado-tipos-1-e-2"] => Passo::Atribuir(2, 0),
        ["atribuir", "0", "macro", "1", "--liberado-macro-1"] => Passo::Atribuir(0, 1),
        _ => return None,
    })
}

#[derive(Clone, PartialEq)]
struct Tudo {
    /// De 0 a 3.
    perfil: u8,
    /// As quatro páginas de cada uma, com o que houver depois do fim.
    macros: Vec<Vec<u8>>,
    /// Teclas dos 4 perfis e as 4 camadas Fn.
    teclas: Vec<Vec<u8>>,
}

fn itens_com_teclas() -> Vec<Item> {
    Item::todos().into_iter().filter(|i| i.tem_teclas()).collect()
}

impl Tudo {
    fn macro_crua(&self, i: usize) -> MacroCrua {
        MacroCrua::de_leitura(&self.macros[i])
    }

    fn valor(&self, perfil: u8, indice: u8) -> Valor {
        self.teclas[perfil as usize].as_chunks::<4>().0[indice as usize]
    }

    fn com_macro(&self) -> Vec<String> {
        let mut v = vec![];
        for (item, b) in itens_com_teclas().iter().zip(&self.teclas) {
            for (i, t) in b.as_chunks::<4>().0.iter().enumerate().filter(|(_, t)| t[0] == tecla::DE_MACRO) {
                v.push(format!("{} posição {i}: {}", item.nome(), tecla::escrever(t)));
            }
        }
        v
    }

    fn mostrar(&self) {
        println!("perfil ativo: {}", self.perfil + 1);
        for i in 0..self.macros.len() {
            let m = self.macro_crua(i);
            let usados = m.bytes_dos_eventos() + 2;
            let resto = self.macros[i][usados.min(256)..].iter().filter(|b| **b != 0).count();
            let resto = if resto > 0 { format!("; {resto} bytes de resto depois do fim") } else { String::new() };
            println!("  macro {i}: {}{resto}", descrever(&m));
        }
        let usos = self.com_macro();
        println!("  teclas com macro: {}", if usos.is_empty() { "nenhuma".into() } else { usos.join("; ") });
    }

    fn comparar_teclas(&self, contexto: &str, lido: &Self) -> Result<(), Falha> {
        let mut dif = String::new();
        for (item, (a, d)) in itens_com_teclas().iter().zip(self.teclas.iter().zip(&lido.teclas)) {
            for (i, (a, d)) in a.as_chunks::<4>().0.iter().zip(d.as_chunks::<4>().0).enumerate().filter(|(_, (a, d))| a != d) {
                dif += &format!("\n  {} posição {i}: esperado {}, lido {}", item.nome(), tecla::escrever(a), tecla::escrever(d));
            }
        }
        if dif.is_empty() { Ok(()) } else { Err(format!("{contexto}:{dif}").into()) }
    }

    fn comparar_macros(&self, contexto: &str, lido: &Self) -> Result<(), Falha> {
        let dif: String = (0..self.macros.len())
            .map(|i| (i, self.macro_crua(i), lido.macro_crua(i)))
            .filter(|(_, a, d)| a != d)
            .map(|(i, a, d)| format!("\n  macro {i}: esperado {}, lido {}", descrever(&a), descrever(&d)))
            .collect();
        if dif.is_empty() { Ok(()) } else { Err(format!("{contexto}:{dif}").into()) }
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
    let passo = escolher(&args).ok_or(USO)?;
    if app_aberto() {
        return Err("feche o Akko Native antes do teste; nada foi enviado".into());
    }
    let guardado = abrir_arquivo()?;
    if passo != Passo::Ler && guardado.is_none() {
        return Err("rode primeiro o passo ler; nada foi enviado".into());
    }
    let api = hidapi::HidApi::new()?;
    let cabos: Vec<_> = canal::listar(&api).into_iter().filter(|d| d.conhecido && !d.sem_fio).collect();
    let [cabo] = &cabos[..] else { return Err(format!("preciso de um teclado no cabo; encontrei {}", cabos.len()).into()) };
    let mut t = Cabo::novo(Box::new(canal::abrir(&api, cabo)?), Rc::new(RelogioReal::novo()), Rc::new(|| false));

    match (passo, guardado) {
        (Passo::Ler, guardado) => guardar_ou_comparar(&ler(&mut t)?, guardado),
        (_, None) => unreachable!("conferido acima"),
        (Passo::Macro(indice, teste), Some(g)) => gravar_macro(&mut t, &g, indice, Some(teste)),
        (Passo::Identico, Some(g)) => gravar_macro(&mut t, &g, 0, None),
        (Passo::Atribuir(tipo, indice), Some(g)) => atribuir(&mut t, &g, tipo, indice),
        (Passo::Voltar, Some(g)) => voltar(&mut t, &g),
    }
}

/// `None` regrava os bytes que já estão lá.
fn gravar_macro(t: &mut Cabo, guardado: &Tudo, indice: u8, teste: Option<Teste>) -> Result<(), Falha> {
    let onde = indice as usize;
    let antes = ler(t)?;
    println!("ANTES");
    antes.mostrar();
    if !antes.com_macro().is_empty() {
        return Err("há tecla com macro; rode voltar. Nada foi gravado".into());
    }
    guardado.comparar_teclas("as teclas não estão como no passo ler; nada foi gravado", &antes)?;
    let atual = antes.macro_crua(onde);
    if !TESTES.iter().any(|(x, _)| x.conteudo() == atual) {
        return Err(format!("a macro {indice} não é deste teste; nada foi gravado").into());
    }
    let nova = match teste {
        Some(x) => x.conteudo(),
        None => atual.clone(),
    };
    if teste.is_none() && atual.forma() == Forma::Vazia {
        return Err("a macro está vazia, e regravá-la seria o passo limpar; nada foi gravado".into());
    }
    if teste.is_some() && nova == atual {
        return Err("a macro já é a do teste, e regravá-la não provaria nada; nada foi gravado".into());
    }
    if teste == Some(Teste::C) && antes.macro_crua(1) == Teste::B.conteudo() {
        return Err("a macro 1 já foi lida certa, e este passo não é necessário; nada foi gravado".into());
    }

    let quadros = nova.quadros(indice).ok_or("o app não grava esta macro; nada foi gravado")?;
    println!("\nGRAVAR macro {indice}: {}, {} página(s)", descrever(&nova), quadros.len());
    for q in &quadros {
        println!("  {}", hex(q));
    }
    // O canal exige uma identificação logo antes de cada macro.
    identificar(t)?;
    t.gravar_macro(indice, &nova, None, |_| {}).map_err(|p| match p {
        MacroParada::NadaSaiu(e) => format!("nada foi enviado: {e}"),
        MacroParada::NoMeio(e) => {
            format!("a gravação PAROU NO MEIO e não se sabe o que ficou no teclado: {e}\nNão repita: avise antes.")
        }
    })?;
    let enviada = |e: Falha| format!("a macro FOI ENVIADA, mas não deu para conferir: {e}");
    t.reler_paginas_apos_gravar(&Item::Macro(indice).paginas(), |b| MacroCrua::de_leitura(b) != nova)
        .map_err(|e| enviada(e.into()))?;
    println!("avisos do teclado: {:02X?}", t.avisos());
    let sem_fim = t.avisos().iter().rfind(|a| a[0] == 0x0F).is_some_and(|a| a[1] == 1);
    let depois = ler(t).map_err(enviada)?;
    println!("\nDEPOIS");
    depois.mostrar();
    antes.comparar_teclas("a macro foi enviada e mudou teclas", &depois)?;
    let mut esperado = antes.clone();
    esperado.macros[onde] = [quadros.iter().flat_map(|q| q[8..].to_vec()).collect(), vec![0; 256]].concat();
    esperado.comparar_macros("a macro foi enviada, e o resultado não é o esperado", &depois)?;
    if depois.perfil != antes.perfil {
        return Err("a macro foi enviada, e o perfil ativo mudou durante o teste".into());
    }
    if sem_fim {
        return Err("a macro foi enviada e o teclado não avisou que terminou de guardá-la".into());
    }
    Ok(())
}

fn atribuir(t: &mut Cabo, guardado: &Tudo, tipo: u8, indice: u8) -> Result<(), Falha> {
    let antes = ler(t)?;
    println!("ANTES");
    antes.mostrar();
    exigir_perfil(guardado, antes.perfil)?;
    guardado.comparar_teclas("as teclas não estão como no passo ler; rode voltar. Nada foi gravado", &antes)?;
    let certa = match (tipo, indice) {
        (0, 0) => Teste::A,
        (0, _) => Teste::B,
        _ => Teste::Lento,
    };
    if antes.macro_crua(indice as usize) != certa.conteudo() {
        return Err(format!("a macro {indice} precisa ser {}; nada foi gravado", descrever(&certa.conteudo())).into());
    }
    if tecla::quadro(antes.perfil, SCROLL_LOCK, &volta(guardado)).is_none() {
        return Err("o passo voltar não saberia gravar a função atual da tecla; nada foi gravado".into());
    }
    let novo = [tecla::DE_MACRO, tipo, indice, 0];
    gravar_tecla(t, antes.perfil, antes.valor(antes.perfil, SCROLL_LOCK), novo)?;
    // Daqui em diante a tecla pode tocar a macro, mesmo se a conferência falhar.
    conferir_tecla(t, &antes, novo)
        .and_then(|depois| antes.comparar_macros("a tecla foi gravada, e uma macro mudou", &depois))
        .map_err(|e| format!("{e}\nNão aperte Scroll Lock. Rode voltar."))?;
    println!("\nAGORA, com o Bloco de Notas vazio na frente:");
    match tipo {
        0 => println!("aperte Scroll Lock UMA vez. Tem de aparecer {} uma vez só. Depois digite normalmente.", descrever(&certa.conteudo())),
        1 => println!("um toque na Scroll Lock começa, outro para. Se não parar em dois toques, rode voltar."),
        _ => println!("segure a Scroll Lock por 2 s e solte. Tem de parar ao soltar. Se não parar, rode voltar."),
    }
    println!("Se ainda assim continuar, desligue o teclado pela chave e tire o cabo.");
    Ok(())
}

fn voltar(t: &mut Cabo, guardado: &Tudo) -> Result<(), Falha> {
    identificar(t)?;
    let ativo = ler_perfil(t)?;
    exigir_perfil(guardado, ativo)?;
    let onde = SCROLL_LOCK as usize;
    let atual = ler_item(t, Item::Teclas { perfil: ativo })?.as_chunks::<4>().0[onde];
    let novo = volta(guardado);
    println!("perfil ativo: {}; Scroll Lock: {}", ativo + 1, tecla::escrever(&atual));
    if tecla::normal(&atual) == novo {
        println!("\nA tecla já está com a função guardada; nada foi gravado.");
    } else {
        gravar_tecla(t, ativo, atual, novo)?;
    }
    let depois = ler(t)?;
    println!("\nDEPOIS");
    depois.mostrar();
    let mut esperado = guardado.clone();
    esperado.teclas[ativo as usize][onde * 4..][..4].copy_from_slice(&depois.valor(ativo, SCROLL_LOCK));
    if tecla::normal(&depois.valor(ativo, SCROLL_LOCK)) != novo {
        return Err("a tecla não voltou".into());
    }
    esperado.comparar_teclas("há outra tecla diferente do passo ler", &depois)
}

/// A função guardada, na forma que o app grava.
fn volta(guardado: &Tudo) -> Valor {
    tecla::normal(&guardado.valor(guardado.perfil, SCROLL_LOCK))
}

fn exigir_perfil(guardado: &Tudo, ativo: u8) -> Result<(), Falha> {
    if ativo == guardado.perfil {
        return Ok(());
    }
    Err(format!("ative o perfil {} (Fn+F9 a F12); nada foi gravado", guardado.perfil + 1).into())
}

fn gravar_tecla(t: &mut Cabo, perfil: u8, atual: Valor, novo: Valor) -> Result<(), Falha> {
    let q = tecla::quadro(perfil, SCROLL_LOCK, &novo).ok_or("o app não grava essa função; nada foi gravado")?;
    if ler_perfil(t)? != perfil {
        return Err("o perfil ativo mudou; nada foi gravado".into());
    }
    identificar(t)?;
    println!("\nGRAVAR {}", hex(&q[..12]));
    t.gravar(&q).map_err(|e| format!("falha no envio, não se sabe se gravou: {e}\nNão aperte Scroll Lock. Rode voltar."))?;
    let onde = SCROLL_LOCK as usize;
    let byte = onde % VALORES_POR_PAGINA * 4;
    let pagina = Item::Teclas { perfil }.paginas()[onde / VALORES_POR_PAGINA];
    t.reler_pagina_apos_gravar(&pagina, |r| r[byte..byte + 4] == atual)
        .map_err(|e| format!("a gravação FOI ENVIADA, mas não deu para conferir: {e}\nNão aperte Scroll Lock. Rode voltar."))?;
    println!("avisos do teclado: {:02X?}", t.avisos());
    Ok(())
}

fn conferir_tecla(t: &mut Cabo, antes: &Tudo, novo: Valor) -> Result<Tudo, Falha> {
    let depois = ler(t).map_err(|e| format!("a gravação FOI ENVIADA, mas não deu para conferir: {e}"))?;
    println!("\nDEPOIS");
    depois.mostrar();
    let mut esperado = antes.clone();
    esperado.teclas[antes.perfil as usize][SCROLL_LOCK as usize * 4..][..4].copy_from_slice(&novo);
    esperado.comparar_teclas("a gravação foi enviada, e o resultado não é o esperado", &depois)?;
    if depois.perfil != antes.perfil {
        return Err("a gravação foi enviada, e o perfil ativo mudou durante o teste".into());
    }
    Ok(depois)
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

fn ler_perfil(t: &mut Cabo) -> Result<u8, Falha> {
    let ativo = t.consultar(CMD_PERFIL)?[1];
    if ativo >= perfil::QUANTOS {
        return Err(format!("perfil fora da faixa: {ativo}").into());
    }
    Ok(ativo)
}

fn ler_item(t: &mut Cabo, item: Item) -> Result<Vec<u8>, Falha> {
    let mut b = vec![];
    for pedido in item.paginas() {
        b.extend(t.ler_pagina(&pedido)?);
    }
    identificar(t)?;
    item.conferir(&b)?;
    Ok(b)
}

fn ler(t: &mut Cabo) -> Result<Tudo, Falha> {
    println!("\nlendo as 16 macros, os 4 perfis e as 4 camadas Fn...");
    let inicio = std::time::Instant::now();
    identificar(t)?;
    let perfil = ler_perfil(t)?;
    let macros = (0..macros::QUANTAS).map(|i| ler_item(t, Item::Macro(i))).collect::<Result<_, _>>()?;
    let teclas = itens_com_teclas().into_iter().map(|i| ler_item(t, i)).collect::<Result<_, _>>()?;
    // Uma resposta vazia parece o perfil 1: a segunda precisa concordar.
    if ler_perfil(t)? != perfil {
        return Err("duas leituras do perfil discordam".into());
    }
    println!("lido em {:.1} s", inicio.elapsed().as_secs_f32());
    Ok(Tudo { perfil, macros, teclas })
}

fn guardar_ou_comparar(lido: &Tudo, guardado: Option<Tudo>) -> Result<(), Falha> {
    lido.mostrar();
    if let Some(g) = guardado {
        println!("\nJá havia valores guardados em {ARQUIVO}; não foram alterados.");
        return g.comparar_teclas("as teclas mudaram desde então", lido);
    }
    if !lido.com_macro().is_empty() || (0..lido.macros.len()).any(|i| lido.macro_crua(i).forma() != Forma::Vazia) {
        return Err("o teclado já tem macros, e este teste as perderia; nada foi guardado".into());
    }
    let mut texto = format!("perfil {}\n", lido.perfil + 1);
    for (i, b) in lido.macros.iter().enumerate() {
        texto += &format!("{} {}\n", Item::Macro(i as u8).nome(), hex(b));
    }
    for (item, b) in itens_com_teclas().iter().zip(&lido.teclas) {
        texto += &format!("{} {}\n", item.nome(), hex(b));
    }
    std::fs::File::create_new(ARQUIVO).and_then(|mut f| std::io::Write::write_all(&mut f, texto.as_bytes()))?;
    println!("\nGuardado em {ARQUIVO}");
    Ok(())
}

fn abrir_arquivo() -> Result<Option<Tudo>, Falha> {
    let texto = match std::fs::read_to_string(ARQUIVO) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    let ruim = "teste-macro.txt está incompleto";
    let mut linhas = texto.lines();
    let numero: u8 = linhas.next().and_then(|l| l.strip_prefix("perfil ")).ok_or(ruim)?.parse()?;
    let perfil = numero.checked_sub(1).filter(|p| *p < perfil::QUANTOS).ok_or(ruim)?;
    let mut item = |i: Item| -> Result<Vec<u8>, Falha> {
        let b = linhas.next().and_then(|l| l.strip_prefix(&format!("{} ", i.nome()))).ok_or(ruim)?;
        let b = b.split(' ').map(|x| u8::from_str_radix(x, 16)).collect::<Result<Vec<_>, _>>()?;
        i.conferir(&b)?;
        Ok(b)
    };
    let macros = (0..macros::QUANTAS).map(|i| item(Item::Macro(i))).collect::<Result<_, _>>()?;
    let teclas = itens_com_teclas().into_iter().map(&mut item).collect::<Result<_, _>>()?;
    Ok(Some(Tudo { perfil, macros, teclas }))
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02X}")).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod testes {
    use super::*;

    fn passo(texto: &str) -> Option<Passo> {
        escolher(&texto.split(' ').map(String::from).collect::<Vec<_>>())
    }

    #[test]
    fn etapas_seguintes_so_com_a_autorizacao_certa() {
        for p in ["ler", "gravar a", "identico", "paginas 2", "paginas 2 longo", "paginas 4", "atribuir 0", "voltar"] {
            assert!(passo(p).is_some(), "{p}");
        }
        let travados = [
            ("gravar b", "--aceito-perder-as-macros-1-e-2"),
            ("gravar c", "--aceito-perder-as-macros-1-e-2"),
            ("limpar 0", "--liberado-limpar"),
            ("lento", "--liberado-tipos-1-e-2"),
            ("atribuir 1", "--liberado-tipos-1-e-2"),
            ("atribuir 2", "--liberado-tipos-1-e-2"),
            ("atribuir 0 macro 1", "--liberado-macro-1"),
        ];
        for (p, certa) in travados {
            assert!(passo(p).is_none(), "{p}");
            for (_, a) in travados {
                assert_eq!(passo(&format!("{p} {a}")).is_some(), a == certa, "{p} {a}");
            }
        }
    }

    #[test]
    fn bytes_e_paginas_do_contrato() {
        let q = |t: Teste, i| t.conteudo().quadros(i).unwrap();
        assert_eq!(hex(&q(Teste::A, 0)[0][..14]), "0B 00 00 38 01 00 00 BB 01 00 04 8A 04 0A");
        assert_eq!(hex(&q(Teste::B, 1)[0][..14]), "0B 01 00 38 01 00 00 BA 01 00 05 8A 05 0A");
        assert_eq!(hex(&q(Teste::C, 2)[0][..14]), "0B 02 00 38 01 00 00 B9 01 00 06 8A 06 0A");
        assert_eq!(hex(&q(Teste::Lento, 0)[0][8..16]), "01 00 04 8A 04 00 F4 01");
        assert_eq!(Teste::Vazia.conteudo().quadros(0).unwrap()[0][8..], [0; 56]);
        let duas = q(Teste::Paginas2, 0);
        assert_eq!((duas.len(), &duas[1][8..]), (2, &[0; 56][..]));
        let longo = q(Teste::Paginas2Longo, 0);
        assert_eq!((longo.len(), hex(&longo[0][62..]), hex(&longo[1][8..10])), (2, "04 80".into(), "F4 01".into()));
        assert_eq!((q(Teste::Paginas4, 0).len(), Teste::Paginas4.conteudo().bytes_dos_eventos()), (4, 218));
    }
}
