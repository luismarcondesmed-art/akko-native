//! Acesso ao canal de configuração do teclado (feature reports).
use crate::originais::macros::MacroSalva;
use crate::permitidos::Guarda;
use crate::protocolo::cores::Cores;
use crate::protocolo::macros::MacroCrua;
use crate::protocolo::quadro::{Quadro, TAMANHO};
use hidapi::{HidApi, HidDevice};
use serde::Serialize;
use std::cell::RefCell;

pub const VID_AKKO: u16 = 0x3151;
pub const VID_AKKO_NOVO: u16 = 0x38EE;
/// Únicos produtos com que o app conversa. O mesmo VID é usado por mouses e
/// teclados de outras marcas, cujos comandos não conhecemos.
pub const PID_CABO: u16 = 0x5002;
pub const PID_RECEPTOR: u16 = 0x5006;
const PAGINA_CONFIG: u16 = 0xFFFF;
const USO_CONFIG: u16 = 0x02;
const USO_EVENTOS: u16 = 0x01;
const REPORT_DE_EVENTOS: u8 = 5;
/// Acima do que o Windows guarda (64 na fila e mais um já entregue), para que
/// uma chamada sempre esvazie tudo.
const EVENTOS_POR_VEZ: usize = 256;

#[derive(Debug, thiserror::Error)]
pub enum Erro {
    #[error("Falha de comunicação com o dispositivo USB: {0}")]
    Hid(#[from] hidapi::HidError),
    #[error("O dispositivo USB parou de responder")]
    Desconectado,
    #[error("O comando {0:02X} foi bloqueado pelo app: não é uma leitura nem uma gravação permitida")]
    ComandoBloqueado(u8),
    #[error("Resposta inesperada: pedido {pedido:02X}, recebido {recebido:02X}")]
    EcoInesperado { pedido: u8, recebido: u8 },
    /// O pedido voltou como resposta: não há valor nenhum nela.
    #[error("O teclado repetiu o pedido {0:02X} em vez de responder")]
    SoEco(u8),
    /// Leitura paginada, sem eco: nunca veio igual duas vezes seguidas.
    #[error("As respostas ao pedido {0:02X} não se repetiram")]
    RespostaInstavel(u8),
    #[error("O teclado respondeu um perfil sem nenhuma tecla")]
    SemTeclas,
    #[error("O receptor não ficou pronto para enviar")]
    RadioOcupado,
    #[error("O teclado não respondeu pelo rádio")]
    SemResposta,
    #[error("O teclado está em modo de atualização de firmware")]
    ModoDeAtualizacao,
    #[error("O receptor devolveu um estado inválido")]
    StatusInvalido,
    #[error("O dispositivo devolveu uma resposta incompleta ({0} bytes)")]
    RespostaCurta(usize),
    #[error("O teclado não informou o modelo")]
    SemIdentificacao,
    /// O cabo apareceu ou o app está fechando. Nunca chega à tela.
    #[error("Leitura interrompida")]
    Interrompido,
}

impl Erro {
    /// Erro do USB em si: o canal aberto não serve mais.
    pub fn perdeu_o_canal(&self) -> bool {
        matches!(self, Erro::Hid(_) | Erro::Desconectado)
    }

    /// Não adianta repetir o pedido nem seguir para o próximo item.
    pub fn encerra_a_leitura(&self) -> bool {
        self.perdeu_o_canal() || matches!(self, Erro::Interrompido)
    }
}

/// Troca de quadros com o dispositivo. Existe para que o protocolo possa ser
/// testado com um canal simulado.
pub trait Canal {
    fn enviar(&self, q: &Quadro) -> Result<(), Erro>;
    fn ler(&self) -> Result<Quadro, Erro>;
    /// Falso se a macro não pode ser gravada. As páginas dela só passam por `enviar`
    /// depois disto, e no meio delas nada mais passa.
    fn preparar_macro(&self, _indice: u8, _m: &MacroCrua, _salva: Option<&MacroSalva>) -> bool {
        false
    }
    /// O mesmo para as cores de um padrão, de 0 a 4. Pelo receptor, só os comandos dele
    /// passam entre as páginas.
    fn preparar_cores(&self, _padrao: u8, _cores: &Cores) -> bool {
        false
    }
    fn abandonar_paginas(&self) {}
    /// Avisos que o teclado mandou por conta própria desde a última chamada.
    fn eventos(&self) -> Vec<Evento> {
        vec![]
    }
}

/// Dois primeiros bytes de um aviso (docs/PROTOCOLO.md, seção 3.4).
pub type Evento = [u8; 2];

pub struct CanalHid {
    dispositivo: HidDevice,
    /// Coleção de avisos. O app funciona sem ela, e não se sabe se o receptor manda
    /// algo por ela.
    eventos: Option<HidDevice>,
    guarda: RefCell<Guarda>,
}

impl Canal for CanalHid {
    fn enviar(&self, q: &Quadro) -> Result<(), Erro> {
        if !self.guarda.borrow_mut().liberar(q) {
            return Err(Erro::ComandoBloqueado(q[0]));
        }
        let mut b = [0u8; TAMANHO + 1];
        b[1..].copy_from_slice(q);
        self.dispositivo.send_feature_report(&b)?;
        Ok(())
    }

