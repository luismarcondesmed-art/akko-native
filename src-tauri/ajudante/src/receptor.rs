//! O receptor às vezes para de aceitar o que o computador envia, embora as teclas sigam
//! chegando (docs/PROTOCOLO.md, 3.2). O LED do Caps Lock usa o mesmo caminho e para
//! junto. Reiniciar a porta USB dele resolve, como tirar e pôr de novo.
use crate::usb;
use std::time::Duration;
use windows_sys::Win32::Devices::HumanInterfaceDevice::HidD_GetFeature;
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_GEN_FAILURE, GENERIC_READ, GENERIC_WRITE, GetLastError, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};
use windows_sys::Win32::System::IO::DeviceIoControl;

const CANAL_DO_RECEPTOR: &str = "vid_3151&pid_5006&mi_02";
const CANAL_DO_CABO: &str = "vid_3151&pid_5002&mi_02";
const REINICIAR_PORTA: u32 = 0x0022_0444; // IOCTL_USB_HUB_CYCLE_PORT
const INTERFACE_DO_HUB: &str = "{f18a0e88-c30c-11d0-8815-00a0c906bed8}";
const PROVAS: usize = 3;
const ENTRE_PROVAS: Duration = Duration::from_millis(700);

struct Aberto(HANDLE);

impl Drop for Aberto {
    fn drop(&mut self) {
        // SAFETY: aberto em `abrir` e fechado só aqui.
        unsafe { CloseHandle(self.0) };
    }
}

fn abrir(caminho: &str, acesso: u32) -> Result<Aberto, u32> {
    let nome = crate::utf16(caminho);
    // SAFETY: `nome` termina em zero; os ponteiros nulos são opcionais.
    let h = unsafe {
        CreateFileW(nome.as_ptr(), acesso, FILE_SHARE_READ | FILE_SHARE_WRITE, std::ptr::null(), OPEN_EXISTING, 0, std::ptr::null_mut())
    };
    // SAFETY: sem parâmetros.
    if h == INVALID_HANDLE_VALUE { Err(unsafe { GetLastError() }) } else { Ok(Aberto(h)) }
}

/// Um receptor ligado direto no computador. Num hub, reiniciar a porta não ajuda.
pub struct Receptor {
    canal: String,
    hub: String,
    porta: u32,
}

/// `None` também se há um teclado no cabo: aí não se mexe no receptor.
pub fn procurar() -> Option<Receptor> {
    let caminhos = usb::caminhos_hid()?;
    if caminhos.iter().any(|c| c.contains(CANAL_DO_CABO)) {
        return None;
    }
    let canal = caminhos.into_iter().find(|c| c.contains(CANAL_DO_RECEPTOR))?;
    let acima = usb::ancestrais(&usb::instancia_da_interface(&canal)?);
    let i = acima.iter().position(|a| a.starts_with(r"USB\VID_3151&PID_5006\"))?;
    let hub = acima.get(i + 1).filter(|h| h.starts_with(r"USB\ROOT_HUB"))?.clone();
    Some(Receptor { canal, hub, porta: usb::numero_da_porta(&acima[i])? })
}

impl Receptor {
    /// Só lê: ler não derruba o receptor, enviar pode derrubar. Uma falha isolada não conta.
    pub fn travado(&self) -> bool {
        (0..PROVAS).all(|n| {
            if n > 0 {
                std::thread::sleep(ENTRE_PROVAS);
            }
            self.recusa()
        })
    }

    fn recusa(&self) -> bool {
        let Ok(h) = abrir(&self.canal, GENERIC_READ | GENERIC_WRITE) else { return false };
        let mut b = [0u8; 65];
        // SAFETY: `b` tem o tamanho informado, e GetLastError vem logo após a falha.
        unsafe { !HidD_GetFeature(h.0, b.as_mut_ptr().cast(), b.len() as u32) && GetLastError() == ERROR_GEN_FAILURE }
    }

    /// Precisa de administrador. O teclado para por cerca de 1 s.
    pub fn reiniciar(&self) -> Result<(), u32> {
        let caminho = format!(r"\\?\{}#{INTERFACE_DO_HUB}", self.hub.replace('\\', "#"));
        let hub = abrir(&caminho, GENERIC_WRITE)?;
        // USB_CYCLE_PORT_PARAMS: a porta e, na volta, a situação.
        let mut p = [self.porta, 0u32];
        let mut n = 0;
        // SAFETY: `p` tem os 8 bytes informados nas duas direções.
        let certo = unsafe {
            DeviceIoControl(hub.0, REINICIAR_PORTA, p.as_ptr().cast(), 8, p.as_mut_ptr().cast(), 8, &mut n, std::ptr::null_mut())
        };
        // SAFETY: sem parâmetros.
        if certo == 0 { Err(unsafe { GetLastError() }) } else if p[1] != 0 { Err(p[1]) } else { Ok(()) }
    }
}
