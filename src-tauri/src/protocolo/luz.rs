//! Regras de gravação das luzes: o que cada efeito aceita e como um pedido vira
//! bytes. Contratos em docs/contratos/F07.md e F08.md.
use super::leitura::{
    self, BRILHO_MAX, Efeito, Luz, MODO_MUSICA, VELOCIDADE_MAX_LATERAL, VELOCIDADE_MAX_PRINCIPAL,
};
use super::quadro::{Checksum, Quadro, TAMANHO, montar};
use serde::{Deserialize, Serialize};

/// Bytes 1 a 7 do quadro: modo, velocidade, brilho, opção e cor, R, G, B.
pub type Bytes = [u8; 7];

const MODO_NEON: u8 = 3;
pub const MODO_CORES_POR_TECLA: u8 = 13;
const MODO_COR_DA_TELA: u8 = 21;
const ARCO_IRIS: u8 = 7;
const COR_FIXA: u8 = 8;
/// Como o branco viaja.
const BRANCO: [u8; 3] = [0xFA, 0xFF, 0xFA];
const LATERAL_DESLIGADA: u8 = 0;
/// Único quadro que o site usa para desligar a lateral.
const APAGADA: Bytes = [LATERAL_DESLIGADA, 0, 0, COR_FIXA, BRANCO[0], BRANCO[1], BRANCO[2]];
/// A cor que o site manda com as cores por tecla, onde ela não é usada.
const COR_DO_PADRAO: [u8; 3] = [0, 0xC8, 0xC8];
/// Como a lateral acende quando o app não sabe como ela estava.
const ACESA_PADRAO: Bytes = [1, 1, 4, ARCO_IRIS, BRANCO[0], BRANCO[1], BRANCO[2]];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AlvoLuz {
    Principal,
    Lateral,
}

impl AlvoLuz {
    pub const TODOS: [Self; 2] = [Self::Principal, Self::Lateral];

    pub fn comando_de_leitura(self) -> u8 {
        match self {
            Self::Principal => leitura::CMD_LUZ_PRINCIPAL,
            Self::Lateral => leitura::CMD_LUZ_LATERAL,
        }
    }

    pub fn comando_de_gravacao(self) -> u8 {
        self.comando_de_leitura() & 0x7F
    }

    /// Nome do campo em `Configuracao`, usado também em `falhas`.
    pub fn item(self) -> &'static str {
        match self {
            Self::Principal => "luzPrincipal",
            Self::Lateral => "luzLateral",
        }
    }

    pub fn decodificar(self, b: &Bytes) -> Luz {
        let mut q = [0; TAMANHO];
        q[0] = self.comando_de_leitura();
        q[1..8].copy_from_slice(b);
        match self {
            Self::Principal => leitura::luz_principal(&q),
            Self::Lateral => leitura::luz_lateral(&q),
        }
    }

    pub fn quadro(self, b: &Bytes) -> Quadro {
        montar(self.comando_de_gravacao(), b, Checksum::Bit8)
    }

    fn efeito(self, modo: u8) -> Option<Efeito> {
        match self {
            Self::Principal => leitura::efeito_principal(modo),
            Self::Lateral => leitura::efeito_lateral(modo),
        }
    }

    fn velocidade_max(self) -> u8 {
        match self {
            Self::Principal => VELOCIDADE_MAX_PRINCIPAL,
            Self::Lateral => VELOCIDADE_MAX_LATERAL,
        }
    }

    /// Falso para os efeitos que dependem de funções próprias (F21 e F22).
    fn escolhivel(self, modo: u8) -> bool {
        self == Self::Lateral || ![MODO_COR_DA_TELA, MODO_MUSICA].contains(&modo)
    }

    fn desligada(self, modo: u8) -> bool {
        self == Self::Lateral && modo == LATERAL_DESLIGADA
    }

    fn musica(self, modo: u8) -> bool {
        self == Self::Principal && modo == MODO_MUSICA
    }
}

pub fn bytes(q: &Quadro) -> Bytes {
    q[1..8].try_into().expect("7 bytes")
}

/// Só os campos alterados.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MudancaLuz {
    pub modo: Option<u8>,
    pub opcao: Option<u8>,
    pub brilho: Option<u8>,
    pub velocidade: Option<u8>,
    pub cor: Option<CorPedida>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "tipo", rename_all = "camelCase")]
pub enum CorPedida {
    ArcoIris,
    Fixa { hex: String },
}

/// O que o teclado não guarda e o app precisa lembrar.
#[derive(Clone, Debug, Default)]
pub struct Memoria {
    /// Última cor usada, para devolver ao sair de um efeito sem cor.
    cor: Option<(u8, [u8; 3])>,
    /// Última lateral acesa: desligar apaga os outros campos no teclado.
    acesa: Option<Bytes>,
}

