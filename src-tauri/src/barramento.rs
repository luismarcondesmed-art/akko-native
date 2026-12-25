//! Lista e abre os dispositivos USB.
use crate::canal::{self, Canal, Dispositivo, Erro, PID_CABO, PID_RECEPTOR, VID_AKKO, VID_AKKO_NOVO};
use std::rc::Rc;
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    CM_GET_DEVICE_INTERFACE_LIST_PRESENT, CM_Get_Device_IDW, CM_Get_Parent, CM_LOCATE_DEVNODE_NORMAL, CM_Locate_DevNodeW, CM_Get_Device_Interface_List_SizeW, CM_Get_Device_Interface_ListW,
    CR_BUFFER_SMALL, CR_SUCCESS, MAX_DEVICE_ID_LEN,
};
use windows_sys::core::GUID;

const INTERFACE_HID: GUID = GUID::from_u128(0x4D1E55B2_F16F_11CF_88CB_001111000030);
/// Um dispositivo recém-ligado pode aparecer antes de aceitar ser aberto.
const REPETICOES_APOS_MUDANCA: u8 = 3;

/// Porta USB em que um dispositivo está.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Porta {
    /// Instância do dispositivo USB. O Windows a monta com o hub e o número da porta:
    /// é a mesma quando ele cai e volta, e outra se ele muda de porta.
    pub id: String,
    /// Verdadeiro se não está ligado direto no computador.
    pub em_hub: Option<bool>,
}

pub trait Barramento {
    fn enumerar(&mut self) -> Result<Vec<Dispositivo>, Erro>;
    fn abrir(&mut self, d: &Dispositivo) -> Result<Box<dyn Canal>, Erro>;
    /// Pergunta só ao Windows, sem falar com o dispositivo. `None` se não deu para saber.
    fn porta(&self, d: &Dispositivo) -> Option<Porta>;
    /// Consulta barata, que não toca nos dispositivos: chaves (ver
    /// `Dispositivo::chave`) dos teclados ligados pelo cabo neste instante.
    /// Pode ser usada no meio de uma leitura.
    fn vigia_do_cabo(&self) -> Rc<dyn Fn() -> Vec<String>>;
}

/// Só é criado e usado dentro da thread do monitor.
///
/// A enumeração do hidapi abre todos os HID do computador e pede textos a cada
/// um; por isso só é refeita quando a lista de caminhos do Windows muda.
#[derive(Default)]
pub struct BarramentoHid {
    api: Option<hidapi::HidApi>,
    caminhos: Vec<String>,
    repetir: u8,
    ultima: Vec<Dispositivo>,
}

impl BarramentoHid {
    fn api(&mut self) -> Result<&mut hidapi::HidApi, Erro> {
        if self.api.is_none() {
            self.api = Some(hidapi::HidApi::new()?);
        }
        Ok(self.api.as_mut().expect("criada acima"))
    }
}

impl Barramento for BarramentoHid {
    fn enumerar(&mut self) -> Result<Vec<Dispositivo>, Erro> {
        match caminhos_do_fabricante() {
            Some(c) if c == self.caminhos && self.repetir == 0 => return Ok(self.ultima.clone()),
            Some(c) => {
                if c != self.caminhos {
                    self.repetir = REPETICOES_APOS_MUDANCA;
                }
                self.caminhos = c;
            }
            // Sem a lista do Windows, enumera sempre.
            None => self.repetir = REPETICOES_APOS_MUDANCA,
        }
        let api = self.api()?;
        api.reset_devices()?;
        for vid in [VID_AKKO, VID_AKKO_NOVO] {
            api.add_devices(vid, 0)?;
        }
        let lista = canal::listar(api);
        let completa = self
            .caminhos
            .iter()
            .filter(|c| canal_de_config(c, PID_CABO) || canal_de_config(c, PID_RECEPTOR))
            .all(|c| lista.iter().any(|d| d.chave() == *c));
        self.ultima = lista;
        if completa {
            self.repetir = self.repetir.saturating_sub(1);
        }
        Ok(self.ultima.clone())
    }

    fn abrir(&mut self, d: &Dispositivo) -> Result<Box<dyn Canal>, Erro> {
        Ok(Box::new(canal::abrir(self.api()?, d)?))
    }

    fn porta(&self, d: &Dispositivo) -> Option<Porta> {
        porta_entre(&ancestrais(&instancia_da_interface(&d.chave())?))
    }

    fn vigia_do_cabo(&self) -> Rc<dyn Fn() -> Vec<String>> {
        Rc::new(|| {
            let mut c = caminhos_do_fabricante().unwrap_or_default();
            c.retain(|c| canal_de_config(c, PID_CABO));
            c
        })
    }
}

