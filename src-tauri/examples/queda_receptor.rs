//! Diagnóstico somente leitura: o que faz o receptor cair do USB?
//! Uso, com o app fechado e sem cabo: queda_receptor <abrir|uma|enviar|fechar|repetir> [intervalo ms]
//!   abrir: só abre o canal; uma: um F7 lido; enviar: um F7 sem ler;
//!   fechar: F7 lido abrindo e fechando a cada vez; repetir: F7 com o canal aberto.
use akko_native_lib::canal::{self, Canal, CanalHid};
use std::{thread::sleep, time::{Duration, Instant}};

fn main() {
    let modo = std::env::args().nth(1).expect("modo");
    let intervalo: u64 = std::env::args().nth(2).map_or(2000, |s| s.parse().expect("ms"));
    let mut api = hidapi::HidApi::new().expect("hidapi");
    let t = Instant::now();
    let lista = canal::listar(&api);
    if lista.iter().any(|d| d.conhecido && !d.sem_fio) { println!("há um cabo ligado: nada enviado"); return }
    let Some(d) = lista.into_iter().find(|d| d.conhecido && d.sem_fio) else { println!("receptor ausente"); return };
    let mut f7 = [0u8; 64]; f7[0] = 0xF7;
    let mut c: Option<CanalHid> = Some(canal::abrir(&api, &d).expect("abrir"));
    println!("{:6} ms aberto", t.elapsed().as_millis());
    let mut enviados = 0;
    let mut proximo = t.elapsed();
    let mut presente = true;
    while t.elapsed() < Duration::from_secs(13) {
        let pode = match modo.as_str() { "abrir" => false, "uma" | "enviar" => enviados == 0, _ => true };
        if pode && presente && t.elapsed() >= proximo {
            if c.is_none() { c = canal::abrir(&api, &d).map_err(|e| println!("abrir: {e}")).ok(); }
            if let Some(k) = &c {
                enviados += 1;
                let r = k.enviar(&f7).and_then(|_| { sleep(Duration::from_millis(10)); if modo == "enviar" { Ok([0; 64]) } else { k.ler() } });
                match r {
                    Ok(r) => println!("{:6} ms F7 nº {enviados}: {:02X?}", t.elapsed().as_millis(), &r[..9]),
                    Err(e) => println!("{:6} ms F7 nº {enviados}: {e}", t.elapsed().as_millis()),
                }
            }
            if modo == "fechar" { c = None; }
            proximo = t.elapsed() + Duration::from_millis(intervalo);
        }
        sleep(Duration::from_millis(200));
        api.refresh_devices().expect("enumerar");
        let agora = canal::listar(&api).iter().any(|x| x.sem_fio);
        if agora != presente { println!("{:6} ms receptor {}", t.elapsed().as_millis(), if agora { "VOLTOU" } else { "CAIU" }); presente = agora; if !agora { c = None; } }
    }
    println!("fim: {}", if presente { "presente" } else { "ausente" });
}
