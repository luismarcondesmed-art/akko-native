//! Macros guardadas no teclado. Contrato em docs/contratos/F17.md.
//!
//! O conteúdo pode ser algo digitado pela pessoa: nenhum tipo daqui o mostra no
//! `Debug`, e nenhum erro o cita.
use super::quadro::{Checksum, Quadro, montar as montar_quadro};
use super::tecla;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fmt;

pub const CMD_LER: u8 = 0x8B;
pub const CMD_GRAVAR: u8 = 0x0B;
/// O protocolo não garante os índices seguintes (docs/PROTOCOLO.md, seção 8).
pub const QUANTAS: u8 = 16;
/// Bytes de conteúdo em cada página de gravação. As de leitura têm 64.
const POR_PAGINA: usize = 56;
const PAGINAS_MAX: usize = 4;
const FIM: [u8; 4] = [0; 4];
/// Das repetições até antes dos 4 zeros.
const TAMANHO_MAX: usize = PAGINAS_MAX * POR_PAGINA - FIM.len();
const REPETICOES: usize = 2;
/// Para os eventos, sem as repetições nem o fim.
pub const EVENTOS_MAX: usize = TAMANHO_MAX - REPETICOES;
const MOVIMENTO: u8 = 0xF9;
const APERTA: u8 = 0x80;
const ATRASO_CURTO_MAX: u16 = 0x7F;

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Macro {
    /// Pelo menos 1.
    pub repeticoes: u16,
    pub eventos: Vec<Evento>,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Evento {
    /// Uso HID de teclado ou botão do mouse, de F0 a F4.
    pub codigo: u8,
    pub aperta: bool,
    /// Em ms, até o evento seguinte. Nunca 0.
    pub atraso: u16,
}

impl fmt::Debug for Macro {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Macro({} eventos)", self.eventos.len())
    }
}

/// Uma macro como o teclado a guarda, das repetições até antes dos 4 zeros. O que
/// vem depois deles é resto de memória. Se a leitura não tem fim, guarda tudo.
#[derive(Clone, PartialEq, Eq)]
pub struct MacroCrua(Vec<u8>);

impl fmt::Debug for MacroCrua {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "MacroCrua({} bytes)", self.0.len())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Forma {
    Vazia,
    /// O app sabe criar cada evento dela.
    Editavel(Macro),
    /// Bem formada, com algo que o app não cria. `solta`: tem eventos e não termina
    /// com nada apertado.
    Preservada { solta: bool },
    /// O app não conseguiria devolvê-la.
    Intocavel,
}

/// Tamanho do evento que começa em `b`, que tem pelo menos dois bytes.
fn tamanho_do_evento(b: &[u8]) -> usize {
    match (b[0], b[1] & !APERTA) {
        (MOVIMENTO, 0) => 6,
        (MOVIMENTO, _) | (_, 0) => 4,
        _ => 2,
    }
}

/// Onde termina o último evento. Segue os eventos um a um (docs/PROTOCOLO.md,
/// seção 8), porque um movimento pode ter zeros. `None` se faltam os 4 zeros.
pub fn fim(b: &[u8]) -> Option<usize> {
    let mut i = REPETICOES;
    loop {
        let e = b.get(i..i + FIM.len())?;
        if e == FIM {
            return Some(i);
        }
        i += tamanho_do_evento(e);
    }
}

fn codigo_aceito(c: u8) -> bool {
    matches!(c, 0xF0..=0xF4) || tecla::usos().any(|u| u == c)
}

/// O erro explica o que falta, sem dizer de que tecla se trata.
pub fn montar(m: &Macro) -> Result<MacroCrua, String> {
    if m.repeticoes == 0 {
        return Err("A macro precisa tocar pelo menos uma vez".into());
    }
    if m.eventos.is_empty() {
        return Err("A macro não tem nenhum evento".into());
    }
    let mut b = m.repeticoes.to_le_bytes().to_vec();
    let mut apertadas = BTreeSet::new();
    for (n, e) in (1..).zip(&m.eventos) {
        if !codigo_aceito(e.codigo) {
            return Err(format!("O app não grava a tecla do evento {n}"));
        }
        if e.atraso == 0 {
            return Err(format!("O evento {n} precisa de um atraso de pelo menos 1 ms"));
        }
        let combina = if e.aperta { apertadas.insert(e.codigo) } else { apertadas.remove(&e.codigo) };
        if !combina {
            let motivo = if e.aperta { "aperta uma tecla que já está apertada" } else { "solta uma tecla que não está apertada" };
            return Err(format!("O evento {n} {motivo}"));
        }
        let sentido = if e.aperta { APERTA } else { 0 };
        if e.atraso <= ATRASO_CURTO_MAX {
            b.extend([e.codigo, e.atraso as u8 | sentido]);
        } else {
            let [baixo, alto] = e.atraso.to_le_bytes();
            b.extend([e.codigo, sentido, baixo, alto]);
        }
    }
    if !apertadas.is_empty() {
        return Err("A macro termina com uma tecla apertada".into());
    }
    if b.len() > TAMANHO_MAX {
        return Err(format!("A macro usa {} bytes, e cabem {EVENTOS_MAX}", b.len() - REPETICOES));
    }
    Ok(MacroCrua(b))
}

