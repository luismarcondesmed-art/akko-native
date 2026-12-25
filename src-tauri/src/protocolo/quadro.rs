//! Montagem dos quadros de 64 bytes trocados por feature report.

pub const TAMANHO: usize = 64;
pub type Quadro = [u8; TAMANHO];

/// Posição do checksum. A soma cobre todos os bytes anteriores a ele.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Checksum {
    /// Maioria dos comandos: soma dos bytes 0..=6, gravada no byte 7.
    Bit7,
    /// Comandos de iluminação: soma dos bytes 0..=7, gravada no byte 8.
    Bit8,
}

/// Monta um quadro a partir do comando e seus dados. O byte do checksum é
/// sempre sobrescrito, portanto `dados` não deve usar essa posição.
pub fn montar(comando: u8, dados: &[u8], checksum: Checksum) -> Quadro {
    assert!(dados.len() < TAMANHO, "dados não cabem em um quadro");
    let mut q = [0u8; TAMANHO];
    q[0] = comando;
    q[1..=dados.len()].copy_from_slice(dados);
    let pos = match checksum {
        Checksum::Bit7 => 7,
        Checksum::Bit8 => 8,
    };
    let soma = q[..pos].iter().fold(0u8, |s, b| s.wrapping_add(*b));
    q[pos] = 255 - soma;
    q
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn status_do_receptor() {
        let q = montar(0xF7, &[], Checksum::Bit7);
        assert_eq!(&q[..9], &[0xF7, 0, 0, 0, 0, 0, 0, 0x08, 0]);
    }

    #[test]
    fn identificacao() {
        assert_eq!(montar(0x8F, &[], Checksum::Bit7)[7], 0x70);
    }

    #[test]
    fn soma_estoura_sem_panico() {
        // 0x07 + 7 * 0xFF = 0x700 -> 0x00 -> 0xFF
        let q = montar(0x07, &[0xFF; 7], Checksum::Bit8);
        assert_eq!(q[8], 0xFF);
    }
}
