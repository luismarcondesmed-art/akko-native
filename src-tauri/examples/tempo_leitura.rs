//! Diagnóstico: quanto demora ler o painel pelo receptor, e quantas consultas falham.
//! Uso: cargo run --example tempo_leitura -- 10
//! Só lê (`8F 87 88 91 84 89 86 80`). Feche o app antes. Não roda com o cabo ligado.
use akko_native_lib::canal;
use akko_native_lib::relogio::RelogioReal;
use akko_native_lib::transporte::{Receptor, Transporte};
use std::{rc::Rc, thread::sleep, time::{Duration, Instant}};

const COMANDOS: [u8; 8] = [0x8F, 0x87, 0x88, 0x91, 0x84, 0x89, 0x86, 0x80];

fn main() {
    let vezes: usize = std::env::args().nth(1).and_then(|n| n.parse().ok()).unwrap_or(5);
    let api = hidapi::HidApi::new().expect("hidapi");
    let lista = canal::listar(&api);
    assert!(lista.iter().all(|d| d.sem_fio), "tire o cabo antes");
    let d = lista.into_iter().next().expect("nenhum receptor");
    let mut primeira = None;
    for n in 1..=vezes {
        // Um canal novo a cada vez, como ao abrir o app.
        let canal = canal::abrir(&api, &d).expect("abrir");
        let mut r = Receptor::novo(Box::new(canal), Rc::new(RelogioReal::novo()), Rc::new(|| false));
        let inicio = Instant::now();
        println!("status {:?}", r.status().map(|s| (s.radio_pronto, s.teclado_ausente(), s.bateria)));
        let lido: Vec<_> = COMANDOS.iter().map(|c| r.consultar(*c)).collect();
        let falhas: Vec<_> = lido.iter().filter_map(|l| l.as_ref().err().map(ToString::to_string)).collect();
        let valores: Vec<_> = lido.into_iter().map(Result::ok).collect();
        let igual = *primeira.get_or_insert_with(|| valores.clone()) == valores;
        println!("{n}: {:.2} s, falhas {falhas:?}, igual à primeira: {igual}", inicio.elapsed().as_secs_f32());
        if !falhas.is_empty() {
            break;
        }
        sleep(Duration::from_secs(1));
    }
}
