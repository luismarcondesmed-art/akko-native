//! Tempos até o teclado dormir. Contrato em docs/contratos/F10.md.
use super::leitura::CMD_SONO;
use super::quadro::{Checksum, Quadro, montar};
use serde::Deserialize;
use std::ops::Range;

pub const CMD_GRAVAR: u8 = 0x11;
const MAXIMO: u16 = 64_800;
/// Menor sono profundo do cadastro do site.
const PROFUNDO_MIN: u16 = 10;
const MINUTO: u16 = 60;

/// Onde ficam os quatro tempos, em segundos, u16 com o byte baixo primeiro.
const TEMPOS: Range<usize> = 8..16;
const BLUETOOTH_LEVE: usize = 0;
const RADIO_LEVE: usize = 2;
const BLUETOOTH_PROFUNDO: usize = 4;
const RADIO_PROFUNDO: usize = 6;

/// Os quatro tempos como viajam.
pub type Tempos = [u8; 8];

/// Só os campos presentes mudam. Em segundos, sempre minutos inteiros. O sono
/// profundo do 2,4 GHz não está aqui porque o site não o oferece neste modelo.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MudancaSono {
    /// 0 = nunca.
    pub bluetooth_leve: Option<u16>,
    /// 0 = nunca.
    pub radio_leve: Option<u16>,
    pub bluetooth_profundo: Option<u16>,
}

fn segundos(t: &Tempos, i: usize) -> u16 {
    u16::from_le_bytes([t[i], t[i + 1]])
}

/// `None` se a resposta traz algo além dos quatro tempos, ou um tempo fora da
/// faixa: a gravação leva todos os campos, e não se sabe o que esse valor faria.
pub fn tempos(resposta: &Quadro) -> Option<Tempos> {
    let t: Tempos = resposta[TEMPOS].try_into().expect("oito bytes");
    let resto = resposta[1..7].iter().chain(&resposta[TEMPOS.end..]).all(|b| *b == 0);
    (resposta[0] == CMD_SONO && resto && validos(&t)).then_some(t)
}

fn validos(t: &Tempos) -> bool {
    [BLUETOOTH_LEVE, RADIO_LEVE].iter().all(|i| segundos(t, *i) <= MAXIMO)
        && [BLUETOOTH_PROFUNDO, RADIO_PROFUNDO].iter().all(|i| (PROFUNDO_MIN..=MAXIMO).contains(&segundos(t, *i)))
}

/// Troca só os campos pedidos.
pub fn aplicar(antes: &Tempos, m: &MudancaSono) -> Result<Tempos, String> {
    let mut t = *antes;
    let campos = [
        (m.bluetooth_leve, BLUETOOTH_LEVE, 0),
        (m.radio_leve, RADIO_LEVE, 0),
        (m.bluetooth_profundo, BLUETOOTH_PROFUNDO, MINUTO),
    ];
    for (pedido, i, minimo) in campos {
        let Some(s) = pedido else { continue };
        if !(minimo..=MAXIMO).contains(&s) || s % MINUTO != 0 {
            return Err(format!("{s} s: o tempo vai de {} a {} minutos inteiros", minimo / MINUTO, MAXIMO / MINUTO));
        }
        t[i..i + 2].copy_from_slice(&s.to_le_bytes());
    }
    Ok(t)
}

/// `None` se algum tempo está fora da faixa.
pub fn quadro(t: &Tempos) -> Option<Quadro> {
    let mut dados = [0; TEMPOS.end - 1];
    dados[TEMPOS.start - 1..].copy_from_slice(t);
    validos(t).then(|| montar(CMD_GRAVAR, &dados, Checksum::Bit7))
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::simulado::captura;

    fn lidos() -> Tempos {
        tempos(&captura("91")).unwrap()
    }

    #[test]
    fn vetor_do_protocolo() {
        let q = quadro(&lidos()).unwrap();
        assert_eq!(q[..16], [0x11, 0, 0, 0, 0, 0, 0, 0xEE, 0x78, 0, 0x78, 0, 0x84, 3, 0x58, 2]);
        assert!(q[16..].iter().all(|b| *b == 0));
    }

    #[test]
    fn muda_so_o_campo_pedido() {
        let t = aplicar(&lidos(), &MudancaSono { radio_leve: Some(300), ..Default::default() }).unwrap();
        assert_eq!(t, [0x78, 0, 0x2C, 1, 0x84, 3, 0x58, 2]);
        let t = aplicar(&lidos(), &MudancaSono { bluetooth_leve: Some(0), bluetooth_profundo: Some(60), ..Default::default() });
        assert_eq!(t.unwrap(), [0, 0, 0x78, 0, 60, 0, 0x58, 2]);
        assert_eq!(aplicar(&lidos(), &MudancaSono::default()), Ok(lidos()));
    }

    #[test]
    fn tempo_pedido_e_em_minutos_inteiros_dentro_da_faixa() {
        for (s, leve, profundo) in [
            (0, true, false),
            (59, false, false),
            (60, true, true),
            (90, false, false),
            (64_800, true, true),
            (64_860, false, false),
        ] {
            let aceita = |m| aplicar(&lidos(), &m).is_ok();
            assert_eq!(aceita(MudancaSono { bluetooth_leve: Some(s), ..Default::default() }), leve, "{s}");
            assert_eq!(aceita(MudancaSono { radio_leve: Some(s), ..Default::default() }), leve, "{s}");
            assert_eq!(aceita(MudancaSono { bluetooth_profundo: Some(s), ..Default::default() }), profundo, "{s}");
        }
        assert!(serde_json::from_str::<MudancaSono>(r#"{"radioProfundo": 600}"#).is_err(), "o site não o oferece");
    }

    #[test]
    fn valor_desconhecido_do_teclado_nao_serve() {
        for i in (0..64).filter(|i| *i != 7 && !TEMPOS.contains(i)) {
            let mut q = captura("91");
            q[i] ^= 1;
            assert_eq!(tempos(&q), None, "byte {i}");
        }
        for (i, v) in [(8, 64_801u16), (10, 0xFFFF), (12, 9), (12, 0), (14, 9), (14, 64_801)] {
            let mut q = captura("91");
            q[i..i + 2].copy_from_slice(&v.to_le_bytes());
            assert_eq!(tempos(&q), None, "{i} = {v}");
            assert_eq!(quadro(&q[TEMPOS].try_into().unwrap()), None, "{i} = {v}");
        }
    }
}
