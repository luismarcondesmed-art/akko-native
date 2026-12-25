//! Função de uma tecla em um perfil. Contrato em docs/contratos/F12.md.
use super::macros;
use super::perfil;
use super::quadro::{Checksum, Quadro, montar};
use serde::Serialize;

pub const CMD_LER: u8 = 0x8A;
pub const CMD_GRAVAR: u8 = 0x0A;
/// Posições na matriz, inclusive as que não têm tecla neste modelo.
pub const POSICOES: usize = 128;
pub const VALORES_POR_PAGINA: usize = 16;

/// O que uma tecla faz (docs/PROTOCOLO.md, seção 7).
pub type Valor = [u8; 4];
pub type Matriz = [Valor; POSICOES];

pub const FN: Valor = [0x0A, 0x01, 0, 0];
/// Onde está a tecla Fn. Ela só aceita a própria função, para que nenhum engano
/// deixe o teclado sem os atalhos que trocam de perfil e de conexão.
pub const INDICE_DA_FN: u8 = 77;
/// Primeiro byte de uma tecla que toca uma macro.
pub const DE_MACRO: u8 = 0x09;
const INDICE_DA_CAL: u8 = 78;
const CALCULADORA: Valor = [0x03, 0x00, 0x92, 0x01];

/// Índice e uso HID de fábrica das 86 teclas comuns. Lido do perfil 1 do aparelho
/// (docs/dados/captura-2026-12-22.txt) e igual ao do site.
const TECLAS_COMUNS: [(u8, u8); 86] = [
    (0, 0x29), (1, 0x35), (2, 0x2B), (3, 0x39), (4, 0xE1), (5, 0xE0), (6, 0x3A), (7, 0x1E), (8, 0x14),
    (9, 0x04), (11, 0xE3), (12, 0x3B), (13, 0x1F), (14, 0x1A), (15, 0x16), (16, 0x1D), (17, 0xE2),
    (18, 0x3C), (19, 0x20), (20, 0x08), (21, 0x07), (22, 0x1B), (24, 0x3D), (25, 0x21), (26, 0x15),
    (27, 0x09), (28, 0x06), (30, 0x3E), (31, 0x22), (32, 0x17), (33, 0x0A), (34, 0x19), (36, 0x3F),
    (37, 0x23), (38, 0x1C), (39, 0x0B), (40, 0x05), (41, 0x2C), (42, 0x40), (43, 0x24), (44, 0x18),
    (45, 0x0D), (46, 0x11), (48, 0x41), (49, 0x25), (50, 0x0C), (51, 0x0E), (52, 0x10), (54, 0x42),
    (55, 0x26), (56, 0x12), (57, 0x0F), (58, 0x36), (60, 0x43), (61, 0x27), (62, 0x13), (63, 0x33),
    (64, 0x37), (65, 0xE6), (66, 0x44), (67, 0x2D), (68, 0x2F), (69, 0x34), (70, 0x38), (71, 0xE7),
    (72, 0x45), (73, 0x2E), (74, 0x30), (76, 0xE5), (79, 0x2A), (80, 0x31), (81, 0x28), (83, 0xE4),
    (84, 0x46), (85, 0x49), (86, 0x4C), (89, 0x50), (90, 0x47), (91, 0x4A), (92, 0x4D), (94, 0x52),
    (95, 0x51), (96, 0x48), (97, 0x4B), (98, 0x4E), (101, 0x4F),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Grupo {
    Tecla,
    Midia,
    Atalhos,
    Mouse,
    Fn,
    Desativada,
}

/// Funções que não são uma tecla comum. Macros e combinações livres não entram,
/// nem as que o site não oferece para este modelo (docs/contratos/F12.md).
const FUNCOES: [(&str, Grupo, Valor); 23] = [
    ("midia_anterior", Grupo::Midia, [0x03, 0x00, 0xB6, 0x00]),
    ("midia_proxima", Grupo::Midia, [0x03, 0x00, 0xB5, 0x00]),
    ("midia_parar", Grupo::Midia, [0x03, 0x00, 0xB7, 0x00]),
    ("midia_tocar_pausar", Grupo::Midia, [0x03, 0x00, 0xCD, 0x00]),
    ("midia_player", Grupo::Midia, [0x03, 0x00, 0x83, 0x01]),
    ("mudo", Grupo::Midia, [0x03, 0x00, 0xE2, 0x00]),
    ("volume_menos", Grupo::Midia, [0x03, 0x00, 0xEA, 0x00]),
    ("volume_mais", Grupo::Midia, [0x03, 0x00, 0xE9, 0x00]),
    ("calculadora", Grupo::Atalhos, [0x03, 0x00, 0x92, 0x01]),
    ("email", Grupo::Atalhos, [0x03, 0x00, 0x8A, 0x01]),
    ("meu_computador", Grupo::Atalhos, [0x03, 0x00, 0x94, 0x01]),
    ("busca", Grupo::Atalhos, [0x03, 0x00, 0x21, 0x02]),
    ("pagina_inicial", Grupo::Atalhos, [0x03, 0x00, 0x23, 0x02]),
    ("atualizar", Grupo::Atalhos, [0x03, 0x00, 0x27, 0x02]),
    ("brilho_tela_menos", Grupo::Midia, [0x03, 0x00, 0x70, 0x00]),
    ("brilho_tela_mais", Grupo::Midia, [0x03, 0x00, 0x6F, 0x00]),
    ("fn", Grupo::Fn, [0x0A, 0x01, 0x00, 0x00]),
    ("mouse_esquerdo", Grupo::Mouse, [0x01, 0x00, 0xF0, 0x00]),
    ("mouse_direito", Grupo::Mouse, [0x01, 0x00, 0xF1, 0x00]),
    ("mouse_meio", Grupo::Mouse, [0x01, 0x00, 0xF2, 0x00]),
    ("mouse_voltar", Grupo::Mouse, [0x01, 0x00, 0xF3, 0x00]),
    ("mouse_avancar", Grupo::Mouse, [0x01, 0x00, 0xF4, 0x00]),
    ("desativada", Grupo::Desativada, [0x00, 0x00, 0x00, 0x00]),
];

/// Usos HID de teclado que uma tecla comum pode ter.
pub(super) fn usos() -> impl Iterator<Item = u8> {
    (0x04..=0x65).chain(0x87..=0x8B).chain(0xE0..=0xE7)
}

/// As 102 teclas que o site oferece em uma combinação.
fn usos_de_combinacao() -> impl Iterator<Item = u8> {
    (0x04..=0x31).chain(0x33..=0x57).chain(0x59..=0x63).chain([0x65]).chain(0xE0..=0xE6)
}

/// `None` se a posição não é uma das 88 teclas.
pub fn fabrica(indice: u8) -> Option<Valor> {
    match indice {
        INDICE_DA_FN => Some(FN),
        INDICE_DA_CAL => Some(CALCULADORA),
        _ => TECLAS_COMUNS.iter().find(|(i, _)| *i == indice).map(|(_, uso)| [0, 0, *uso, 0]),
    }
}

/// O site grava uma tecla sozinha no segundo byte; o app e a fábrica, no terceiro.
pub fn normal(v: &Valor) -> Valor {
    match *v {
        [0, uso, 0, 0] => [0, 0, uso, 0],
        v => v,
    }
}

pub fn conhecida(v: &Valor) -> bool {
    matches!(v, [0, 0, uso, 0] if usos().any(|u| u == *uso)) || FUNCOES.iter().any(|f| f.2 == *v)
}

/// Duas ou três teclas diferentes, na ordem da escolha e sem buraco: "00E00600" é
/// Ctrl+C. Outra ordem é outro valor. Contrato em docs/contratos/F14.md.
pub fn combinacao(v: &Valor) -> bool {
    let [0, a, b, c] = *v else { return false };
    let da_lista = |u: u8| usos_de_combinacao().any(|x| x == u);
    da_lista(a) && da_lista(b) && a != b && (c == 0 || da_lista(c) && c != a && c != b)
}

/// Tipo (0 a 2) e índice (0 a 15) da macro que a tecla toca. Contrato em
/// docs/contratos/F18.md.
pub fn de_macro(v: &Valor) -> Option<(u8, u8)> {
    let [DE_MACRO, tipo @ 0..=2, indice, 0] = *v else { return None };
    (indice < macros::QUANTAS).then_some((tipo, indice))
}

/// Grava uma única tecla. `perfil` vai de 0 a 3. `None` se algum dado está fora
/// do que o app pode gravar.
pub fn quadro(perfil: u8, indice: u8, v: &Valor) -> Option<Quadro> {
    let pode = perfil < perfil::QUANTOS
        && fabrica(indice).is_some()
        && (conhecida(v) || combinacao(v) || de_macro(v).is_some())
        && (indice != INDICE_DA_FN || *v == FN);
    // O byte 7 é o do checksum.
    pode.then(|| montar(CMD_GRAVAR, &[perfil, indice, 0, 0, 1, 0, 0, v[0], v[1], v[2], v[3]], Checksum::Bit7))
}

/// `None` se não são os 512 bytes de um perfil.
pub fn matriz(b: &[u8]) -> Option<Matriz> {
    let (valores, resto) = b.as_chunks::<4>();
    valores.try_into().ok().filter(|_| resto.is_empty())
}

/// Só contam as posições que têm tecla.
pub fn tem_fn(m: &Matriz) -> bool {
    m.iter().enumerate().any(|(i, v)| *v == FN && fabrica(i as u8).is_some())
}

/// Como na tela e no arquivo: "00002900".
pub fn escrever(v: &Valor) -> String {
    format!("{:08X}", u32::from_be_bytes(*v))
}

pub fn ler(texto: &str) -> Option<Valor> {
    let certo = texto.len() == 8 && texto.bytes().all(|c| c.is_ascii_hexdigit());
    certo.then(|| u32::from_str_radix(texto, 16).ok()).flatten().map(u32::to_be_bytes)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Posicao {
    pub indice: u8,
    pub fabrica: String,
    /// A função dela não pode ser trocada.
    pub fixa: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Funcao {
    pub valor: String,
    pub grupo: Grupo,
    /// `None` nas teclas comuns: o uso HID já diz qual é.
    pub id: Option<&'static str>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Catalogo {
    pub posicoes: Vec<Posicao>,
    pub funcoes: Vec<Funcao>,
    /// Usos HID que podem entrar em uma combinação.
    pub combinaveis: Vec<u8>,
}

/// Tudo o que a tela pode oferecer.
pub fn catalogo() -> Catalogo {
    let comuns = usos().map(|u| Funcao { valor: escrever(&[0, 0, u, 0]), grupo: Grupo::Tecla, id: None });
    let outras = FUNCOES.iter().map(|(id, grupo, v)| Funcao { valor: escrever(v), grupo: *grupo, id: Some(id) });
    Catalogo {
        posicoes: (0..POSICOES as u8)
            .filter_map(|i| Some((i, fabrica(i)?)))
            .map(|(indice, v)| Posicao { indice, fabrica: escrever(&v), fixa: indice == INDICE_DA_FN })
            .collect(),
        funcoes: comuns.chain(outras).collect(),
        combinaveis: usos_de_combinacao().collect(),
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::simulado::captura;
    use serde_json::Value;

    fn dados(texto: &str) -> Value {
        serde_json::from_str(texto).unwrap()
    }
    fn aparelho() -> Matriz {
        matriz(&(0..8).flat_map(|p| captura(&format!("8A 00 FF {p:02X}"))).collect::<Vec<_>>()).unwrap()
    }

    #[test]
    fn fabrica_e_a_do_aparelho_e_so_nas_88_teclas() {
        let site = dados(include_str!("../../../docs/dados/matriz-3095.json"));
        let site = site["teclas"].as_array().unwrap();
        let lida = aparelho();
        assert_eq!(site.len(), 88);
        assert_eq!((0..=255).filter(|i| fabrica(*i).is_some()).count(), 88);
        for t in site {
            let i = t["indice"].as_u64().unwrap() as u8;
            assert_eq!(fabrica(i), Some(lida[i as usize]), "{i}");
            assert_eq!(ler(t["padrao"].as_str().unwrap()), fabrica(i), "{i}");
        }
    }

    #[test]
    fn funcoes_sao_as_da_lista_conhecida() {
        let lista = dados(include_str!("../../../docs/dados/codigos-teclas.json"));
        let nomes = lista["funcoes"].as_object().unwrap();
        let fora: Vec<_> = nomes.keys().filter(|n| !FUNCOES.iter().any(|f| f.0 == *n)).map(String::as_str).collect();
        let mut esperadas = [
            "desligar", "suspender", "acordar", "voltar", "bloquear_tela", "mostrar_area_trabalho", "explorador",
            "copiar", "colar",
        ];
        esperadas.sort();
        assert_eq!(fora, esperadas, "o site não oferece estas para o 3095");
        assert_eq!(normal(&[0, 4, 0, 0]), [0, 0, 4, 0]);
        assert_eq!(normal(&[0, 0xE0, 6, 0]), [0, 0xE0, 6, 0]);
        for (id, _, v) in FUNCOES {
            assert_eq!(ler(nomes[id].as_str().unwrap()), Some(v), "{id}");
        }
        // O 0 não é tecla, e 233 e 234 não são usos de teclado do padrão HID.
        let mut usos_da_lista: Vec<u8> =
            lista["hidParaTecla"].as_object().unwrap().keys().map(|k| k.parse().unwrap()).collect();
        usos_da_lista.retain(|u| ![0, 233, 234].contains(u));
        usos_da_lista.sort();
        assert_eq!(usos_da_lista, usos().collect::<Vec<_>>());
    }

    #[test]
    fn vetores_do_protocolo() {
        let q = quadro(0, 3, &[0, 0, 0x29, 0]).unwrap();
        assert_eq!(q[..12], [0x0A, 0, 3, 0, 0, 1, 0, 0xF1, 0, 0, 0x29, 0]);
        assert!(q[12..].iter().all(|b| *b == 0));
        assert_eq!(quadro(0, 3, &[0, 0, 0x39, 0]).unwrap()[..12], [0x0A, 0, 3, 0, 0, 1, 0, 0xF1, 0, 0, 0x39, 0]);
    }

    #[test]
    fn recusa_o_que_esta_fora_do_contrato() {
        let a = [0, 0, 4, 0];
        assert!(quadro(3, 90, &a).is_some());
        assert_eq!(quadro(4, 90, &a), None, "perfil");
        for i in [10, 103, 108, 127, 128, 255] {
            assert_eq!(quadro(0, i, &a), None, "posição {i}");
        }
        // Macro de tipo ou índice que não existe, combinação com buraco, uso inválido, tecla só na camada Fn.
        for v in [[9, 3, 0, 0], [9, 0, 16, 0], [9, 0, 0, 1], [0, 0, 0xE0, 4], [0, 0, 1, 0], [0, 0, 0x66, 0], [8, 0, 3, 1], [0xFF; 4]] {
            assert_eq!(quadro(0, 90, &v), None, "{v:02X?}");
        }
        assert_eq!(quadro(0, INDICE_DA_FN, &[9, 0, 0, 0]), None, "macro na Fn");
        assert_eq!(quadro(0, INDICE_DA_FN, &a), None, "a Fn é fixa");
        assert!(quadro(0, INDICE_DA_FN, &FN).is_some());
    }

    #[test]
    fn combinacoes_do_site() {
        // Ctrl+C, Ctrl+Shift+Esc, Ctrl+Shift, A+B, Ctrl+A+B, Ctrl+Alt+Shift, Win+L.
        for v in [
            [0, 0xE0, 6, 0],
            [0, 0xE0, 0xE1, 0x29],
            [0, 0xE0, 0xE1, 0],
            [0, 4, 5, 0],
            [0, 0xE0, 4, 5],
            [0, 0xE0, 0xE2, 0xE1],
            [0, 0xE3, 0x0F, 0],
        ] {
            let q = quadro(0, 90, &v).unwrap();
            assert_eq!((q[5], &q[8..12]), (1, &v[..]));
            assert!(!conhecida(&v), "{v:02X?}: não é da F12");
            assert_eq!(quadro(0, INDICE_DA_FN, &v), None);
        }
        assert_eq!(quadro(0, 90, &[0, 0xE0, 6, 0]).unwrap()[..12], [0x0A, 0, 90, 0, 0, 1, 0, 0x9A, 0, 0xE0, 6, 0]);
        for (v, motivo) in [
            ([0, 0xE0, 0, 0], "uma tecla só"),
            ([0, 0xE0, 0, 6], "buraco no meio"),
            ([0, 0, 0xE0, 6], "copiar da fábrica"),
            ([0, 6, 6, 0], "repetida"),
            ([0, 0xE0, 6, 0xE0], "primeira repetida"),
            ([0, 0xE0, 6, 6], "segunda repetida"),
            ([1, 0xE0, 6, 0], "outro tipo"),
            ([0, 3, 6, 0], "abaixo da lista"),
        ] {
            assert!(!combinacao(&v), "{motivo}");
        }
        for fora in [0x32, 0x58, 0x64, 0x66, 0x87, 0x8B, 0xE7, 0xF0] {
            for v in [[0, fora, 4, 0], [0, 4, fora, 0], [0, 4, 5, fora]] {
                assert!(!combinacao(&v), "{v:02X?}");
            }
        }
        assert_eq!(catalogo().combinaveis.len(), 102);
    }

    #[test]
    fn fn_so_conta_onde_ha_tecla() {
        let mut m = aparelho();
        assert!(tem_fn(&m));
        m[INDICE_DA_FN as usize] = [0; 4];
        assert!(!tem_fn(&m));
        m[127] = FN;
        assert!(!tem_fn(&m));
        m[90] = FN;
        assert!(tem_fn(&m));
    }

    #[test]
    fn catalogo_so_oferece_o_que_pode_ser_gravado() {
        let c = catalogo();
        assert_eq!((c.posicoes.len(), c.funcoes.len()), (88, 111 + FUNCOES.len()));
        for f in &c.funcoes {
            assert!(quadro(0, 90, &ler(&f.valor).unwrap()).is_some(), "{f:?}");
        }
        assert_eq!(c.posicoes.iter().filter(|p| p.fixa).count(), 1);
        for ruim in ["", "0000290", "000029000", "+0002900", "0000 900"] {
            assert_eq!(ler(ruim), None);
        }
    }
}
