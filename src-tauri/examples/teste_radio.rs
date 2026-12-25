//! Teste das gravações pelo receptor 2,4 GHz no aparelho (F40), de uma vez só.
//!
//!   cargo run --example teste_radio
//!
//! Com o app fechado, sem o cabo e com o receptor direto em uma porta do computador.
//! Lê tudo e guarda em docs/dados/teste-radio-<momento>.txt. Depois, para cada alvo,
//! muda, confere e volta ao que era: brilho da luz principal, brilho da lateral, 1
//! minuto a mais no sono leve do 2,4 GHz, Scroll Lock como Pause e como Ctrl+C, e por
//! último o perfil. No fim, lê tudo de novo e compara com o começo.
//!
//! Cada gravação sai uma única vez. Na primeira divergência para e diz o que pode ter
//! ficado alterado. Não toque no teclado enquanto roda.
use akko_native_lib::barramento::{Barramento, BarramentoHid};
use akko_native_lib::canal::{self, PID_RECEPTOR, VID_AKKO};
use akko_native_lib::copia::Item;
use akko_native_lib::permitidos::modelo_certo;
use akko_native_lib::protocolo::leitura::{CMD_IDENTIFICACAO, CMD_PERFIL, CMD_SONO};
use akko_native_lib::protocolo::luz::{self, AlvoLuz};
use akko_native_lib::protocolo::perfil;
use akko_native_lib::protocolo::quadro::Quadro;
use akko_native_lib::protocolo::sono::{self, MudancaSono, Tempos};
use akko_native_lib::protocolo::tecla::{self, Matriz, VALORES_POR_PAGINA};
use akko_native_lib::relogio::RelogioReal;
use akko_native_lib::transporte::{EnvioParado, Receptor, Releitura, Transporte};
use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant, SystemTime};

const SCROLL_LOCK: u8 = 90;
const PAUSE: [u8; 4] = [0, 0, 0x48, 0];
const CTRL_C: [u8; 4] = [0, 0xE0, 6, 0];
const BRILHO: usize = 2;

type Falha = Box<dyn std::error::Error>;
type Aviso = (Instant, String);

struct Leitura {
    /// 87, 88, 91 e 84.
    simples: [Quadro; 4],
    teclas: Matriz,
}

struct Valor {
    nome: &'static str,
    quadro: Quadro,
    /// O que a releitura precisa trazer em `faixa`.
    bytes: Vec<u8>,
}

struct Alvo {
    nome: &'static str,
    como_ler: fn(u8) -> Releitura,
    faixa: Range<usize>,
    novos: Vec<Valor>,
    original: Valor,
}

struct Teste {
    t: Receptor,
    /// Momento do último envio.
    enviado: Rc<Cell<Instant>>,
    avisos: Receiver<Aviso>,
    perfil: u8,
    /// O alvo que pode não estar como era.
    alterado: Option<String>,
}

fn main() {
    let inicio = Instant::now();
    if let Err(e) = executar() {
        eprintln!("\nPAROU: {e}\nNão rode de novo sem avisar.");
        std::process::exit(1);
    }
    println!("\nTUDO CONFERIDO, e o teclado está como antes. {:.0} s.", inicio.elapsed().as_secs_f32());
}