impl MacroCrua {
    /// `b` são as quatro páginas de leitura.
    pub fn de_leitura(b: &[u8]) -> Self {
        Self(b[..fim(b).unwrap_or(b.len())].to_vec())
    }

    pub fn vazia() -> Self {
        Self(vec![0; REPETICOES])
    }

    pub fn de_hex(texto: &str) -> Option<Self> {
        let b = texto.split(' ').map(|x| u8::from_str_radix(x, 16)).collect::<Result<Vec<_>, _>>().ok()?;
        (b.len() >= REPETICOES).then_some(Self(b))
    }

    pub fn hex(&self) -> String {
        self.0.iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" ")
    }

    /// Sem as repetições.
    pub fn bytes_dos_eventos(&self) -> usize {
        self.0.len() - REPETICOES
    }

    pub fn forma(&self) -> Forma {
        let b = &self.0;
        if *self == Self::vazia() {
            return Forma::Vazia;
        }
        // O fim precisa ser o primeiro que uma leitura encontraria.
        let com_fim = [&b[..], &FIM].concat();
        let repeticoes = u16::from_le_bytes([b[0], b[1]]);
        let tem_eventos = b.len() > REPETICOES;
        if b.len() > TAMANHO_MAX || fim(&com_fim) != Some(b.len()) || repeticoes == 0 {
            return Forma::Intocavel;
        }
        let (mut eventos, mut so_teclas, mut apertadas) = (vec![], true, BTreeSet::new());
        let mut i = REPETICOES;
        while i < b.len() {
            let e = &b[i..i + tamanho_do_evento(&b[i..])];
            i += e.len();
            if e[0] == MOVIMENTO {
                so_teclas = false;
                continue;
            }
            let atraso = if e.len() == 2 { u16::from(e[1] & !APERTA) } else { u16::from_le_bytes([e[2], e[3]]) };
            let evento = Evento { codigo: e[0], aperta: e[1] & APERTA != 0, atraso };
            if evento.aperta {
                apertadas.insert(evento.codigo);
            } else {
                apertadas.remove(&evento.codigo);
            }
            eventos.push(evento);
        }
        let m = Macro { repeticoes, eventos };
        if so_teclas && montar(&m).is_ok() {
            return Forma::Editavel(m);
        }
        Forma::Preservada { solta: tem_eventos && apertadas.is_empty() }
    }

    /// As páginas a enviar, em ordem. A última sempre vai, mesmo só com zeros, para
    /// que a macro nunca fique sem fim. `None` se o app não pode gravá-la.
    pub fn quadros(&self, indice: u8) -> Option<Vec<Quadro>> {
        if indice >= QUANTAS || self.forma() == Forma::Intocavel {
            return None;
        }
        let tudo = [&self.0[..], &FIM].concat();
        let paginas = tudo.chunks(POR_PAGINA);
        let ultima = paginas.len() - 1;
        let quadro = |(n, p): (usize, &[u8])| {
            let cabeca = [indice, n as u8, POR_PAGINA as u8, u8::from(n == ultima), 0, 0, 0];
            montar_quadro(CMD_GRAVAR, &[&cabeca, p].concat(), Checksum::Bit7)
        };
        Some(paginas.enumerate().map(quadro).collect())
    }
}

#[cfg(test)]
pub mod testes {
    use super::*;

