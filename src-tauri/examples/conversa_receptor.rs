//! Diagnóstico somente leitura: que sequência derruba o receptor do USB?
//! Uso, com o app fechado e sem cabo: conversa_receptor <vezes> <passos...>
//! Passos: s = envia F7; g = lê; c = envia FC; k = envia F6 0A; i = envia 8F; wN = espera N ms;
//!         a = abre o canal; f = fecha.
//! Repete os passos e, no fim ou no primeiro erro, observa o USB por 4 s.
use akko_native_lib::canal::{self, Canal, CanalHid};
use akko_native_lib::protocolo::quadro::{Checksum, Quadro, montar};
use std::{thread::sleep, time::{Duration, Instant}};

fn cru(b: &[u8]) -> Quadro {
    let mut q = [0u8; 64];
    q[..b.len()].copy_from_slice(b);
    q
}

fn main() {
    let mut args = std::env::args().skip(1);
    let vezes: usize = args.next().and_then(|v| v.parse().ok()).expect("vezes");
    let passos: Vec<String> = args.collect();
    let mut api = hidapi::HidApi::new().expect("hidapi");
    if std::env::var_os("APOS_QUEDA").is_some() {
        // Com o app aberto: espera ele derrubar o receptor e usa o intervalo até a próxima tentativa.
        let ate = Instant::now() + Duration::from_secs(80);
        for esperado in [false, true] {
            while canal::listar(&api).iter().any(|x| x.sem_fio) != esperado {
                if Instant::now() > ate {
                    return println!("nenhuma queda em 80 s: nada enviado");
                }
                sleep(Duration::from_millis(100));
                api.refresh_devices().expect("enumerar");
            }
        }
        sleep(Duration::from_secs(3));
        api.refresh_devices().expect("enumerar");
    }
    let lista = canal::listar(&api);
    if lista.iter().any(|d| d.conhecido && !d.sem_fio) {
        return println!("há um cabo ligado: nada enviado");
    }
    let Some(d) = lista.into_iter().find(|d| d.conhecido && d.sem_fio) else { return println!("receptor ausente") };
    let mut c: Option<CanalHid> = Some(canal::abrir(&api, &d).expect("abrir"));
    let t = Instant::now();
    let (mut lidas, mut enviadas) = (0, 0);
    let mut ultima = String::new();
    'fora: for n in 0..vezes {
        for p in &passos {
            let r = match (p.as_str(), &c) {
                ("a", _) => {
                    c = canal::abrir(&api, &d).ok();
                    continue;
                }
                ("f", _) => {
                    c = None;
                    continue;
                }
                (w, _) if w.starts_with('w') => {
                    sleep(Duration::from_millis(w[1..].parse().expect("ms")));
                    continue;
                }
                (_, None) => panic!("fechado"),
                ("g", Some(k)) => k.ler().map(|q| {
                    lidas += 1;
                    let texto = format!("{:02X?}", &q[..9]);
                    if texto != ultima {
                        println!("{:6} ms leitura {lidas}: {texto}", t.elapsed().as_millis());
                        ultima = texto;
                    }
                }),
                (e, Some(k)) => {
                    enviadas += 1;
                    k.enviar(&match e {
                        "s" => cru(&[0xF7]),
                        "c" => cru(&[0xFC]),
                        "k" => cru(&[0xF6, 0x0A]),
                        "i" => montar(0x8F, &[], Checksum::Bit7),
                        _ => panic!("passo {e}"),
                    })
                }
            };
            if let Err(e) = r {
                println!("{:6} ms ERRO em '{p}', volta {}: {e}", t.elapsed().as_millis(), n + 1);
                break 'fora;
            }
        }
    }
    println!("{:6} ms fim: {enviadas} envios, {lidas} leituras", t.elapsed().as_millis());
    let mut presente = true;
    let fim = Instant::now();
    while fim.elapsed() < Duration::from_secs(4) {
        api.refresh_devices().expect("enumerar");
        let agora = canal::listar(&api).iter().any(|x| x.sem_fio);
        if agora != presente {
            println!("{:6} ms receptor {}", t.elapsed().as_millis(), if agora { "VOLTOU" } else { "CAIU" });
            presente = agora;
        }
        sleep(Duration::from_millis(100));
    }
}
