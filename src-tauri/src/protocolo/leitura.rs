//! Decodificação das respostas de leitura. Todas recebem o quadro já com o eco
//! conferido pelo transporte.
use super::quadro::Quadro;
use super::sono::Tempos;
use serde::Serialize;

pub const CMD_VERSAO_RADIO: u8 = 0x80;
pub const CMD_PERFIL: u8 = 0x84;
pub const CMD_DEBOUNCE: u8 = 0x86;
pub const CMD_LUZ_PRINCIPAL: u8 = 0x87;
pub const CMD_LUZ_LATERAL: u8 = 0x88;
pub const CMD_OPCOES: u8 = 0x89;
pub const CMD_IDENTIFICACAO: u8 = 0x8F;
pub const CMD_SONO: u8 = 0x91;

fn u16le(q: &Quadro, i: usize) -> u16 {
    u16::from_le_bytes([q[i], q[i + 1]])
}

/// Verdadeiro quando a resposta não traz nada além do que foi enviado. Nesse
/// caso "valor zero" e "comando não tratado" são indistinguíveis.
fn so_eco(q: &Quadro) -> bool {
    q[1..7].iter().chain(&q[8..]).all(|b| *b == 0)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identificacao {
    pub id: u32,
    pub versao: u16,
    pub bootloader: bool,
}

impl Identificacao {
    pub fn ler(q: &Quadro) -> Self {
        Self {
            id: u32::from_le_bytes([q[1], q[2], q[3], q[4]]),
            versao: u16le(q, 7),
            bootloader: q[9] == 1,
        }
    }

    /// Versão em BCD, como o site e o Windows mostram: 0x0109 é "1.09".
    pub fn firmware(&self) -> String {
        format!("{:X}.{:02X}", self.versao >> 8, self.versao & 0xFF)
    }
}

/// `None` quando o teclado responde 0 (desconhecida).
pub fn versao_radio(q: &Quadro) -> Option<u16> {
    Some(u16le(q, 1)).filter(|v| *v != 0)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Perfil {
    /// De 1 a 4, como o usuário conta.
    pub numero: u8,
}

/// O zero, igual ao pedido, é mesmo o perfil 1: Fn+F10 no aparelho mostrou isso
/// (docs/PROTOCOLO.md, seção 2).
pub fn perfil(q: &Quadro) -> Option<Perfil> {
    (q[1] < 4).then(|| Perfil { numero: q[1] + 1 })
}

pub fn debounce(q: &Quadro) -> u8 {
    q[1]
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Opcoes {
    pub sistema: u8,
    pub camada_fn: u8,
    pub troca_wasd: bool,
    pub confirmado: bool,
}

pub fn opcoes(q: &Quadro) -> Opcoes {
    Opcoes { sistema: q[1], camada_fn: q[2], troca_wasd: q[5] == 1, confirmado: !so_eco(q) }
}

/// Tempos em segundos; 0 = nunca.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sono {
    pub bluetooth_leve: u16,
    pub radio_leve: u16,
    pub bluetooth_profundo: u16,
    pub radio_profundo: u16,
}

impl Sono {
    pub fn de(t: &Tempos) -> Self {
        let campo = |i| u16::from_le_bytes([t[i], t[i + 1]]);
        Self { bluetooth_leve: campo(0), radio_leve: campo(2), bluetooth_profundo: campo(4), radio_profundo: campo(6) }
    }
}

pub fn sono(q: &Quadro) -> Sono {
    Sono::de(&q[8..16].try_into().expect("oito bytes"))
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "tipo", rename_all = "camelCase")]
pub enum Cor {
    ArcoIris,
    Fixa { hex: String },
    /// Valor fora da tabela conhecida.
    Desconhecida { codigo: u8 },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Opcao {
    pub codigo: u8,
    /// `None` se o código não está na tabela do efeito.
    pub nome: Option<&'static str>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Luz {
    pub modo: u8,
    /// `None` se o modo não está na tabela do modelo.
    pub nome: Option<&'static str>,
    /// `None` se o efeito não tem opções.
    pub opcao: Option<Opcao>,
    /// 0 a 4; `None` se o valor lido está fora da faixa.
    pub brilho: Option<u8>,
    /// Já na escala "maior é mais rápido". `None` se o efeito não tem
    /// velocidade ou se o valor está fora da faixa.
    pub velocidade: Option<u8>,
    pub velocidade_max: u8,
    /// `None` se o efeito não usa cor configurável.
    pub cor: Option<Cor>,
}

pub(super) const BRILHO_MAX: u8 = 4;
pub(super) const VELOCIDADE_MAX_PRINCIPAL: u8 = 4;
pub(super) const VELOCIDADE_MAX_LATERAL: u8 = 3;
pub(super) const MODO_MUSICA: u8 = 22;

pub(super) struct Efeito {
    pub nome: &'static str,
    pub velocidade: bool,
    pub cor: bool,
    pub opcoes: &'static [(u8, &'static str)],
}