fn executar() -> Result<(), Falha> {
    if app_aberto() {
        return Err("feche o Akko Native antes do teste; nada foi enviado".into());
    }
    let api = hidapi::HidApi::new()?;
    let vigia = BarramentoHid::default().vigia_do_cabo();
    let conhecidos: Vec<_> = canal::listar(&api).into_iter().filter(|d| d.conhecido).collect();
    if !vigia().is_empty() || conhecidos.iter().any(|d| !d.sem_fio) {
        return Err("tire o cabo do teclado; nada foi enviado".into());
    }
    let [receptor] = &conhecidos[..] else {
        return Err(format!("preciso de um receptor; encontrei {}", conhecidos.len()).into());
    };
    let enviado = Rc::new(Cell::new(Instant::now()));
    let marca = enviado.clone();
    // Consultado antes de cada envio: com o cabo ligado, nada mais vai ao receptor.
    let interromper = Rc::new(move || {
        marca.set(Instant::now());
        !vigia().is_empty()
    });
    let avisos = escutar(&api)?;
    let canal = canal::abrir(&api, receptor)?;
    println!("Coleção de avisos aberta pelo app: {}", if canal.recebe_avisos() { "sim" } else { "não" });
    let mut t = Receptor::novo(Box::new(canal), Rc::new(RelogioReal::novo()), interromper);

    let antes = ler(&mut t)?;
    let perfil = antes.simples[3][1];
    println!("\nperfil ativo: {}; Scroll Lock: {}", perfil + 1, tecla::escrever(&antes.teclas[SCROLL_LOCK as usize]));
    let arquivo = guardar(&antes)?;
    println!("Valores de antes guardados em {arquivo}");
    // Montados todos antes da primeira gravação: se um não puder voltar, nada sai.
    let alvos = alvos(&antes)?;

    let mut teste = Teste { t, enviado, avisos, perfil, alterado: None };
    if let Err(e) = teste.rodar(&alvos, &antes) {
        let estado = match &teste.alterado {
            Some(a) => format!("PODE TER FICADO ALTERADO: {a}.\nOs valores de antes estão em {arquivo}."),
            None => "Nenhum alvo ficou alterado pelo teste.".into(),
        };
        return Err(format!("{e}\n{estado}").into());
    }
    Ok(())
}

impl Teste {
    fn rodar(&mut self, alvos: &[Alvo], antes: &Leitura) -> Result<(), Falha> {
        for a in alvos {
            println!("\n{}", a.nome);
            for v in &a.novos {
                self.gravar(a, v)?;
            }
            self.gravar(a, &a.original)?;
            self.alterado = None;
        }
        println!("\nConferindo tudo de novo");
        let depois = ler(&mut self.t)?;
        if depois.simples != antes.simples || depois.teclas != antes.teclas {
            self.alterado = Some("algo além do que foi testado; compare com o arquivo".into());
            return Err("o teclado não está como no começo".into());
        }
        Ok(())
    }

    fn gravar(&mut self, a: &Alvo, v: &Valor) -> Result<(), Falha> {
        let o_que = (a.como_ler)(self.perfil);
        let inicio = Instant::now();
        self.avisos.try_iter().for_each(drop);
        if !self.t.identificado() && !modelo_certo(&self.t.consultar(CMD_IDENTIFICACAO)?) {
            return Err("não é o 5087 V3 pronto para uso".into());
        }
        let alterado = format!("{} (tentou \"{}\"; era \"{}\")", a.nome, v.nome, a.original.nome);
        match self.t.gravar(&v.quadro) {
            Ok(()) => self.alterado = Some(alterado),
            Err(EnvioParado::NadaSaiu(e)) => return Err(format!("\"{}\" não chegou a ser enviado: {e}", v.nome).into()),
            Err(EnvioParado::NaoSeSabe(e)) => {
                self.alterado = Some(alterado);
                return Err(format!("falha no envio de \"{}\", não se sabe se gravou: {e}", v.nome).into());
            }
        }
        let envio = self.enviado.get();
        let certo = |r: &Quadro| r[a.faixa.clone()] == v.bytes[..];
        let lido = self
            .t
            .reler(&o_que, |r| !certo(r))
            .map_err(|e| format!("\"{}\" FOI ENVIADO, mas não deu para conferir: {e}", v.nome))?;
        let vistos: Vec<_> = self
            .avisos
            .try_iter()
            .filter(|(q, _)| *q >= envio)
            .map(|(q, texto)| format!("\n    +{} ms {texto}", (q - envio).as_millis()))
            .collect();
        let pelo_app: Vec<_> = self.t.avisos().iter().map(|(q, e)| format!("+{} ms {:02X?}", q.as_millis(), e)).collect();
        println!(
            "  {}: {} em {:.1} s; avisos pelo app: {}; em todas as coleções: {}",
            v.nome,
            if certo(&lido) { "conferido" } else { "DIFERENTE" },
            inicio.elapsed().as_secs_f32(),
            if pelo_app.is_empty() { "nenhum".into() } else { pelo_app.join(", ") },
            if vistos.is_empty() { "nenhum".into() } else { vistos.concat() },
        );
        if !certo(&lido) {
            let (e, l) = (hex(&v.bytes), hex(&lido[a.faixa.clone()]));
            return Err(format!("\"{}\" foi enviado e a releitura trouxe outro valor: esperado {e}, lido {l}", v.nome).into());
        }
        // Pelo menos 1 s entre duas gravações do mesmo alvo.
        std::thread::sleep(Duration::from_millis(500));
        Ok(())
    }
}

