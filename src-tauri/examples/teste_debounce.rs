//! Teste da resposta das teclas (debounce) no aparelho (F35), pelo cabo ou pelo receptor.
//!
//!   cargo run --example teste_debounce -- ler
//!   cargo run --example teste_debounce -- testar
//!
//! Com o app fechado. Se o cabo estiver ligado, usa o cabo e nem abre o receptor. `ler`
//! só lê. `testar` guarda os valores em docs/dados/teste-debounce-<momento>.txt, grava o
//! mesmo valor, grava 1 (ou 2, se já era 1) e volta ao de antes, conferindo cada passo.
//! As duas luzes, o sono e o perfil são lidos antes e depois: nada pode mudar neles.
//!
//! Cada gravação sai uma única vez. Na primeira divergência para e diz o que pode ter
//! ficado alterado. Não toque no teclado enquanto roda.
use akko_native_lib::barramento::{Barramento, BarramentoHid};
use akko_native_lib::canal;
use akko_native_lib::permitidos::modelo_certo;
use akko_native_lib::protocolo::debounce;
use akko_native_lib::protocolo::leitura::{
    CMD_DEBOUNCE, CMD_IDENTIFICACAO, CMD_LUZ_LATERAL, CMD_LUZ_PRINCIPAL, CMD_PERFIL, CMD_SONO,
};
use akko_native_lib::protocolo::quadro::Quadro;
use akko_native_lib::relogio::RelogioReal;
use akko_native_lib::transporte::{Cabo, EnvioParado, Receptor, Releitura, Transporte};
use std::rc::Rc;
use std::time::{Duration, SystemTime};

const RESTO: [(u8, &str); 4] =
    [(CMD_LUZ_PRINCIPAL, "luz principal"), (CMD_LUZ_LATERAL, "luz lateral"), (CMD_SONO, "sono"), (CMD_PERFIL, "perfil")];

type Falha = Box<dyn std::error::Error>;

enum Ligacao {
    Cabo(Cabo),
    Receptor(Receptor),
}

impl Ligacao {
    fn consultar(&mut self, comando: u8) -> Result<Quadro, Falha> {
        Ok(match self {
            Self::Cabo(t) => t.consultar(comando)?,
            Self::Receptor(t) => t.consultar(comando)?,
        })
    }

    fn gravar(&mut self, q: &Quadro) -> Result<(), EnvioParado> {
        match self {
            Self::Cabo(t) => t.gravar(q).map_err(EnvioParado::de),
            Self::Receptor(t) => t.gravar(q),
        }
    }

    fn reler(&mut self, antigo: impl Fn(&Quadro) -> bool) -> Result<Quadro, Falha> {
        let o_que = Releitura::Consulta(CMD_DEBOUNCE);
        Ok(match self {
            Self::Cabo(t) => t.reler(&o_que, antigo)?,
            Self::Receptor(t) => t.reler(&o_que, antigo)?,
        })
    }

    fn conferir_modelo(&mut self) -> Result<(), Falha> {
        if modelo_certo(&self.consultar(CMD_IDENTIFICACAO)?) { Ok(()) } else { Err("não é o 5087 V3 pronto para uso".into()) }
    }
}

struct Leitura {
    debounce: Quadro,
    /// Na ordem de `RESTO`.
    resto: [Quadro; 4],
}

struct Teste {
    t: Ligacao,
    original: u8,
    /// Valor enviado, se o teclado pode não estar como era.
    alterado: Option<u8>,
}

fn main() {
    if let Err(e) = executar() {
        eprintln!("\nPAROU: {e}\nNão rode de novo sem avisar.");
        std::process::exit(1);
    }
}

fn executar() -> Result<(), Falha> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let testar = match &args[..] {
        [p] if p == "ler" => false,
        [p] if p == "testar" => true,
        _ => return Err("use: ler | testar; nada foi enviado".into()),
    };
    if app_aberto() {
        return Err("feche o Akko Native antes do teste; nada foi enviado".into());
    }
    let mut t = ligar()?;
    let antes = ler(&mut t)?;
    let original = debounce::valor(&antes.debounce);
    println!("resposta das teclas: {}\n  {}", original.map_or("DESCONHECIDA".into(), |v| v.to_string()), hex(&antes.debounce));
    for ((_, nome), q) in RESTO.iter().zip(&antes.resto) {
        println!("{nome}: {}", hex(&q[..16]));
    }
    if !testar {
        println!("\nSó leitura: nada foi gravado.");
        return Ok(());
    }
    let original = original.ok_or("o teclado informou algo que o app não conhece; nada foi gravado")?;
    let arquivo = guardar(&antes)?;
    println!("Valores de antes guardados em {arquivo}\n");

    let mut teste = Teste { t, original, alterado: None };
    if let Err(e) = teste.rodar(&antes) {
        let estado = match teste.alterado {
            Some(v) => format!(
                "PODE TER FICADO ALTERADO: a resposta das teclas (enviado {v}; era {original}).\nOs valores de antes estão em {arquivo}."
            ),
            None => "A resposta das teclas não ficou alterada pelo teste.".into(),
        };
        return Err(format!("{e}\n{estado}").into());
    }
    println!("\nTUDO CONFERIDO, e o teclado está como antes.");
    Ok(())
}

