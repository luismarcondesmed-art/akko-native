//! Diagnóstico somente leitura: lista as interfaces e pergunta a identificação.
use akko_native_lib::canal::{self, Canal};
use akko_native_lib::protocolo::quadro::{Checksum, montar};
use std::{thread::sleep, time::Duration};

fn main() {
    let api = hidapi::HidApi::new().expect("hidapi");
    for d in api.device_list().filter(|d| [canal::VID_AKKO, canal::VID_AKKO_NOVO].contains(&d.vendor_id())) {
        println!(
            "{:04X}:{:04X} v{:04X} if={} up={:04X} u={:02X} {:?}",
            d.vendor_id(), d.product_id(), d.release_number(), d.interface_number(), d.usage_page(), d.usage(), d.product_string()
        );
    }
    let lista = canal::listar(&api);
    let ha_cabo = lista.iter().any(|d| d.conhecido && !d.sem_fio);
    for d in lista {
        println!("\n== {} {:04X}:{:04X} sem_fio={}", d.nome, d.vid, d.pid, d.sem_fio);
        if !d.conhecido || (d.sem_fio && ha_cabo) {
            println!("nada enviado: outro produto, ou receptor com o cabo ligado");
            continue;
        }
        let c = match canal::abrir(&api, &d) {
            Ok(c) => c,
            Err(e) => { println!("abrir: {e}"); continue }
        };
        // O receptor só recebe a consulta de status, atendida por ele mesmo.
        let mut consultas: Vec<Vec<u8>> = vec![];
        if d.sem_fio {
            consultas.push(vec![0xF7]);
        } else {
            for c in [0x8F, 0x80, 0x84, 0x83, 0x85, 0x86, 0x87, 0x88, 0x89, 0x91, 0x97] { consultas.push(vec![c]); }
            for p in 0..8 { consultas.push(vec![0x8A, 0, 0xFF, p]); }
            for p in 0..8 { consultas.push(vec![0x90, 0, 0, 0xFF, p]); }
            for p in 0..6 { consultas.push(vec![0x8C, 0, 0xFF, p]); }
        }
        for q in &consultas {
            if let Err(e) = c.enviar(&montar(q[0], &q[1..], Checksum::Bit7)) { println!("{q:02X?} envio: {e}"); continue }
            sleep(Duration::from_millis(30));
            match c.ler() {
                Ok(r) => println!("{} | {}", hex(q), hex(&r)),
                Err(e) => println!("{q:02X?} leitura: {e}"),
            }
        }
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02X}")).collect::<Vec<_>>().join(" ")
}
