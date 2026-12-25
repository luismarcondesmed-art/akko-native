//! Diagnóstico: o receptor continua presente enquanto é consultado?
//! Uso: cargo run --example estabilidade_receptor -- enumerar|com-checksum|sem-checksum|sem-enumerar
//! Só envia F7 (status), atendido pelo próprio receptor.
use akko_native_lib::canal::{self, Canal, Dispositivo};
use akko_native_lib::protocolo::quadro::{Checksum, montar};
use std::{thread::sleep, time::{Duration, Instant}};

fn main() {
    let modo = std::env::args().nth(1).expect("informe o modo");
    let mut api = hidapi::HidApi::new().expect("hidapi");
    let inicio = Instant::now();
    let mut aberto: Option<(Dispositivo, canal::CanalHid)> = None;
    for _ in 0..12 {
        // No modo sem-enumerar vale a lista do início, enquanto o canal estiver aberto.
        if modo != "sem-enumerar" || aberto.is_none() { api.refresh_devices().expect("enumerar"); }
        let achado = canal::listar(&api).into_iter().find(|d| d.sem_fio);
        let t = inicio.elapsed().as_secs_f32();
        let Some(d) = achado else {
            println!("{t:5.1}s receptor AUSENTE");
            aberto = None;
            sleep(Duration::from_secs(2));
            continue;
        };
        if modo == "enumerar" {
            println!("{t:5.1}s presente");
        } else {
            if aberto.is_none() {
                aberto = canal::abrir(&api, &d).map_err(|e| println!("{t:5.1}s abrir: {e}")).ok().map(|c| (d, c));
            }
            if let Some((_, c)) = &aberto {
                let mut q = montar(0xF7, &[], Checksum::Bit7);
                if modo == "sem-checksum" { q[7] = 0; }
                let r = c.enviar(&q).and_then(|_| { sleep(Duration::from_millis(10)); c.ler() });
                match r {
                    Ok(r) => println!("{t:5.1}s {:02X?}", &r[..9]),
                    Err(e) => { println!("{t:5.1}s erro: {e}"); aberto = None; }
                }
            }
        }
        sleep(Duration::from_secs(2));
    }
}