    pub fn toque(codigo: u8, atraso: u16) -> [Evento; 2] {
        [true, false].map(|aperta| Evento { codigo, aperta, atraso })
    }
    pub fn toques(n: usize, atraso: u16) -> Vec<Evento> {
        (0..n).flat_map(|i| toque(4 + (i % 26) as u8, atraso)).collect()
    }
    pub fn uma_vez(eventos: Vec<Evento>) -> Macro {
        Macro { repeticoes: 1, eventos }
    }
    pub fn crua(b: &[u8]) -> MacroCrua {
        let mut m = [0; 256];
        m[..b.len()].copy_from_slice(b);
        MacroCrua::de_leitura(&m)
    }
    fn ev(codigo: u8, aperta: bool, atraso: u16) -> Evento {
        Evento { codigo, aperta, atraso }
    }

    #[test]
    fn quadros_conferidos_no_site() {
        for (indice, codigo, esperado) in [
            (0, 4, [0x0B, 0, 0, 0x38, 1, 0, 0, 0xBB, 1, 0, 4, 0x8A, 4, 0x0A]),
            (1, 5, [0x0B, 1, 0, 0x38, 1, 0, 0, 0xBA, 1, 0, 5, 0x8A, 5, 0x0A]),
            (2, 6, [0x0B, 2, 0, 0x38, 1, 0, 0, 0xB9, 1, 0, 6, 0x8A, 6, 0x0A]),
        ] {
            let q = montar(&uma_vez(toque(codigo, 10).to_vec())).unwrap().quadros(indice).unwrap();
            assert_eq!(q.len(), 1);
            assert_eq!(q[0][..14], esperado);
            assert_eq!(q[0][14..], [0; 50]);
        }
        let lenta = montar(&uma_vez(vec![ev(4, true, 10), ev(4, false, 500)])).unwrap();
        assert_eq!(lenta.hex(), "01 00 04 8A 04 00 F4 01");
        let duas = montar(&uma_vez(toques(20, 10))).unwrap().quadros(0).unwrap();
        assert_eq!(duas[0][..8], [0x0B, 0, 0, 0x38, 0, 0, 0, 0xBC]);
        assert_eq!(duas[1][..8], [0x0B, 0, 1, 0x38, 1, 0, 0, 0xBA]);
        let limpar = MacroCrua::vazia().quadros(0).unwrap();
        assert_eq!((limpar.len(), &limpar[0][..8]), (1, &[0x0B, 0, 0, 0x38, 1, 0, 0, 0xBB][..]));
        assert_eq!(limpar[0][8..], [0; 56]);
    }

    /// Eventos que somam `n` bytes, par.
    fn com(n: usize) -> Macro {
        let longo = n % 4 == 2;
        let mut e = toques((n - if longo { 6 } else { 0 }) / 4, 10);
        if longo {
            e.extend([ev(0x2C, true, 10), ev(0x2C, false, 300)]);
        }
        uma_vez(e)
    }

    #[test]
    fn numero_de_paginas_nas_bordas() {
        // Eventos, páginas.
        for (n, paginas) in [(48, 1), (50, 1), (52, 2), (54, 2), (56, 2), (58, 2), (106, 2), (108, 3), (162, 3), (164, 4), (218, 4)] {
            let m = com(n);
            let c = montar(&m).unwrap();
            assert_eq!(c.bytes_dos_eventos(), n);
            let q = c.quadros(3).unwrap();
            assert_eq!(q.len(), paginas, "{n}");
            for (i, q) in q.iter().enumerate() {
                assert_eq!(q[1..5], [3, i as u8, 56, u8::from(i + 1 == paginas)]);
            }
            let juntas: Vec<u8> = q.iter().flat_map(|q| q[8..].to_vec()).collect();
            assert_eq!(fim(&juntas), Some(n + 2), "os 4 zeros sempre vão");
            assert!(juntas[n + 2..].iter().all(|b| *b == 0));
            assert_eq!(MacroCrua::de_leitura(&juntas).forma(), Forma::Editavel(m));
        }
        assert!(montar(&com(220)).is_err());
        // Só na forma crua o tamanho é ímpar: 219 não cabe.
        let mut b = montar(&com(218)).unwrap().0;
        b.push(4);
        assert!(MacroCrua(b).quadros(0).is_none());
    }

    #[test]
    fn a_ultima_pagina_vai_mesmo_so_com_zeros() {
        let q = montar(&uma_vez(toques(13, 10))).unwrap().quadros(0).unwrap();
        assert_eq!(q.len(), 2);
        assert_eq!(q[1][8..], [0; 56]);
        // Um atraso longo cortado entre as páginas.
        let mut e = toques(13, 10);
        e.extend([ev(0x2C, true, 1000), ev(0x2C, false, 10)]);
        let q = montar(&uma_vez(e)).unwrap().quadros(0).unwrap();
        assert_eq!((&q[0][62..64], &q[1][8..10]), (&[0x2C, 0x80][..], &[0xE8, 3][..]));
    }

