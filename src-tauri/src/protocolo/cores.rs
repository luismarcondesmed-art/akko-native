//! Cor de cada tecla, em cinco padrões. Bytes em docs/PROTOCOLO.md, seção 9.
use super::quadro::{Checksum, Quadro, TAMANHO, montar};
use super::tecla;

pub const CMD_GRAVAR: u8 = 0x0C;
/// Acima disto, o firmware de outro teclado escreve fora da memória dos padrões.
pub const PADROES: u8 = 5;
/// R, G e B de cada índice da matriz, com ou sem tecla.
pub const TAMANHO_DAS_CORES: usize = 128 * 3;
/// O site não envia os dois últimos índices, onde não há tecla.
pub const ENVIADOS: usize = 126 * 3;
const POR_PAGINA: usize = 56;

pub type Cores = [u8; TAMANHO_DAS_CORES];

/// As sete páginas, na ordem. `None` se o padrão não existe.
pub fn quadros(padrao: u8, cores: &Cores) -> Option<Vec<Quadro>> {
    if padrao >= PADROES {
        return None;
    }
    let paginas = cores[..ENVIADOS].chunks(POR_PAGINA);
    let ultima = paginas.len() - 1;
    let quadro = |(n, dados): (usize, &[u8])| {
        let cabecalho = [padrao, 0xFF, n as u8, dados.len() as u8, (n == ultima) as u8];
        let mut q = montar(CMD_GRAVAR, &cabecalho, Checksum::Bit7);
        q[TAMANHO - POR_PAGINA..][..dados.len()].copy_from_slice(dados);
        q
    };
    Some(paginas.enumerate().map(quadro).collect())
}

/// Compara só o que a gravação alcança.
pub fn iguais(a: &Cores, b: &Cores) -> bool {
    a[..ENVIADOS] == b[..ENVIADOS]
}

pub fn escrever(cor: &[u8]) -> String {
    format!("#{:02X}{:02X}{:02X}", cor[0], cor[1], cor[2])
}

pub fn ler(texto: &str) -> Option<[u8; 3]> {
    let h = texto.strip_prefix('#').filter(|h| h.len() == 6 && h.bytes().all(|c| c.is_ascii_hexdigit()))?;
    let [_, r, g, b] = u32::from_str_radix(h, 16).ok()?.to_be_bytes();
    Some([r, g, b])
}

/// Troca a cor de uma tecla. O erro explica a recusa.
pub fn pintar(cores: &mut Cores, indice: u8, texto: &str) -> Result<(), String> {
    if tecla::fabrica(indice).is_none() {
        return Err(format!("Não há tecla na posição {indice}"));
    }
    let cor = ler(texto).ok_or_else(|| format!("Cor inválida: {texto}"))?;
    cores[indice as usize * 3..][..3].copy_from_slice(&cor);
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn sete_paginas_como_as_do_site() {
        let mut c = [0; TAMANHO_DAS_CORES];
        for (i, b) in c.iter_mut().enumerate() {
            *b = i as u8;
        }
        let q = quadros(0, &c).unwrap();
        assert_eq!(q.len(), 7);
        assert_eq!(q[0][..8], [0x0C, 0, 0xFF, 0, 0x38, 0, 0, 0xBC]);
        assert_eq!(q[6][..8], [0x0C, 0, 0xFF, 6, 0x2A, 1, 0, 0xC3]);
        let dados: Vec<u8> = q.iter().flat_map(|q| q[8..8 + q[4] as usize].to_vec()).collect();
        assert_eq!(dados, c[..378]);
        assert!(q[6][50..].iter().all(|b| *b == 0));
        assert!(quadros(4, &c).is_some() && quadros(5, &c).is_none());
    }

    #[test]
    fn pinta_so_onde_ha_tecla() {
        let mut c = [0; TAMANHO_DAS_CORES];
        pintar(&mut c, 3, "#0A0bFF").unwrap();
        assert_eq!((c[9..12].to_vec(), escrever(&c[9..12])), (vec![10, 11, 255], "#0A0BFF".into()));
        for (indice, cor) in [(10, "#FFFFFF"), (127, "#FFFFFF"), (128, "#FFFFFF"), (3, "FFFFFF"), (3, "#FFF"), (3, "#GGGGGG")] {
            assert!(pintar(&mut c, indice, cor).is_err(), "{indice} {cor}");
        }
    }
}
