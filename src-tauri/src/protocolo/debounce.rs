//! Resposta das teclas (debounce), de 1 a 10. O site da Akko esconde este ajuste no
//! 5087 V3: a unidade é desconhecida.
use super::leitura::CMD_DEBOUNCE;
use super::quadro::{Checksum, Quadro, montar};
use std::ops::RangeInclusive;

pub const CMD_GRAVAR: u8 = 0x06;
pub const FAIXA: RangeInclusive<u8> = 1..=10;

/// `None` se a resposta traz algo além do valor, ou um valor fora da faixa: não se
/// sabe o que gravar por cima faria.
pub fn valor(resposta: &Quadro) -> Option<u8> {
    let resto = resposta[2..7].iter().chain(&resposta[8..]).all(|b| *b == 0);
    (resposta[0] == CMD_DEBOUNCE && resto && FAIXA.contains(&resposta[1])).then_some(resposta[1])
}

/// `None` se o valor está fora da faixa.
pub fn quadro(valor: u8) -> Option<Quadro> {
    FAIXA.contains(&valor).then(|| montar(CMD_GRAVAR, &[valor], Checksum::Bit7))
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::simulado::captura;

    #[test]
    fn vetor_do_site_e_faixa() {
        let q = quadro(3).unwrap();
        assert_eq!(q[..8], [6, 3, 0, 0, 0, 0, 0, 0xF6]);
        assert!(q[8..].iter().all(|b| *b == 0));
        assert_eq!((0..=255u8).filter(|v| quadro(*v).is_some()).collect::<Vec<_>>(), (1..=10).collect::<Vec<_>>());
    }

    #[test]
    fn resposta_desconhecida_nao_serve() {
        assert_eq!(valor(&captura("86")), Some(3));
        for i in (0..64).filter(|i| ![1, 7].contains(i)) {
            let mut q = captura("86");
            q[i] ^= 1;
            assert_eq!(valor(&q), None, "byte {i}");
        }
        for v in [0, 11, 255] {
            let mut q = captura("86");
            q[1] = v;
            assert_eq!(valor(&q), None, "{v}");
        }
    }
}
