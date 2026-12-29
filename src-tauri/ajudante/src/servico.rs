//! Serviço do Windows que destrava o receptor sozinho, com ou sem o app aberto. Não
//! recebe dado nenhum: só o aviso de que vale conferir agora.
use crate::{receptor, troca, utf16};
use std::io::Write;
use std::sync::OnceLock;
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_FILE_NOT_FOUND, ERROR_CALL_NOT_IMPLEMENTED, ERROR_SERVICE_ALREADY_RUNNING, ERROR_SERVICE_EXISTS, GetLastError, NO_ERROR};
use windows_sys::Win32::System::Services::*;

const NOME: &str = "AkkoNativeAjudante";
pub const HISTORICO: &str = "historico-ajudante.txt";
/// Se o serviço cair, o Windows o abre de novo depois disto.
const REABRIR_EM_MS: u32 = 10_000;
const ESQUECER_QUEDAS_EM_S: u32 = 24 * 60 * 60;
/// O app pede para conferir depois de uma recusa do receptor.
const CONFERIR: u32 = 128;
const A_CADA: Duration = Duration::from_secs(60);
/// Ao acordar, o USB ainda está se refazendo.
const AO_ACORDAR: Duration = Duration::from_secs(3);
const ENTRE_REINICIOS: Duration = Duration::from_secs(60);
/// Se reiniciar não resolve, insistir só cortaria a digitação.
const REINICIOS_SEM_MELHORA: u32 = 3;
const RETOMADA: u32 = 0x12; // PBT_APMRESUMEAUTOMATIC

enum Aviso {
    Conferir,
    Acordou,
    Parar,
}

static AVISOS: OnceLock<Sender<Aviso>> = OnceLock::new();

/// Chamado pelo Windows. Só volta quando o serviço para.
pub fn rodar() -> Result<(), u32> {
    let nome = utf16(NOME);
    let tabela = [
        SERVICE_TABLE_ENTRYW { lpServiceName: nome.as_ptr().cast_mut(), lpServiceProc: Some(principal) },
        SERVICE_TABLE_ENTRYW::default(),
    ];
    // SAFETY: a tabela termina em nulo e vale durante a chamada, que só volta no fim.
    if unsafe { StartServiceCtrlDispatcherW(tabela.as_ptr()) } == 0 { Err(erro()) } else { Ok(()) }
}

fn erro() -> u32 {
    // SAFETY: sem parâmetros.
    unsafe { GetLastError() }
}