fn alvos(l: &Leitura) -> Result<Vec<Alvo>, Falha> {
    let da_luz = |alvo: AlvoLuz, q: &Quadro, nome, como_ler| -> Result<Alvo, Falha> {
        let original = luz::bytes(q);
        let mut novo = original;
        novo[BRILHO] = if original[BRILHO] == 3 { 2 } else { 3 };
        if !luz::valida(alvo, &original) || !luz::valida(alvo, &novo) {
            return Err(format!("{nome}: o app não grava o valor atual com outro brilho (a luz está desligada?). Nada foi gravado").into());
        }
        let valor = |nome, b: luz::Bytes| Valor { nome, quadro: alvo.quadro(&b), bytes: b.to_vec() };
        Ok(Alvo { nome, como_ler, faixa: 1..8, novos: vec![valor("outro brilho", novo)], original: valor("brilho de antes", original) })
    };
    let [principal, lateral, q_sono, q_perfil] = &l.simples;

    let tempos = sono::tempos(q_sono).ok_or("tempos de sono desconhecidos; nada foi gravado")?;
    let leve = sono_leve(&tempos);
    let mais_um = (leve / 60 + 1) * 60;
    let novos = sono::aplicar(&tempos, &MudancaSono { radio_leve: Some(mais_um), ..Default::default() })?;
    let do_sono = |nome, t: Tempos| -> Result<Valor, Falha> {
        Ok(Valor { nome, quadro: sono::quadro(&t).ok_or("tempo fora da faixa; nada foi gravado")?, bytes: t.to_vec() })
    };

    let p = q_perfil[1];
    let do_perfil = |nome, p: u8| -> Result<Valor, Falha> {
        Ok(Valor { nome, quadro: perfil::quadro(p).ok_or("perfil fora da faixa; nada foi gravado")?, bytes: vec![p] })
    };

    let atual = l.teclas[SCROLL_LOCK as usize];
    let da_tecla = |nome, v: tecla::Valor| -> Result<Valor, Falha> {
        let quadro = tecla::quadro(p, SCROLL_LOCK, &v).filter(|_| tecla::de_macro(&v).is_none() && tecla::normal(&v) == v);
        Ok(Valor { nome, quadro: quadro.ok_or("o app não sabe gravar a função atual da Scroll Lock; nada foi gravado")?, bytes: v.to_vec() })
    };
    let byte = SCROLL_LOCK as usize % VALORES_POR_PAGINA * 4;
    Ok(vec![
        da_luz(AlvoLuz::Principal, principal, "Luz principal", |_| Releitura::Consulta(AlvoLuz::Principal.comando_de_leitura()))?,
        da_luz(AlvoLuz::Lateral, lateral, "Luz lateral", |_| Releitura::Consulta(AlvoLuz::Lateral.comando_de_leitura()))?,
        Alvo {
            nome: "Sono leve do 2,4 GHz",
            como_ler: |_| Releitura::Consulta(CMD_SONO),
            faixa: 8..16,
            novos: vec![do_sono("mais 1 minuto", novos)?],
            original: do_sono("tempo de antes", tempos)?,
        },
        Alvo {
            nome: "Scroll Lock",
            como_ler: |p| Releitura::Pagina(Item::Teclas { perfil: p }.paginas()[SCROLL_LOCK as usize / VALORES_POR_PAGINA]),
            faixa: byte..byte + 4,
            novos: vec![da_tecla("Pause", PAUSE)?, da_tecla("Ctrl+C", CTRL_C)?],
            original: da_tecla("função de antes", atual)?,
        },
        Alvo {
            nome: "Perfil ativo",
            como_ler: |_| Releitura::Consulta(CMD_PERFIL),
            faixa: 1..2,
            novos: vec![do_perfil("perfil seguinte", (p + 1) % perfil::QUANTOS)?],
            original: do_perfil("perfil de antes", p)?,
        },
    ])
}

