//! Comandos atendidos pelo próprio receptor 2,4 GHz, sem passar pelo teclado.
use super::quadro::Quadro;

pub const CMD_STATUS: u8 = 0xF7;
pub const CMD_SELECIONAR: u8 = 0xF6;
pub const CMD_BUSCAR_RESPOSTA: u8 = 0xFC;
pub const ALVO_TECLADO: u8 = 0x0A;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatusReceptor {
    pub resposta_pendente: bool,
    /// Último valor informado pelo teclado. `None` enquanto o receptor ainda
    /// não recebeu nenhum (ele devolve 0 logo após ser ligado).
    pub bateria: Option<u8>,
    /// Byte 3. O site trata como "off-line no rádio"; outra fonte, como
    /// "carregando". Com o cabo ligado vale 1, o que cabe nas duas leituras.
    pub fora_do_radio_ou_carregando: bool,
    pub radio_pronto: bool,
    /// Byte 6 em 1 (teclado) ou 3 (teclado e mouse). O site só envia assim. Vale 0
    /// logo depois de o receptor reiniciar.
    pub tem_teclado: bool,
}

impl StatusReceptor {
    /// `None` se os bytes não têm a forma de um status (por exemplo, a resposta
    /// de outro comando que ficou no buffer).
    pub fn ler(q: &Quadro) -> Option<Self> {
        if [q[0], q[3], q[5]].iter().any(|b| *b > 1) {
            return None;
        }
        Some(Self {
            resposta_pendente: q[0] == 1,
            bateria: (1..=100).contains(&q[1]).then_some(q[1]),
            fora_do_radio_ou_carregando: q[3] == 1,
            radio_pronto: q[5] == 1,
            tem_teclado: matches!(q[6], 1 | 3),
        })
    }

    /// Não adianta gravar: o teclado dormiu, foi desligado ou saiu do alcance.
    pub fn teclado_ausente(&self) -> bool {
        self.fora_do_radio_ou_carregando || !self.tem_teclado
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn q(b: &[u8]) -> Quadro {
        let mut q = [0u8; 64];
        q[..b.len()].copy_from_slice(b);
        q
    }

    #[test]
    fn captura_real_sem_cabo() {
        assert_eq!(
            StatusReceptor::ler(&q(&[0x00, 0x03, 0x00, 0x00, 0x01, 0x01, 0x01])),
            Some(StatusReceptor {
                resposta_pendente: false,
                bateria: Some(3),
                fora_do_radio_ou_carregando: false,
                radio_pronto: true,
                tem_teclado: true
            })
        );
    }

    #[test]
    fn captura_real_com_cabo() {
        let s = StatusReceptor::ler(&q(&[0x00, 0x64, 0x00, 0x01, 0x01, 0x01, 0x01])).unwrap();
        assert_eq!(s.bateria, Some(100));
        assert!(s.fora_do_radio_ou_carregando);
    }

    #[test]
    fn bateria_zero_e_desconhecida() {
        assert_eq!(StatusReceptor::ler(&q(&[0, 0, 0, 0, 1, 1, 1])).unwrap().bateria, None);
        assert_eq!(StatusReceptor::ler(&q(&[0, 0xFF, 0, 0, 1, 1, 1])).unwrap().bateria, None);
    }

    #[test]
    fn resposta_de_outro_comando_nao_e_status() {
        assert_eq!(StatusReceptor::ler(&q(&[0x8F, 0x17, 0x0C])), None);
        assert_eq!(StatusReceptor::ler(&q(&[0xF7])), None);
    }
}
