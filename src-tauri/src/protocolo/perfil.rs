//! Troca do perfil ativo. Contrato em docs/contratos/F09.md.
use super::quadro::{Checksum, Quadro, montar};

pub const CMD_GRAVAR: u8 = 0x04;
pub const QUANTOS: u8 = 4;

/// `indice` vai de 0 a 3. `None` fora disso.
pub fn quadro(indice: u8) -> Option<Quadro> {
    (indice < QUANTOS).then(|| montar(CMD_GRAVAR, &[indice], Checksum::Bit7))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn vetores_do_contrato() {
        for (indice, soma) in [(0, 0xFB), (1, 0xFA), (2, 0xF9), (3, 0xF8)] {
            let q = quadro(indice).unwrap();
            assert_eq!(q[..8], [4, indice, 0, 0, 0, 0, 0, soma]);
            assert!(q[8..].iter().all(|b| *b == 0));
        }
        assert_eq!(quadro(4), None);
    }
}
