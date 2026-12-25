//! Diagnóstico somente leitura: mostra cada resposta do receptor na identificação.
//! Uso, com o app fechado e sem cabo: cargo run --example rastro_receptor
use akko_native_lib::canal::{self, Canal, CanalHid};
use akko_native_lib::protocolo::quadro::{Checksum, Quadro, montar};
use std::{thread::sleep, time::{Duration, Instant}};

fn ms(n: u64) { sleep(Duration::from_millis(n)); }

fn main() {
    let api = hidapi::HidApi::new().expect("hidapi");
    let lista = canal::listar(&api);
    if lista.iter().any(|d| d.conhecido && !d.sem_fio) { println!("há um cabo ligado: nada enviado"); return }
    let Some(d) = lista.into_iter().find(|d| d.conhecido && d.sem_fio) else { println!("receptor ausente"); return };
    let c = match canal::abrir(&api, &d) { Ok(c) => c, Err(e) => { println!("abrir: {e}"); return } };
    let t = Instant::now();
    let pedir = |nome: &str, q: Quadro, ler: bool| -> Option<Quadro> {
        if let Err(e) = c.enviar(&q) { println!("{:6} ms {nome}: envio falhou: {e}", t.elapsed().as_millis()); return None }
        if !ler { println!("{:6} ms {nome}: enviado", t.elapsed().as_millis()); return None }
        ms(10);
        match CanalHid::ler(&c) {
            Ok(r) => { println!("{:6} ms {nome}: {:02X?}", t.elapsed().as_millis(), &r[..12]); Some(r) }
            Err(e) => { println!("{:6} ms {nome}: leitura falhou: {e}", t.elapsed().as_millis()); None }
        }
    };
    let cru = |b: &[u8]| { let mut q = [0u8; 64]; q[..b.len()].copy_from_slice(b); q };
    for _ in 0..4 { pedir("F7", cru(&[0xF7]), true); ms(500); }
    for vez in 1..=3 {
        println!("-- identificação {vez}");
        ms(10); pedir("F6 0A", cru(&[0xF6, 0x0A]), false);
        ms(20); pedir("8F", montar(0x8F, &[], Checksum::Bit7), false);
        let mut pronta = false;
        for _ in 0..12 {
            ms(100);
            if pedir("F7", cru(&[0xF7]), true).is_some_and(|r| r[0] == 1) { pronta = true; break }
        }
        ms(10);
        if pronta { pedir("FC", cru(&[0xFC]), true); }
        ms(500);
    }
}