/// `\\?\hid#vid_…#a&2b…#{guid}` vira `hid\vid_…\a&2b…`.
fn instancia_da_interface(caminho: &str) -> Option<String> {
    let partes: Vec<_> = caminho.strip_prefix(r"\\?\")?.split('#').collect();
    let [enumerador, dispositivo, instancia, _] = partes[..] else { return None };
    Some([enumerador, dispositivo, instancia].join(r"\"))
}

/// Do pai ao mais distante, em maiúsculas: a interface USB, o dispositivo composto, o
/// hub…
fn ancestrais(instancia: &str) -> Vec<String> {
    let nome: Vec<u16> = instancia.encode_utf16().chain([0]).collect();
    let mut no = 0;
    // SAFETY: `nome` termina em zero, e os dois ponteiros valem durante a chamada.
    if unsafe { CM_Locate_DevNodeW(&mut no, nome.as_ptr(), CM_LOCATE_DEVNODE_NORMAL) } != CR_SUCCESS {
        return vec![];
    }
    let mut lista = vec![];
    // Interface, composto e hub bastam.
    for _ in 0..3 {
        let mut pai = 0;
        let mut b = [0u16; MAX_DEVICE_ID_LEN as usize + 1];
        // SAFETY: `pai` e `b` valem durante as chamadas, e `b` tem o tamanho informado.
        let achou = unsafe {
            CM_Get_Parent(&mut pai, no, 0) == CR_SUCCESS && CM_Get_Device_IDW(pai, b.as_mut_ptr(), b.len() as u32, 0) == CR_SUCCESS
        };
        if !achou {
            break;
        }
        let fim = b.iter().position(|c| *c == 0).unwrap_or(b.len());
        lista.push(String::from_utf16_lossy(&b[..fim]).to_uppercase());
        no = pai;
    }
    lista
}

fn porta_entre(ancestrais: &[String]) -> Option<Porta> {
    let i = ancestrais.iter().position(|a| a.starts_with(r"USB\VID_") && !a.contains("&MI_"))?;
    let em_hub = ancestrais.get(i + 1).map(|pai| !pai.starts_with(r"USB\ROOT_HUB"));
    Some(Porta { id: ancestrais[i].clone(), em_hub })
}

/// O canal de configuração fica na interface 2 (docs/PROTOCOLO.md, seção 1).
fn canal_de_config(caminho: &str, pid: u16) -> bool {
    caminho.contains(&format!("vid_{VID_AKKO:04x}&pid_{pid:04x}&mi_02"))
}

fn caminhos_do_fabricante() -> Option<Vec<String>> {
    let mut c = caminhos_hid()?;
    c.retain(|c| [VID_AKKO, VID_AKKO_NOVO].iter().any(|v| c.contains(&format!("vid_{v:04x}"))));
    c.sort();
    Some(c)
}

/// Caminhos, em minúsculas, das interfaces HID presentes.
fn caminhos_hid() -> Option<Vec<String>> {
    // A lista pode crescer entre a consulta do tamanho e a leitura.
    for _ in 0..5 {
        let mut n = 0;
        // SAFETY: os ponteiros valem durante a chamada; nulo = todos os dispositivos.
        let r = unsafe {
            CM_Get_Device_Interface_List_SizeW(
                &mut n,
                &INTERFACE_HID,
                std::ptr::null(),
                CM_GET_DEVICE_INTERFACE_LIST_PRESENT,
            )
        };
        if r != CR_SUCCESS {
            return None;
        }
        let mut b = vec![0u16; n as usize];
        // SAFETY: `b` tem exatamente os `n` caracteres informados.
        let r = unsafe {
            CM_Get_Device_Interface_ListW(
                &INTERFACE_HID,
                std::ptr::null(),
                b.as_mut_ptr(),
                n,
                CM_GET_DEVICE_INTERFACE_LIST_PRESENT,
            )
        };
        match r {
            CR_SUCCESS => {
                let textos = b.split(|c| *c == 0).filter(|t| !t.is_empty());
                return Some(textos.map(|t| String::from_utf16_lossy(t).to_lowercase()).collect());
            }
            CR_BUFFER_SMALL => {}
            _ => return None,
        }
    }
    None
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn reconhece_so_o_canal_de_configuracao() {
        let c = r"\\?\hid#vid_3151&pid_5002&mi_02#8&1c79029d&0&0000#{4d1e55b2}";
        assert!(canal_de_config(c, PID_CABO));
        assert!(!canal_de_config(c, PID_RECEPTOR));
        assert!(!canal_de_config(r"\\?\hid#vid_3151&pid_5002&mi_01&col05#8", PID_CABO));
    }

    /// Árvore do receptor real, no hub do monitor.
    #[test]
    fn porta_e_o_dispositivo_usb_inteiro() {
        let c = r"\\?\hid#vid_3151&pid_5006&mi_02#a&2b4f7cb9&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}";
        assert_eq!(instancia_da_interface(c).unwrap(), r"hid\vid_3151&pid_5006&mi_02\a&2b4f7cb9&0&0000");
        assert_eq!(instancia_da_interface("r"), None);
        let interface = r"USB\VID_3151&PID_5006&MI_02\9&396DD539&0&0002";
        let composto = r"USB\VID_3151&PID_5006\8&2D59FB12&0&3";
        let porta = |lista: &[&str]| porta_entre(&lista.iter().map(|x| x.to_string()).collect::<Vec<_>>());
        let com = |em_hub| Some(Porta { id: composto.into(), em_hub });
        assert_eq!(porta(&[interface, composto, r"USB\VID_05E3&PID_0610\7&1107DE1F&0&3"]), com(Some(true)));
        assert_eq!(porta(&[interface, composto, r"USB\ROOT_HUB30\5&2BCE96AA&0&0"]), com(Some(false)));
        assert_eq!(porta(&[interface, composto]), com(None));
        assert_eq!(porta(&[interface]), None);
        assert!(ancestrais(r"hid\nao\existe").is_empty());
    }

    #[test]
    fn o_windows_devolve_a_lista_de_interfaces() {
        assert!(caminhos_hid().is_some());
    }
}