fn sono_leve(t: &Tempos) -> u16 {
    u16::from_le_bytes([t[2], t[3]])
}

fn ler(t: &mut Receptor) -> Result<Leitura, Falha> {
    if !modelo_certo(&t.consultar(CMD_IDENTIFICACAO)?) {
        return Err("não é o 5087 V3 pronto para uso".into());
    }
    let simples = [
        t.consultar(AlvoLuz::Principal.comando_de_leitura())?,
        t.consultar(AlvoLuz::Lateral.comando_de_leitura())?,
        t.consultar(CMD_SONO)?,
        t.consultar(CMD_PERFIL)?,
    ];
    let perfil = simples[3][1];
    if perfil >= perfil::QUANTOS {
        return Err(format!("perfil fora da faixa: {perfil}").into());
    }
    let item = Item::Teclas { perfil };
    let mut b = vec![];
    for pedido in item.paginas() {
        b.extend(t.ler_pagina(&pedido)?);
    }
    item.conferir(&b)?;
    Ok(Leitura { simples, teclas: tecla::matriz(&b).ok_or("leitura das teclas incompleta")? })
}

fn guardar(l: &Leitura) -> Result<String, Falha> {
    let momento = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH)?.as_secs();
    let arquivo = format!("{}/../docs/dados/teste-radio-{momento}.txt", env!("CARGO_MANIFEST_DIR"));
    let simples = l.simples.iter().map(|q| hex(q) + "\n");
    let teclas = l.teclas.chunks(VALORES_POR_PAGINA).map(|p| hex(&p.concat()) + "\n");
    let texto: String = simples.chain(teclas).collect();
    std::fs::File::create_new(&arquivo).and_then(|mut f| std::io::Write::write_all(&mut f, texto.as_bytes()))?;
    Ok(arquivo)
}

/// Só escuta, em todas as coleções do receptor menos a dos comandos e as de teclado e
/// mouse: o que a pessoa digita não passa por aqui.
fn escutar(api: &hidapi::HidApi) -> Result<Receiver<Aviso>, Falha> {
    let mut abertas = vec![];
    println!("Coleções do receptor:");
    for d in api.device_list().filter(|d| (d.vendor_id(), d.product_id()) == (VID_AKKO, PID_RECEPTOR)) {
        let nome = format!("{:04X}/{:02X} interface {}", d.usage_page(), d.usage(), d.interface_number());
        let pulada = matches!((d.usage_page(), d.usage()), (1, 1 | 2 | 6 | 7) | (0xFFFF, 2));
        let aberta = if pulada { None } else { api.open_path(d.path()).ok() };
        println!("  {nome}: {}", match (pulada, &aberta) { (true, _) => "não escutada", (_, Some(_)) => "escutada", _ => "não abriu" });
        abertas.extend(aberta.map(|a| (nome, a)));
    }
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let mut b = [0u8; 65];
        loop {
            for (nome, d) in &abertas {
                while let Ok(n @ 1..) = d.read_timeout(&mut b, 0) {
                    if tx.send((Instant::now(), format!("{nome}: {}", hex(&b[..n.min(6)])))).is_err() {
                        return;
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    });
    Ok(rx)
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

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02X}")).collect::<Vec<_>>().join(" ")
}
