//! Tempo do protocolo. É um trait para que os testes não esperem de verdade.
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub trait Relogio {
    /// Tempo desde o início do app.
    fn agora(&self) -> Duration;
    fn esperar(&self, d: Duration);
}

pub struct RelogioReal(Instant);

impl RelogioReal {
    pub fn novo() -> Self {
        Self(Instant::now())
    }
}

impl Default for RelogioReal {
    fn default() -> Self {
        Self::novo()
    }
}

impl Relogio for RelogioReal {
    fn agora(&self) -> Duration {
        self.0.elapsed()
    }
    fn esperar(&self, d: Duration) {
        std::thread::sleep(d);
    }
}

/// Milissegundos desde 1970, para datar o que é guardado ou mostrado.
pub fn agora_em_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// Data e hora no fuso do Windows, de um jeito que serve em nome de arquivo:
/// "2026-12-23 14h05m09".
pub fn data_e_hora_local() -> String {
    use windows_sys::Win32::Foundation::SYSTEMTIME;
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    let mut t = SYSTEMTIME::default();
    // SAFETY: `t` é válido para escrita durante a chamada.
    unsafe { GetLocalTime(&mut t) };
    format!(
        "{:04}-{:02}-{:02} {:02}h{:02}m{:02}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
    )
}
