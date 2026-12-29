//! Perguntas ao Windows sobre os dispositivos. Nada aqui fala com eles.
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    CM_DRP_ADDRESS, CM_GET_DEVICE_INTERFACE_LIST_PRESENT, CM_Get_DevNode_Registry_PropertyW, CM_Get_Device_IDW,
    CM_Get_Device_Interface_ListW, CM_Get_Device_Interface_List_SizeW, CM_Get_Parent, CM_LOCATE_DEVNODE_NORMAL,
    CM_Locate_DevNodeW, CR_BUFFER_SMALL, CR_SUCCESS, MAX_DEVICE_ID_LEN,
};
use windows_sys::core::GUID;

const INTERFACE_HID: GUID = GUID::from_u128(0x4D1E55B2_F16F_11CF_88CB_001111000030);

/// `\\?\hid#vid_…#a&2b…#{guid}` vira `hid\vid_…\a&2b…`.
pub fn instancia_da_interface(caminho: &str) -> Option<String> {
    let partes: Vec<_> = caminho.strip_prefix(r"\\?\")?.split('#').collect();
    let [enumerador, dispositivo, instancia, _] = partes[..] else { return None };
    Some([enumerador, dispositivo, instancia].join(r"\"))
}

fn localizar(instancia: &str) -> Option<u32> {
    let nome = crate::utf16(instancia);
    let mut no = 0;
    // SAFETY: `nome` termina em zero, e os dois ponteiros valem durante a chamada.
    let r = unsafe { CM_Locate_DevNodeW(&mut no, nome.as_ptr(), CM_LOCATE_DEVNODE_NORMAL) };
    (r == CR_SUCCESS).then_some(no)
}

/// Do pai ao mais distante, em maiúsculas: a interface USB, o dispositivo composto, o
/// hub…
pub fn ancestrais(instancia: &str) -> Vec<String> {
    let Some(mut no) = localizar(instancia) else { return vec![] };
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

/// O número da porta no hub, para um dispositivo USB inteiro.
pub fn numero_da_porta(instancia: &str) -> Option<u32> {
    let no = localizar(instancia)?;
    let (mut porta, mut n) = (0u32, 4u32);
    // SAFETY: `porta` tem os 4 bytes informados em `n`.
    let r = unsafe {
        CM_Get_DevNode_Registry_PropertyW(no, CM_DRP_ADDRESS, std::ptr::null_mut(), (&raw mut porta).cast(), &mut n, 0)
    };
    (r == CR_SUCCESS && porta > 0).then_some(porta)
}

/// Caminhos, em minúsculas, das interfaces HID presentes.
pub fn caminhos_hid() -> Option<Vec<String>> {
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
    fn le_a_instancia_do_caminho() {
        let c = r"\\?\hid#vid_3151&pid_5006&mi_02#a&2b4f7cb9&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}";
        assert_eq!(instancia_da_interface(c).unwrap(), r"hid\vid_3151&pid_5006&mi_02\a&2b4f7cb9&0&0000");
        assert_eq!(instancia_da_interface("r"), None);
        assert!(ancestrais(r"hid\nao\existe").is_empty());
    }

    #[test]
    fn o_windows_devolve_a_lista_de_interfaces() {
        assert!(caminhos_hid().is_some());
    }
}