impl Memoria {
    pub fn observar(&mut self, alvo: AlvoLuz, b: &Bytes) {
        if let Some(c) = cor_de(alvo, b) {
            self.cor = Some(c);
        }
        if !alvo.desligada(b[0]) && valida(alvo, b) {
            self.acesa = Some(*b);
        }
    }
}

fn rgb(b: &Bytes) -> [u8; 3] {
    [b[4], b[5], b[6]]
}

/// Cor em uso, no código dos efeitos comuns. `None` se o efeito não usa cor ou
/// se o código não é conhecido.
fn cor_de(alvo: AlvoLuz, b: &Bytes) -> Option<(u8, [u8; 3])> {
    alvo.efeito(b[0]).filter(|e| e.cor)?;
    let codigo = match (alvo.musica(b[0]), b[3] & 0x0F) {
        (true, 0) => ARCO_IRIS,
        (true, 4) => COR_FIXA,
        (true, _) => return None,
        (false, c) => c,
    };
    (codigo <= COR_FIXA).then(|| (codigo, rgb(b)))
}

/// Verdadeiro se todos os campos estão dentro do que o contrato permite gravar.
pub fn valida(alvo: AlvoLuz, b: &Bytes) -> bool {
    if alvo.desligada(b[0]) {
        return *b == APAGADA;
    }
    let [modo, velocidade, brilho, opcao_e_cor, ..] = *b;
    let Some(e) = alvo.efeito(modo) else { return false };
    let (opcao, cor) = (opcao_e_cor >> 4, opcao_e_cor & 0x0F);
    let opcao_ok = if e.opcoes.is_empty() { opcao == 0 } else { e.opcoes.iter().any(|(n, _)| *n == opcao) };
    let cor_ok = match modo {
        MODO_NEON => cor == COR_FIXA,
        MODO_CORES_POR_TECLA | MODO_COR_DA_TELA => cor == 0,
        MODO_MUSICA => cor == 0 || cor == 4,
        // 0 a 6 são cores prontas: o app só as regrava como leu.
        _ => cor <= COR_FIXA,
    };
    velocidade <= alvo.velocidade_max() && brilho <= BRILHO_MAX && opcao_ok && cor_ok
}

/// Ajusta um valor lido à única forma em que ele pode ser regravado.
pub fn normalizar(alvo: AlvoLuz, b: &Bytes) -> Bytes {
    if alvo.desligada(b[0]) {
        return APAGADA;
    }
    let mut n = *b;
    if n[0] == MODO_NEON {
        n[3] = COR_FIXA;
    }
    n
}

/// Iguala as diferenças que não mudam a luz.
fn essencia(alvo: AlvoLuz, b: &Bytes) -> Bytes {
    let mut n = normalizar(alvo, b);
    let usa_rgb = match alvo.efeito(n[0]) {
        Some(e) => e.cor && cor_de(alvo, &n).is_none_or(|(c, _)| c == COR_FIXA),
        None => true,
    };
    if !usa_rgb {
        n[4..].fill(0);
    } else if rgb(&n) == [0xFF; 3] {
        n[4..].copy_from_slice(&BRANCO);
    }
    n
}

pub fn equivalentes(alvo: AlvoLuz, a: &Bytes, b: &Bytes) -> bool {
    essencia(alvo, a) == essencia(alvo, b)
}

fn ler_hex(hex: &str) -> Option<[u8; 3]> {
    let h = hex.strip_prefix('#').filter(|h| h.len() == 6 && h.bytes().all(|c| c.is_ascii_hexdigit()))?;
    let n = u32::from_str_radix(h, 16).ok()?;
    let [_, r, g, b] = n.to_be_bytes();
    Some(if [r, g, b] == [0xFF; 3] { BRANCO } else { [r, g, b] })
}