unsafe extern "system" fn principal(_: u32, _: *mut windows_sys::core::PWSTR) {
    let (tx, rx) = channel();
    let _ = AVISOS.set(tx);
    let nome = utf16(NOME);
    // SAFETY: `nome` termina em zero, e `ao_avisar` vale até o processo acabar.
    let h = unsafe { RegisterServiceCtrlHandlerExW(nome.as_ptr(), Some(ao_avisar), std::ptr::null()) };
    if h.is_null() {
        return;
    }
    let informar = |estado| {
        let s = SERVICE_STATUS {
            dwServiceType: SERVICE_WIN32_OWN_PROCESS,
            dwCurrentState: estado,
            dwControlsAccepted: if estado == SERVICE_RUNNING { SERVICE_ACCEPT_STOP | SERVICE_ACCEPT_SHUTDOWN | SERVICE_ACCEPT_POWEREVENT } else { 0 },
            ..Default::default()
        };
        // SAFETY: `h` é deste serviço, e `s` vale durante a chamada.
        unsafe { SetServiceStatus(h, &s) };
    };
    informar(SERVICE_RUNNING);
    if let Ok(p) = crate::pasta_do_programa() {
        troca::limpar(&p);
    }
    anotar(&format!("serviço iniciado, versão {}", env!("CARGO_PKG_VERSION")));
    let mut vigia = Vigia::default();
    vigia.conferir(false);
    loop {
        match rx.recv_timeout(A_CADA) {
            Ok(Aviso::Conferir) => vigia.conferir(true),
            Ok(Aviso::Acordou) => {
                anotar("o computador acordou");
                std::thread::sleep(AO_ACORDAR);
                vigia.conferir(false);
            }
            Err(RecvTimeoutError::Timeout) => vigia.conferir(false),
            Ok(Aviso::Parar) | Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    anotar("serviço parado");
    informar(SERVICE_STOPPED);
}

unsafe extern "system" fn ao_avisar(controle: u32, evento: u32, _: *mut core::ffi::c_void, _: *mut core::ffi::c_void) -> u32 {
    let aviso = match controle {
        SERVICE_CONTROL_STOP | SERVICE_CONTROL_SHUTDOWN => Aviso::Parar,
        SERVICE_CONTROL_POWEREVENT if evento == RETOMADA => Aviso::Acordou,
        CONFERIR => Aviso::Conferir,
        SERVICE_CONTROL_INTERROGATE | SERVICE_CONTROL_POWEREVENT => return NO_ERROR,
        _ => return ERROR_CALL_NOT_IMPLEMENTED,
    };
    if let Some(tx) = AVISOS.get() {
        let _ = tx.send(aviso);
    }
    NO_ERROR
}

#[derive(Default)]
struct Vigia {
    ultimo: Option<Instant>,
    sem_melhora: u32,
    /// O que foi visto na última conferência.
    vista: Option<Vista>,
}

#[derive(Clone, Copy, PartialEq)]
enum Vista {
    Ausente,
    Bem,
    Travado,
}

impl Vigia {
    /// `pedido`: o app viu recusas ao enviar, que a leitura pode não mostrar.
    fn conferir(&mut self, pedido: bool) {
        let Some(r) = receptor::procurar() else {
            self.ver(Vista::Ausente);
            // Foi retirado: o próximo começa do zero.
            self.sem_melhora = 0;
            return;
        };
        let travado = r.travado();
        self.ver(if travado { Vista::Travado } else { Vista::Bem });
        if !travado && !pedido {
            self.sem_melhora = 0;
            return;
        }
        if !self.pode_reiniciar(Instant::now()) {
            return;
        }
        let causa = if travado { "o receptor não respondia" } else { "o app avisou que o receptor recusou envios" };
        let fim = match r.reiniciar() {
            Ok(()) => "porta USB reiniciada".into(),
            Err(e) => format!("não foi possível reiniciar a porta USB (erro {e})"),
        };
        anotar(&format!("{causa}: {fim}"));
    }

    /// Só as mudanças vão para o histórico.
    fn ver(&mut self, v: Vista) {
        if self.vista.replace(v) != Some(v) {
            anotar(match v {
                Vista::Ausente => "sem receptor para cuidar: fora do USB, num hub ou com o teclado no cabo",
                Vista::Bem => "o receptor está respondendo",
                Vista::Travado => "o receptor travou",
            });
        }
    }

    fn pode_reiniciar(&mut self, agora: Instant) -> bool {
        if self.sem_melhora >= REINICIOS_SEM_MELHORA || self.ultimo.is_some_and(|u| agora - u < ENTRE_REINICIOS) {
            return false;
        }
        self.ultimo = Some(agora);
        self.sem_melhora += 1;
        true
    }
}

/// Na pasta do programa, onde só administradores escrevem.
pub fn anotar(texto: &str) {
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    let mut t = Default::default();
    // SAFETY: `t` é válido para escrita durante a chamada.
    unsafe { GetLocalTime(&mut t) };
    let Ok(pasta) = crate::pasta_do_programa() else { return };
    let caminho = pasta.join(HISTORICO);
    let grande = std::fs::metadata(&caminho).is_ok_and(|m| m.len() > 100_000);
    let mut como = std::fs::OpenOptions::new();
    como.create(true).write(true);
    if grande { como.truncate(true) } else { como.append(true) };
    if let Ok(mut f) = como.open(caminho) {
        let _ = writeln!(f, "{:04}-{:02}-{:02} {:02}h{:02}m{:02}  {texto}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond);
    }
}

struct Alca(SC_HANDLE);

impl Drop for Alca {
    fn drop(&mut self) {
        // SAFETY: aberta uma vez e fechada só aqui.
        unsafe { CloseServiceHandle(self.0) };
    }
}

fn alca(h: SC_HANDLE) -> Result<Alca, u32> {
    if h.is_null() { Err(erro()) } else { Ok(Alca(h)) }
}

fn gerente(acesso: u32) -> Result<Alca, u32> {
    // SAFETY: nulos são este computador e a base padrão.
    alca(unsafe { OpenSCManagerW(std::ptr::null(), std::ptr::null(), acesso) })
}

fn abrir(acesso: u32) -> Result<Alca, u32> {
    let (g, nome) = (gerente(SC_MANAGER_CONNECT)?, utf16(NOME));
    // SAFETY: `g` está aberta, e `nome` termina em zero.
    alca(unsafe { OpenServiceW(g.0, nome.as_ptr(), acesso) })
}

/// Cria, se ainda não existe, e inicia.
pub fn instalar() -> Result<(), u32> {
    let exe = std::env::current_exe().map_err(|_| ERROR_FILE_NOT_FOUND)?;
    // Em outra pasta, qualquer programa poderia pôr outro executável no lugar deste, e ele
    // rodaria com todas as permissões. O app funciona sem o serviço.
    if !std::env::var_os("ProgramFiles").is_some_and(|p| exe.starts_with(p)) {
        return Err(ERROR_ACCESS_DENIED);
    }
    // As aspas são obrigatórias: sem elas o Windows tentaria "C:\Program.exe".
    let comando = utf16(format!("\"{}\" servico", exe.display()));
    let (nome, titulo) = (utf16(NOME), utf16("Akko Native: receptor sem fio"));
    let g = gerente(SC_MANAGER_CONNECT | SC_MANAGER_CREATE_SERVICE)?;
    // SAFETY: textos terminados em zero, vivos durante a chamada; os nulos são opcionais.
    let criado = alca(unsafe {
        CreateServiceW(
            g.0, nome.as_ptr(), titulo.as_ptr(), SERVICE_ALL_ACCESS, SERVICE_WIN32_OWN_PROCESS, SERVICE_AUTO_START, SERVICE_ERROR_NORMAL,
            comando.as_ptr(), std::ptr::null(), std::ptr::null_mut(), std::ptr::null(), std::ptr::null(), std::ptr::null(),
        )
    });
    let s = match criado {
        Err(ERROR_SERVICE_EXISTS) => {
            let s = abrir(SERVICE_ALL_ACCESS)?;
            // SAFETY: como acima. A pasta pode ter mudado.
            unsafe {
                ChangeServiceConfigW(
                    s.0, SERVICE_NO_CHANGE, SERVICE_AUTO_START, SERVICE_NO_CHANGE, comando.as_ptr(), std::ptr::null(),
                    std::ptr::null_mut(), std::ptr::null(), std::ptr::null(), std::ptr::null(), titulo.as_ptr(),
                )
            };
            s
        }
        r => r?,
    };
    let mut texto = utf16("Reinicia a conexão do receptor sem fio Akko quando ele para de responder ao computador. Sem ele, o LED do Caps Lock e o app podem parar até o receptor ser religado.");
    let descricao = SERVICE_DESCRIPTIONW { lpDescription: texto.as_mut_ptr() };
    let mut acoes = [SC_ACTION { Type: SC_ACTION_RESTART, Delay: REABRIR_EM_MS }; 3];
    let quedas = SERVICE_FAILURE_ACTIONSW {
        dwResetPeriod: ESQUECER_QUEDAS_EM_S,
        cActions: acoes.len() as u32,
        lpsaActions: acoes.as_mut_ptr(),
        ..Default::default()
    };
    // SAFETY: `s` está aberta, e a descrição e as ações valem durante a chamada.
    unsafe {
        ChangeServiceConfig2W(s.0, SERVICE_CONFIG_FAILURE_ACTIONS, (&raw const quedas).cast());
        ChangeServiceConfig2W(s.0, SERVICE_CONFIG_DESCRIPTION, (&raw const descricao).cast());
        if StartServiceW(s.0, 0, std::ptr::null()) == 0 {
            let e = GetLastError();
            return if e == ERROR_SERVICE_ALREADY_RUNNING { Ok(()) } else { Err(e) };
        }
    }
    Ok(())
}

/// Espera parar, até 10 s. Falso se não há serviço ou se ele não parou.
pub fn parar() -> bool {
    let Ok(s) = abrir(SERVICE_STOP | SERVICE_QUERY_STATUS) else { return false };
    let mut e = SERVICE_STATUS::default();
    // SAFETY: `s` está aberta, e `e` é válido para escrita.
    unsafe { ControlService(s.0, SERVICE_CONTROL_STOP, &mut e) };
    let inicio = Instant::now();
    while inicio.elapsed() < Duration::from_secs(10) {
        // SAFETY: como acima.
        if unsafe { QueryServiceStatus(s.0, &mut e) } != 0 && e.dwCurrentState == SERVICE_STOPPED {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    false
}

/// Não precisa de administrador.
pub fn rodando() -> bool {
    let Ok(s) = abrir(SERVICE_QUERY_STATUS) else { return false };
    let mut e = SERVICE_STATUS::default();
    // SAFETY: `s` está aberta, e `e` é válido para escrita.
    unsafe { QueryServiceStatus(s.0, &mut e) != 0 && e.dwCurrentState == SERVICE_RUNNING }
}

pub fn remover() -> Result<(), u32> {
    parar();
    let s = abrir(DELETE)?;
    // SAFETY: `s` está aberta com o acesso pedido.
    if unsafe { DeleteService(s.0) } == 0 { Err(erro()) } else { Ok(()) }
}

const DELETE: u32 = 0x0001_0000;

/// Chamado pelo app, sem administrador. Falso se o serviço não está rodando.
pub fn pedir_conferencia() -> bool {
    let Ok(s) = abrir(SERVICE_USER_DEFINED_CONTROL) else { return false };
    let mut e = SERVICE_STATUS::default();
    // SAFETY: `s` está aberta, e `e` é válido para escrita.
    unsafe { ControlService(s.0, CONFERIR, &mut e) != 0 }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn nao_insiste_se_reiniciar_nao_resolve() {
        let mut v = Vigia::default();
        let inicio = Instant::now();
        let feitos = (0..3600).filter(|s| v.pode_reiniciar(inicio + Duration::from_secs(*s))).count();
        assert_eq!(feitos as u32, REINICIOS_SEM_MELHORA);
        v.sem_melhora = 0;
        assert!(v.pode_reiniciar(inicio + Duration::from_secs(3601)));
        assert!(!v.pode_reiniciar(inicio + Duration::from_secs(3602)));
    }
}