fn ligar() -> Result<Ligacao, Falha> {
    let api = hidapi::HidApi::new()?;
    let vigia = BarramentoHid::default().vigia_do_cabo();
    let conhecidos: Vec<_> = canal::listar(&api).into_iter().filter(|d| d.conhecido).collect();
    let (receptores, cabos): (Vec<_>, Vec<_>) = conhecidos.into_iter().partition(|d| d.sem_fio);
    let relogio = Rc::new(RelogioReal::novo());
    match (&cabos[..], &receptores[..]) {
        ([cabo], _) => {
            println!("Pelo cabo.");
            Ok(Ligacao::Cabo(Cabo::novo(Box::new(canal::abrir(&api, cabo)?), relogio, Rc::new(|| false))))
        }
        ([], _) if !vigia().is_empty() => Err("o cabo está ligado, mas o teclado não abriu por ele; nada foi enviado".into()),
        ([], [receptor]) => {
            println!("Pelo receptor.");
            // Consultado antes de cada envio: com o cabo ligado, nada mais vai ao receptor.
            let interromper = Rc::new(move || !vigia().is_empty());
            Ok(Ligacao::Receptor(Receptor::novo(Box::new(canal::abrir(&api, receptor)?), relogio, interromper)))
        }
        _ => Err(format!(
            "preciso de um teclado no cabo ou de um receptor; encontrei {} e {}; nada foi enviado",
            cabos.len(),
            receptores.len()
        )
        .into()),
    }
}

impl Teste {
    fn rodar(&mut self, antes: &Leitura) -> Result<(), Falha> {
        self.gravar("o mesmo valor", self.original)?;
        self.gravar("outro valor", if self.original == 1 { 2 } else { 1 })?;
        self.gravar("o valor de antes", self.original)?;
        println!("\nConferindo tudo de novo");
        let depois = ler(&mut self.t)?;
        let mudou: Vec<_> = RESTO
            .iter()
            .zip(antes.resto.iter().zip(&depois.resto))
            .filter(|(_, (a, d))| a != d)
            .map(|((_, nome), (a, d))| format!("{nome}: era {}, agora {}", hex(&a[..16]), hex(&d[..16])))
            .collect();
        if !mudou.is_empty() {
            return Err(format!("MUDOU ALGO QUE O TESTE NÃO GRAVOU. {}", mudou.join("; ")).into());
        }
        if depois.debounce != antes.debounce {
            self.alterado = Some(self.original);
            return Err(format!("a resposta das teclas não está como no começo: {}", hex(&depois.debounce)).into());
        }
        Ok(())
    }

    fn gravar(&mut self, nome: &str, valor: u8) -> Result<(), Falha> {
        let quadro = debounce::quadro(valor).ok_or("valor fora da faixa")?;
        self.t.conferir_modelo()?;
        match self.t.gravar(&quadro) {
            Ok(()) => self.alterado = Some(valor),
            Err(EnvioParado::NadaSaiu(e)) => return Err(format!("{nome} ({valor}) não chegou a ser enviado: {e}").into()),
            Err(EnvioParado::NaoSeSabe(e)) => {
                self.alterado = Some(valor);
                return Err(format!("falha no envio de {nome} ({valor}), não se sabe se gravou: {e}").into());
            }
        }
        let certo = |q: &Quadro| debounce::valor(q) == Some(valor);
        let lido = self
            .t
            .reler(|q| !certo(q))
            .map_err(|e| format!("{nome} ({valor}) FOI ENVIADO, mas não deu para conferir: {e}"))?;
        if !certo(&lido) {
            return Err(format!("{nome} ({valor}) foi enviado e a releitura trouxe outra coisa: {}", hex(&lido)).into());
        }
        println!("  {nome}: {valor}, conferido");
        if valor == self.original {
            self.alterado = None;
        }
        // Pelo menos 1 s entre duas gravações.
        std::thread::sleep(Duration::from_millis(500));
        Ok(())
    }
}

fn ler(t: &mut Ligacao) -> Result<Leitura, Falha> {
    t.conferir_modelo()?;
    let debounce = t.consultar(CMD_DEBOUNCE)?;
    let mut resto = [[0; 64]; 4];
    for (q, (comando, _)) in resto.iter_mut().zip(RESTO) {
        *q = t.consultar(comando)?;
    }
    Ok(Leitura { debounce, resto })
}

fn guardar(l: &Leitura) -> Result<String, Falha> {
    let momento = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH)?.as_secs();
    let arquivo = format!("{}/../docs/dados/teste-debounce-{momento}.txt", env!("CARGO_MANIFEST_DIR"));
    let texto: String = std::iter::once(&l.debounce).chain(&l.resto).map(|q| hex(q) + "\n").collect();
    std::fs::File::create_new(&arquivo).and_then(|mut f| std::io::Write::write_all(&mut f, texto.as_bytes()))?;
    Ok(arquivo)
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