/// Aplica o pedido sobre os bytes lidos. O erro explica a recusa.
pub fn aplicar(alvo: AlvoLuz, atual: &Bytes, m: &MudancaLuz, memoria: &mut Memoria) -> Result<Bytes, String> {
    memoria.observar(alvo, atual);
    let modo = m.modo.unwrap_or(atual[0]);
    let trocou = modo != atual[0];
    let Some(e) = alvo.efeito(modo) else { return Err(format!("O efeito {modo} não é conhecido")) };
    let livre = alvo.escolhivel(modo);
    if trocou && !livre {
        return Err(format!("O efeito \"{}\" não pode ser escolhido aqui", e.nome));
    }
    let nao_aceita = |campo: &str| Err(format!("O efeito \"{}\" não aceita {campo}", e.nome));
    if alvo.desligada(modo) {
        if m.brilho.or(m.velocidade).or(m.opcao).is_some() || m.cor.is_some() {
            return nao_aceita("brilho, velocidade, cor nem opção");
        }
        return Ok(if trocou { APAGADA } else { *atual });
    }
    // Ao acender, os demais campos partem de como a luz estava.
    let base = if alvo.desligada(atual[0]) { memoria.acesa.unwrap_or(ACESA_PADRAO) } else { *atual };
    let mut n = base;
    n[0] = modo;

    if let Some(v) = m.velocidade {
        if !e.velocidade {
            return nao_aceita("velocidade");
        }
        let max = alvo.velocidade_max();
        if v > max {
            return Err(format!("Velocidade {v} fora da faixa de 0 a {max}"));
        }
        n[1] = if alvo == AlvoLuz::Principal { max - v } else { v };
    }
    if let Some(b) = m.brilho {
        if b > BRILHO_MAX {
            return Err(format!("Brilho {b} fora da faixa de 0 a {BRILHO_MAX}"));
        }
        n[2] = b;
    }

    let mut codigo = base[3] & 0x0F;
    let mut opcao = base[3] >> 4;
    let tinha_cor = alvo.efeito(base[0]).is_none_or(|e| e.cor);
    match &m.cor {
        Some(_) if !e.cor || !livre => return nao_aceita("cor"),
        Some(CorPedida::ArcoIris) => codigo = ARCO_IRIS,
        Some(CorPedida::Fixa { hex }) => {
            let Some(c) = ler_hex(hex) else { return Err(format!("Cor inválida: {hex}")) };
            codigo = COR_FIXA;
            n[4..].copy_from_slice(&c);
        }
        None if modo == MODO_NEON => {
            codigo = COR_FIXA;
            if trocou {
                n[4..].copy_from_slice(&BRANCO);
            }
        }
        None if !trocou => {}
        None if modo == MODO_CORES_POR_TECLA => {
            codigo = 0;
            n[4..].copy_from_slice(&COR_DO_PADRAO);
        }
        // Um código de cor desconhecido segue como lido e é recusado adiante.
        None if tinha_cor => codigo = cor_de(alvo, &base).map_or(codigo, |(c, _)| c),
        None => {
            let (c, rgb) = memoria.cor.unwrap_or((ARCO_IRIS, BRANCO));
            codigo = c;
            n[4..].copy_from_slice(&rgb);
        }
    }
    match m.opcao {
        Some(_) if e.opcoes.is_empty() || !livre => return nao_aceita("opção"),
        Some(o) if !e.opcoes.iter().any(|(n, _)| *n == o) => {
            return Err(format!("O efeito \"{}\" não tem a opção {o}", e.nome));
        }
        Some(o) => opcao = o,
        None if trocou => opcao = e.opcoes.first().map_or(0, |(n, _)| *n),
        None => {}
    }
    n[3] = opcao << 4 | codigo;

    if !equivalentes(alvo, &n, atual) && !valida(alvo, &n) {
        return Err("O teclado informou um valor que o app não conhece; escolha outro efeito, cor ou opção".into());
    }
    memoria.observar(alvo, &n);
    Ok(n)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Catalogo {
    pub principal: CatalogoDaLuz,
    pub lateral: CatalogoDaLuz,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogoDaLuz {
    pub efeitos: Vec<EfeitoDoCatalogo>,
    pub velocidade_max: u8,
    pub brilho_max: u8,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EfeitoDoCatalogo {
    pub modo: u8,
    pub nome: &'static str,
    pub velocidade: bool,
    pub cor: bool,
    pub escolhivel: bool,
    pub opcoes: Vec<OpcaoDoCatalogo>,
}

#[derive(Debug, Serialize)]
pub struct OpcaoDoCatalogo {
    pub codigo: u8,
    pub nome: &'static str,
}

pub fn catalogo() -> Catalogo {
    let da_luz = |alvo: AlvoLuz| CatalogoDaLuz {
        efeitos: (0..=u8::MAX)
            .filter_map(|modo| alvo.efeito(modo).map(|e| (modo, e)))
            .map(|(modo, e)| EfeitoDoCatalogo {
                modo,
                nome: e.nome,
                velocidade: e.velocidade,
                cor: e.cor,
                escolhivel: alvo.escolhivel(modo),
                opcoes: e.opcoes.iter().map(|(codigo, nome)| OpcaoDoCatalogo { codigo: *codigo, nome }).collect(),
            })
            .collect(),
        velocidade_max: alvo.velocidade_max(),
        brilho_max: BRILHO_MAX,
    };
    Catalogo { principal: da_luz(AlvoLuz::Principal), lateral: da_luz(AlvoLuz::Lateral) }
}

#[cfg(test)]
mod testes;