const fn efeito(nome: &'static str, velocidade: bool, cor: bool, opcoes: &'static [(u8, &'static str)]) -> Option<Efeito> {
    Some(Efeito { nome, velocidade, cor, opcoes })
}

/// Tabela de docs/dados/dispositivo-3095.json.
pub(super) fn efeito_principal(modo: u8) -> Option<Efeito> {
    match modo {
        1 => efeito("Fixa", false, true, &[]),
        2 => efeito("Respiração", true, true, &[]),
        3 => efeito("Neon", true, false, &[]),
        4 => efeito("Onda", true, true, &[(2, "para baixo"), (3, "para cima")]),
        5 => efeito("Ondulação", true, true, &[]),
        6 => efeito("Gotas", true, true, &[]),
        7 => efeito("Cobra", true, true, &[(0, "em Z"), (1, "espiral")]),
        8 => efeito("Ao toque", true, true, &[]),
        9 => efeito("Convergência", true, true, &[]),
        10 => efeito("Onda senoidal", true, true, &[]),
        11 => efeito("Caleidoscópio", true, true, &[(0, "para fora"), (1, "para dentro")]),
        12 => efeito("Onda em linha", true, true, &[]),
        13 => efeito(
            "Cores por tecla",
            false,
            false,
            &[(0, "padrão 1"), (1, "padrão 2"), (2, "padrão 3"), (3, "padrão 4"), (4, "padrão 5")],
        ),
        14 => efeito("Laser", true, true, &[]),
        15 => efeito("Onda circular", true, true, &[(0, "anti-horário"), (1, "horário")]),
        16 => efeito("Cintilação", true, true, &[]),
        17 => efeito("Chuva", true, true, &[]),
        18 => efeito("Meteoro", true, true, &[]),
        19 => efeito("Apaga ao toque", true, true, &[]),
        21 => efeito("Cor da tela", false, false, &[]),
        22 => efeito("Música", false, true, &[(0, "vertical"), (1, "separado"), (2, "interseção")]),
        23 => efeito("Trem", true, true, &[]),
        24 => efeito("Fogos", true, true, &[(0, "direita"), (1, "esquerda")]),
        _ => None,
    }
}

pub(super) fn efeito_lateral(modo: u8) -> Option<Efeito> {
    match modo {
        0 => efeito("Desligada", false, false, &[]),
        1 => efeito("Fixa", false, true, &[]),
        2 => efeito("Respiração", true, true, &[]),
        3 => efeito("Neon", true, false, &[]),
        4 => efeito("Onda", true, true, &[]),
        5 => efeito("Cobra", true, true, &[]),
        _ => None,
    }
}

fn cor(codigo: u8, rgb: [u8; 3]) -> Cor {
    let fixa = |hex: &str| Cor::Fixa { hex: hex.to_string() };
    match codigo {
        0 => fixa("#FF0000"),
        1 => fixa("#00FF00"),
        2 => fixa("#0000FF"),
        3 => fixa("#FF5500"),
        4 => fixa("#7700FF"),
        5 => fixa("#FFFF00"),
        6 => fixa("#FFFFFF"),
        7 => Cor::ArcoIris,
        8 => cor_rgb(rgb),
        _ => Cor::Desconhecida { codigo },
    }
}

fn cor_rgb(rgb: [u8; 3]) -> Cor {
    // O branco viaja como FA FF FA.
    let [r, g, b] = if rgb == [0xFA, 0xFF, 0xFA] { [0xFF; 3] } else { rgb };
    Cor::Fixa { hex: format!("#{r:02X}{g:02X}{b:02X}") }
}

fn luz(q: &Quadro, efeito: Option<Efeito>, velocidade_max: u8, velocidade: Option<u8>, musica: bool) -> Luz {
    let (codigo, rgb) = (q[4] & 0x0F, [q[5], q[6], q[7]]);
    let opcao = q[4] >> 4;
    Luz {
        modo: q[1],
        nome: efeito.as_ref().map(|e| e.nome),
        opcao: efeito.as_ref().filter(|e| !e.opcoes.is_empty()).map(|e| Opcao {
            codigo: opcao,
            nome: e.opcoes.iter().find(|(n, _)| *n == opcao).map(|(_, t)| *t),
        }),
        brilho: Some(q[3]).filter(|b| *b <= BRILHO_MAX),
        velocidade: velocidade.filter(|_| efeito.as_ref().is_some_and(|e| e.velocidade)),
        velocidade_max,
        cor: efeito.filter(|e| e.cor).map(|_| match (musica, codigo) {
            (true, 0) => Cor::ArcoIris,
            (true, 4) => cor_rgb(rgb),
            (true, _) => Cor::Desconhecida { codigo },
            _ => cor(codigo, rgb),
        }),
    }
}

pub fn luz_principal(q: &Quadro) -> Luz {
    // Nesta luz a velocidade viaja invertida.
    let velocidade = VELOCIDADE_MAX_PRINCIPAL.checked_sub(q[2]);
    luz(q, efeito_principal(q[1]), VELOCIDADE_MAX_PRINCIPAL, velocidade, q[1] == MODO_MUSICA)
}

pub fn luz_lateral(q: &Quadro) -> Luz {
    let velocidade = Some(q[2]).filter(|v| *v <= VELOCIDADE_MAX_LATERAL);
    luz(q, efeito_lateral(q[1]), VELOCIDADE_MAX_LATERAL, velocidade, false)
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::simulado::{captura, quadro};

    #[test]
    fn identificacao_real() {
        let i = Identificacao::ler(&captura("8F"));
        assert_eq!(i, Identificacao { id: 3095, versao: 0x0109, bootloader: false });
        assert_eq!(i.firmware(), "1.09");
    }

    #[test]
    fn respostas_reais_que_podem_ser_so_eco() {
        assert_eq!(versao_radio(&captura("80")), None);
        assert_eq!(perfil(&captura("84")), Some(Perfil { numero: 1 }));
        assert_eq!(
            opcoes(&captura("89")),
            Opcoes { sistema: 0, camada_fn: 0, troca_wasd: false, confirmado: false }
        );
        for c in ["85", "97"] {
            assert!(so_eco(&captura(c)), "{c}");
        }
        assert!(!so_eco(&captura("86")));
    }

    #[test]
    fn perfil_fora_da_faixa_nao_e_inventado() {
        assert_eq!(perfil(&quadro(&[0x84, 2])), Some(Perfil { numero: 3 }));
        assert_eq!(perfil(&quadro(&[0x84, 4])), None);
    }

    #[test]
    fn debounce_real() {
        assert_eq!(debounce(&captura("86")), 3);
    }

    #[test]
    fn sono_real() {
        assert_eq!(
            sono(&captura("91")),
            Sono { bluetooth_leve: 120, radio_leve: 120, bluetooth_profundo: 900, radio_profundo: 600 }
        );
    }

    #[test]
    fn luz_principal_real() {
        let l = luz_principal(&captura("87"));
        assert_eq!((l.modo, l.nome, l.brilho), (1, Some("Fixa"), Some(4)));
        assert_eq!(l.cor, Some(Cor::ArcoIris));
        assert_eq!(l.velocidade, None, "a luz fixa não tem velocidade");
    }

    #[test]
    fn luz_lateral_real() {
        let l = luz_lateral(&captura("88"));
        assert_eq!((l.modo, l.nome, l.brilho, l.velocidade), (4, Some("Onda"), Some(4), Some(3)));
        assert_eq!(l.cor, Some(Cor::ArcoIris));
    }

    #[test]
    fn velocidade_da_principal_e_invertida() {
        assert_eq!(luz_principal(&quadro(&[0x87, 2, 1, 4, 7])).velocidade, Some(3));
        assert_eq!(luz_principal(&quadro(&[0x87, 2, 9, 4, 7])).velocidade, None);
    }

    #[test]
    fn cores() {
        let c = |b: &[u8]| luz_principal(&quadro(b)).cor;
        let fixa = |h: &str| Some(Cor::Fixa { hex: h.into() });
        assert_eq!(c(&[0x87, 1, 4, 4, 8, 0, 0xFF, 0xFF]), fixa("#00FFFF"));
        assert_eq!(c(&[0x87, 1, 4, 4, 8, 0xFA, 0xFF, 0xFA]), fixa("#FFFFFF"));
        assert_eq!(c(&[0x87, 1, 4, 4, 3]), fixa("#FF5500"));
        assert_eq!(c(&[0x87, 1, 4, 4, 12]), Some(Cor::Desconhecida { codigo: 12 }));
        assert_eq!(c(&[0x87, 3, 4, 4, 7]), None, "neon não usa cor");
        assert_eq!(c(&[0x87, 22, 4, 4, 0]), Some(Cor::ArcoIris));
        assert_eq!(c(&[0x87, 22, 4, 4, 4, 1, 2, 3]), fixa("#010203"));
    }

    #[test]
    fn valores_fora_da_faixa_nao_sao_inventados() {
        let l = luz_principal(&quadro(&[0x87, 99, 0, 7, 0x20]));
        assert_eq!((l.nome, l.brilho, l.opcao, l.cor), (None, None, None, None));
        let opcao = |b| luz_principal(&quadro(&[0x87, 4, 0, 4, b])).opcao;
        assert_eq!(opcao(0x37), Some(Opcao { codigo: 3, nome: Some("para cima") }));
        assert_eq!(opcao(0x07), Some(Opcao { codigo: 0, nome: None }));
    }
}