    #[test]
    fn recusa_o_que_o_teclado_nao_pode_receber() {
        let a = toque(4, 10);
        for (m, motivo) in [
            (Macro { repeticoes: 0, eventos: a.to_vec() }, "repetições"),
            (uma_vez(vec![]), "sem eventos"),
            (uma_vez(vec![ev(4, true, 0), ev(4, false, 10)]), "atraso 0"),
            (uma_vez(vec![ev(4, true, 10), ev(4, false, 0)]), "atraso 0 no último"),
            (uma_vez(vec![ev(4, true, 10)]), "presa"),
            (uma_vez(vec![ev(4, true, 10), ev(5, true, 10), ev(4, false, 10)]), "uma presa"),
            (uma_vez(vec![ev(4, false, 10)]), "solta sem apertar"),
            (uma_vez(vec![ev(4, true, 10), ev(4, true, 10), ev(4, false, 10)]), "aperta duas vezes"),
            (uma_vez(toque(0, 10).to_vec()), "código 0"),
            (uma_vez(toque(0x66, 10).to_vec()), "fora da lista"),
            (uma_vez(toque(0xF5, 10).to_vec()), "botão que não existe"),
            (uma_vez(toque(0xF9, 10).to_vec()), "movimento"),
        ] {
            assert!(montar(&m).is_err(), "{motivo}");
        }
        for c in [0x04, 0x65, 0x87, 0x8B, 0xE0, 0xE7, 0xF0, 0xF4] {
            for atraso in [1, 127, 128, 256, 65535] {
                let m = Macro { repeticoes: 65535, eventos: toque(c, atraso).to_vec() };
                assert_eq!(montar(&m).unwrap().forma(), Forma::Editavel(m));
            }
        }
        assert!(MacroCrua::vazia().quadros(16).is_none());
    }

    #[test]
    fn reconhece_cada_forma() {
        let solta = |s| Forma::Preservada { solta: s };
        assert_eq!(crua(&[]).forma(), Forma::Vazia);
        // O que sobra depois dos 4 zeros não conta.
        assert_eq!(crua(&[0, 0, 0, 0, 0, 0, 4, 0x8A]).forma(), Forma::Vazia);
        for (b, forma, motivo) in [
            (&[1, 0, 0xF9, 5, 1, 1][..], solta(true), "movimento"),
            (&[1, 0, 0xF9, 5, 0, 0, 4, 0x8A, 4, 10], solta(true), "movimento parado"),
            (&[1, 0, 0xF9, 0, 1, 1, 0, 1], solta(true), "movimento de atraso longo"),
            (&[1, 0, 4, 0x8A], solta(false), "presa"),
            (&[1, 0], solta(false), "sem eventos"),
            (&[1, 0, 4, 0x80, 0, 0, 4, 10], solta(true), "atraso 0"),
            (&[1, 0, 0x66, 0x8A, 0x66, 10], solta(true), "código que o app não cria"),
            (&[0, 0, 4, 0x8A, 4, 10], Forma::Intocavel, "repetições 0 com eventos"),
            (&[7; 256], Forma::Intocavel, "sem fim"),
        ] {
            assert_eq!(crua(b).forma(), forma, "{motivo}");
        }
        // Tem fim, mas não caberia nas 4 páginas.
        let mut longa = vec![1, 0];
        (0..110).for_each(|_| longa.extend([4, 10]));
        assert_eq!(crua(&longa).forma(), Forma::Intocavel);
        // A mesma macro escrita de outro jeito: editável, e com os bytes dela.
        let outra = crua(&[1, 0, 4, 0x80, 10, 0, 4, 10]);
        assert_eq!(outra.forma(), Forma::Editavel(uma_vez(toque(4, 10).to_vec())));
        assert_eq!(outra.quadros(0).unwrap()[0][8..16], [1, 0, 4, 0x80, 10, 0, 4, 10]);
    }

    #[test]
    fn o_conteudo_nao_aparece_no_debug() {
        let m = uma_vez(toque(0x2A, 77).to_vec());
        let c = montar(&m).unwrap();
        let texto = format!("{m:?} {c:?} {:?}", c.forma());
        assert!(!["42", "77", "2A", "4D"].iter().any(|n| texto.contains(n)), "{texto}");
        assert_eq!(MacroCrua::de_hex(&c.hex()), Some(c));
    }
}