    fn ler(&self) -> Result<Quadro, Erro> {
        let mut b = [0u8; TAMANHO + 1];
        let n = self.dispositivo.get_feature_report(&mut b)?;
        if n < b.len() {
            return Err(Erro::RespostaCurta(n));
        }
        let mut q = [0u8; TAMANHO];
        q.copy_from_slice(&b[1..]);
        self.guarda.borrow_mut().recebido(&q);
        Ok(q)
    }

    fn preparar_macro(&self, indice: u8, m: &MacroCrua, salva: Option<&MacroSalva>) -> bool {
        self.guarda.borrow_mut().preparar_macro(indice, m, salva)
    }

    fn preparar_cores(&self, padrao: u8, cores: &Cores) -> bool {
        self.guarda.borrow_mut().preparar_cores(padrao, cores)
    }

    fn abandonar_paginas(&self) {
        self.guarda.borrow_mut().abandonar_paginas();
    }

    fn eventos(&self) -> Vec<Evento> {
        let Some(d) = &self.eventos else { return vec![] };
        esvaziar(|b| d.read_timeout(b, 0).unwrap_or(0))
    }
}

impl CanalHid {
    /// Falso se a coleção de avisos não abriu: o fim da gravação na memória não
    /// será visto.
    pub fn recebe_avisos(&self) -> bool {
        self.eventos.is_some()
    }
}

/// `ler` devolve o tamanho do próximo report, ou 0 se não há mais. Tudo o que
/// ela entrega é aproveitado, porque não volta para a fila.
fn esvaziar(mut ler: impl FnMut(&mut [u8]) -> usize) -> Vec<Evento> {
    let mut vistos = vec![];
    let mut b = [0u8; TAMANHO + 1];
    for _ in 0..EVENTOS_POR_VEZ {
        let n = ler(&mut b);
        if n == 0 {
            break;
        }
        if n >= 3 && b[0] == REPORT_DE_EVENTOS {
            vistos.push([b[1], b[2]]);
        }
    }
    vistos
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Dispositivo {
    pub vid: u16,
    pub pid: u16,
    pub nome: String,
    pub sem_fio: bool,
    /// Falso para outro produto do mesmo fabricante: nada é enviado a ele.
    pub conhecido: bool,
    #[serde(skip)]
    pub caminho: std::ffi::CString,
}

impl Dispositivo {
    /// Caminho em minúsculas, para comparar com a lista do Windows.
    pub fn chave(&self) -> String {
        self.caminho.to_string_lossy().to_lowercase()
    }
}

/// Canais de configuração presentes, em ordem estável.
pub fn listar(api: &HidApi) -> Vec<Dispositivo> {
    let mut lista: Vec<_> = api
        .device_list()
        .filter(|d| [VID_AKKO, VID_AKKO_NOVO].contains(&d.vendor_id()))
        .filter(|d| d.usage_page() == PAGINA_CONFIG && d.usage() == USO_CONFIG)
        .map(|d| {
            let nome = d.product_string().unwrap_or("Teclado Akko").to_string();
            let sem_fio = d.product_id() == PID_RECEPTOR;
            let conhecido = d.vendor_id() == VID_AKKO && [PID_CABO, PID_RECEPTOR].contains(&d.product_id());
            Dispositivo {
                vid: d.vendor_id(),
                pid: d.product_id(),
                nome,
                sem_fio,
                conhecido,
                caminho: d.path().to_owned(),
            }
        })
        .collect();
    lista.sort_by(|a, b| a.caminho.cmp(&b.caminho));
    lista
}

pub fn abrir(api: &HidApi, d: &Dispositivo) -> Result<CanalHid, Erro> {
    let dispositivo = api.open_path(&d.caminho)?;
    Ok(CanalHid { dispositivo, eventos: abrir_eventos(api, d), guarda: RefCell::new(Guarda::nova(d.sem_fio)) })
}

/// Com dois teclados iguais ligados não há como saber de qual é a coleção.
fn abrir_eventos(api: &HidApi, d: &Dispositivo) -> Option<HidDevice> {
    let mut candidatos = api.device_list().filter(|x| {
        (x.vendor_id(), x.product_id()) == (d.vid, d.pid) && (x.usage_page(), x.usage()) == (PAGINA_CONFIG, USO_EVENTOS)
    });
    let unico = candidatos.next().filter(|_| candidatos.next().is_none())?;
    api.open_path(unico.path()).ok()
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn nenhum_aviso_lido_se_perde() {
        // Mais avisos do que cabem de uma vez, para passar também pelo limite.
        let total = EVENTOS_POR_VEZ + 70;
        let mut fila = (0..total).map(|i| [6, i as u8]).collect::<std::collections::VecDeque<_>>();
        let mut ler = |b: &mut [u8]| {
            let Some(e) = fila.pop_front() else { return 0 };
            b[..3].copy_from_slice(&[REPORT_DE_EVENTOS, e[0], e[1]]);
            3
        };
        let vistos = [esvaziar(&mut ler), esvaziar(&mut ler)].concat();
        assert_eq!(vistos, (0..total).map(|i| [6, i as u8]).collect::<Vec<_>>());
    }

    #[test]
    fn aviso_de_outro_tipo_nao_encerra_a_leitura() {
        let mut reports = vec![vec![5, 0x0F, 0], vec![5], vec![1, 9, 9]];
        let vistos = esvaziar(|b| {
            let Some(r) = reports.pop() else { return 0 };
            b[..r.len()].copy_from_slice(&r);
            r.len()
        });
        assert_eq!(vistos, [[0x0F, 0]]);
    }
}
