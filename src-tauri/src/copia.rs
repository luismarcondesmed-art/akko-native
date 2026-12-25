//! Cópia de segurança do que o teclado tem. Contrato em docs/contratos/F24.md.
//!
//! Aqui ficam os itens, o que cada um significa e a comparação. Quem lê o
//! teclado é `monitor::copia`; quem cuida do disco, `arquivo`.
use crate::monitor::gravacao::MotivoBloqueio;
use crate::protocolo::leitura::{self, Luz, Opcoes, Perfil, Sono};
use crate::protocolo::luz::{self, AlvoLuz};
use crate::protocolo::macros::{self, MacroCrua};
use crate::protocolo::quadro::{Checksum, Quadro, TAMANHO, montar};
use crate::protocolo::tecla::{self, Matriz};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub mod arquivo;

const CMD_TAXA: u8 = 0x83;
const CMD_SISTEMA_AUTOMATICO: u8 = 0x97;
const CMD_CORES: u8 = 0x8C;
const CMD_FN: u8 = 0x90;
const TUDO: u8 = 0xFF;

/// Comandos com eco, na ordem em que são lidos. Valem para o perfil ativo.
const SIMPLES: [(u8, &str); 8] = [
    (leitura::CMD_PERFIL, "perfil"),
    (leitura::CMD_LUZ_PRINCIPAL, "luzPrincipal"),
    (leitura::CMD_LUZ_LATERAL, "luzLateral"),
    (leitura::CMD_SONO, "sono"),
    (leitura::CMD_OPCOES, "opcoes"),
    (leitura::CMD_DEBOUNCE, "debounce"),
    (CMD_TAXA, "taxaDeResposta"),
    (CMD_SISTEMA_AUTOMATICO, "sistemaAutomatico"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    /// Uma resposta só, com eco. Guardada inteira.
    Simples(u8),
    Teclas { perfil: u8 },
    Fn { sistema: u8, camada: u8 },
    Macro(u8),
    Cores(u8),
}

impl Item {
    pub fn todos() -> Vec<Self> {
        let simples = SIMPLES.into_iter().map(|(c, _)| Self::Simples(c));
        let teclas = (0..4).map(|perfil| Self::Teclas { perfil });
        let camadas = [(0, 0), (0, 1), (1, 0), (1, 1)].map(|(sistema, camada)| Self::Fn { sistema, camada });
        let macros = (0..macros::QUANTAS).map(Self::Macro);
        simples.chain(teclas).chain(camadas).chain(macros).chain((0..5).map(Self::Cores)).collect()
    }

    /// Verdadeiro no último item que depende do perfil ativo.
    pub fn encerra_os_do_perfil(self) -> bool {
        self == Self::Simples(SIMPLES[SIMPLES.len() - 1].0)
    }

    /// Como aparece no arquivo e na tela. As macros contam do 0, como no
    /// protocolo; o resto, do 1, como a pessoa conta.
    pub fn nome(self) -> String {
        match self {
            Self::Simples(c) => SIMPLES.iter().find(|s| s.0 == c).expect("item da lista").1.into(),
            Self::Teclas { perfil } => format!("teclas{}", perfil + 1),
            Self::Fn { sistema: 0, camada } => format!("fnWindows{}", camada + 1),
            Self::Fn { camada, .. } => format!("fnMac{}", camada + 1),
            Self::Macro(i) => format!("macro{i}"),
            Self::Cores(i) => format!("cores{}", i + 1),
        }
    }

    /// Pedidos das leituras sem eco. Vazio nos itens simples.
    pub fn paginas(self) -> Vec<Quadro> {
        let pedir = |c, dados: &[u8]| montar(c, dados, Checksum::Bit7);
        match self {
            Self::Simples(_) => vec![],
            Self::Teclas { perfil } => (0..8).map(|p| pedir(tecla::CMD_LER, &[perfil, TUDO, p])).collect(),
            Self::Fn { sistema, camada } => (0..8).map(|p| pedir(CMD_FN, &[sistema, camada, TUDO, p])).collect(),
            Self::Macro(i) => (0..4).map(|p| pedir(macros::CMD_LER, &[i, p])).collect(),
            Self::Cores(i) => (0..6).map(|p| pedir(CMD_CORES, &[i, TUDO, p])).collect(),
        }
    }

    fn tamanho(self) -> usize {
        self.paginas().len().max(1) * TAMANHO
    }

    /// Recusa bytes que não podem ser um valor deste item.
    pub fn conferir(self, b: &[u8]) -> Result<(), String> {
        if b.len() != self.tamanho() {
            return Err(format!("{} bytes em vez de {}", b.len(), self.tamanho()));
        }
        match self {
            Self::Simples(c) if b[0] != c => Err(format!("não é uma resposta do comando {c:02X}")),
            Self::Simples(leitura::CMD_PERFIL) if b[1] > 3 => Err(format!("Valor fora da faixa: {}", b[1])),
            Self::Teclas { .. } if [0, 0xFF].iter().any(|v| b.iter().all(|x| x == v)) => {
                Err("O teclado respondeu um perfil sem nenhuma tecla".into())
            }
            _ => Ok(()),
        }
    }

    /// O que ainda não se sabe sobre um valor lido.
    fn ressalva(self, b: &[u8]) -> Option<&'static str> {
        match self {
            // O perfil zero já foi conferido no aparelho (docs/contratos/F09.md).
            Self::Simples(c) if c != leitura::CMD_PERFIL && b == montar(c, &[], Checksum::Bit7) => {
                Some("A resposta é igual ao pedido: pode ser zero ou nenhum valor")
            }
            Self::Simples(CMD_TAXA) => Some("Valor duvidoso: o site da Akko não mostra a taxa neste modelo"),
            Self::Macro(i) if i > 0 => {
                Some("Ainda não se sabe se este teclado informa certo as macros depois da primeira")
            }
            _ => None,
        }
    }

    /// Bytes que decidem se dois valores são iguais.
    fn essencia(self, b: &[u8]) -> &[u8] {
        match self {
            Self::Simples(leitura::CMD_SONO) => &b[8..16],
            Self::Simples(leitura::CMD_OPCOES) => &b[1..6],
            Self::Simples(CMD_TAXA) => &b[2..3],
            Self::Simples(_) => &b[1..2],
            Self::Macro(_) => &b[..macros::fim(b).unwrap_or(b.len())],
            _ => b,
        }
    }

    fn iguais(self, a: &[u8], b: &[u8]) -> bool {
        match self.luz() {
            Some(alvo) => luz::equivalentes(alvo, &luz::bytes(&como_quadro(a)), &luz::bytes(&como_quadro(b))),
            None => self.essencia(a) == self.essencia(b),
        }
    }

    fn luz(self) -> Option<AlvoLuz> {
        AlvoLuz::TODOS.into_iter().find(|a| self == Self::Simples(a.comando_de_leitura()))
    }

    pub fn tem_teclas(self) -> bool {
        matches!(self, Self::Teclas { .. } | Self::Fn { .. })
    }

    /// O valor de cada tecla, na ordem dos índices da matriz.
    fn posicoes(self, b: &[u8]) -> Vec<String> {
        match self {
            Self::Cores(_) => b.chunks(3).map(|c| format!("#{}", hex(c, ""))).collect(),
            _ if self.tem_teclas() => b.chunks(4).map(|t| hex(t, "")).collect(),
            _ => vec![],
        }
    }
}

fn como_quadro(b: &[u8]) -> Quadro {
    b.try_into().expect("tamanho conferido na leitura")
}

fn hex(b: &[u8], separador: &str) -> String {
    b.iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(separador)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Dado {
    /// Aprovado por `Item::conferir`.
    Lido(Vec<u8>),
    /// Com o motivo. Nunca é o mesmo que um valor vazio.
    Faltando(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Aparelho {
    pub id: u32,
    pub modelo: String,
    pub firmware: String,
}

/// Tudo o que uma cópia guarda.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conteudo {
    /// Em ms desde 1970.
    pub criada_em: u64,
    /// Versão do app que a fez.
    pub app: String,
    pub teclado: Aparelho,
    /// Todos os itens, na ordem de `Item::todos`.
    pub itens: Vec<(Item, Dado)>,
}

impl Conteudo {
    /// Macros usadas por alguma tecla e que o app não lê, pelo índice.
    fn macros_fora_do_limite(&self) -> BTreeSet<u8> {
        let lidos = self.itens.iter().filter(|(i, _)| i.tem_teclas()).filter_map(|(_, d)| match d {
            Dado::Lido(b) => Some(b),
            Dado::Faltando(_) => None,
        });
        lidos.flat_map(|b| b.chunks(4)).filter(|t| t[0] == tecla::DE_MACRO && t[2] >= macros::QUANTAS).map(|t| t[2]).collect()
    }

    pub fn resumo(&self, arquivo: &str) -> Resumo {
        let faltam = self.itens.iter().filter(|(_, d)| matches!(d, Dado::Faltando(_))).map(|(i, _)| *i);
        let faltando: Vec<_> =
            faltam.chain(self.macros_fora_do_limite().into_iter().map(Item::Macro)).map(Item::nome).collect();
        Resumo {
            arquivo: arquivo.into(),
            criada_em: self.criada_em,
            app: self.app.clone(),
            teclado: self.teclado.clone(),
            perfil: self.valores().perfil.map(|p| p.numero),
            completa: faltando.is_empty(),
            faltando,
        }
    }

    /// `None` se as teclas do perfil, de 0 a 3, faltam na cópia.
    pub fn teclas(&self, perfil: u8) -> Option<Matriz> {
        self.itens.iter().find_map(|(i, d)| match d {
            Dado::Lido(b) if *i == Item::Teclas { perfil } => tecla::matriz(b),
            _ => None,
        })
    }

    /// `None` se a macro falta na cópia.
    pub fn macro_crua(&self, indice: u8) -> Option<MacroCrua> {
        self.itens.iter().find_map(|(i, d)| match d {
            Dado::Lido(b) if *i == Item::Macro(indice) => Some(MacroCrua::de_leitura(b)),
            _ => None,
        })
    }

    pub fn simples(&self, comando: u8) -> Option<Quadro> {
        self.itens.iter().find_map(|(i, d)| match d {
            Dado::Lido(b) if *i == Item::Simples(comando) => Some(como_quadro(b)),
            _ => None,
        })
    }

    fn valores(&self) -> Valores {
        let luz = |a: AlvoLuz| self.simples(a.comando_de_leitura()).map(|q| a.decodificar(&luz::bytes(&q)));
        Valores {
            luz_principal: luz(AlvoLuz::Principal),
            luz_lateral: luz(AlvoLuz::Lateral),
            sono: self.simples(leitura::CMD_SONO).map(|q| leitura::sono(&q)),
            opcoes: self.simples(leitura::CMD_OPCOES).map(|q| leitura::opcoes(&q)),
            perfil: self.simples(leitura::CMD_PERFIL).and_then(|q| leitura::perfil(&q)),
            debounce: self.simples(leitura::CMD_DEBOUNCE).map(|q| leitura::debounce(&q)),
        }
    }

    pub fn para_a_tela(&self, arquivo: &str) -> Copia {
        let mut itens = vec![];
        let (mut teclas, mut cores) = (BTreeMap::new(), BTreeMap::new());
        for (item, dado) in &self.itens {
            let (situacao, motivo, ressalva) = match dado {
                Dado::Faltando(m) => (Situacao::Faltando, Some(m.clone()), None),
                Dado::Lido(b) => {
                    if let Item::Cores(_) = item {
                        cores.insert(item.nome(), item.posicoes(b));
                    } else if item.tem_teclas() {
                        teclas.insert(item.nome(), item.posicoes(b));
                    }
                    let vazio = b.iter().all(|b| *b == 0);
                    (if vazio { Situacao::Vazio } else { Situacao::Lido }, None, item.ressalva(b))
                }
            };
            itens.push(ItemDaCopia { item: item.nome(), situacao, motivo, ressalva });
        }
        itens.extend(self.macros_fora_do_limite().into_iter().map(|i| ItemDaCopia {
            item: Item::Macro(i).nome(),
            situacao: Situacao::Faltando,
            motivo: Some(FORA_DO_LIMITE.into()),
            ressalva: None,
        }));
        Copia { resumo: self.resumo(arquivo), itens, valores: self.valores(), teclas, cores }
    }
}

const FORA_DO_LIMITE: &str = "Uma tecla usa esta macro, mas o app só lê as 16 primeiras";

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Resumo {
    pub arquivo: String,
    pub criada_em: u64,
    pub app: String,
    pub teclado: Aparelho,
    /// O ativo na hora, de 1 a 4. As luzes e as opções são dele.
    pub perfil: Option<u8>,
    pub completa: bool,
    pub faltando: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Situacao {
    Lido,
    /// Lido, e todo zerado.
    Vazio,
    Faltando,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ItemDaCopia {
    pub item: String,
    pub situacao: Situacao,
    pub motivo: Option<String>,
    pub ressalva: Option<&'static str>,
}

/// Decodificados como em `Configuracao`. `None` é o que falta.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Valores {
    pub luz_principal: Option<Luz>,
    pub luz_lateral: Option<Luz>,
    pub sono: Option<Sono>,
    pub opcoes: Option<Opcoes>,
    pub perfil: Option<Perfil>,
    pub debounce: Option<u8>,
}

/// Uma cópia aberta. O que falta nela não está nos mapas.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Copia {
    pub resumo: Resumo,
    pub itens: Vec<ItemDaCopia>,
    pub valores: Valores,
    pub teclas: BTreeMap<String, Vec<String>>,
    pub cores: BTreeMap<String, Vec<String>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Veredito {
    Igual,
    Diferente,
    NaoComparado,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Posicao {
    pub indice: usize,
    pub copia: String,
    pub atual: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ItemComparado {
    pub item: String,
    pub resultado: Veredito,
    pub motivo: Option<String>,
    pub posicoes: Vec<Posicao>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Comparacao {
    pub resumo: Resumo,
    pub outro_firmware: bool,
    /// Só se tudo foi comparado e nada difere.
    pub igual: bool,
    pub itens: Vec<ItemComparado>,
    pub copia: Valores,
    pub atual: Valores,
}

pub fn comparar(copia: &Conteudo, arquivo: &str, atual: &Conteudo) -> Comparacao {
    let pares = copia.itens.iter().zip(&atual.itens);
    let mut itens: Vec<_> = pares.map(|((i, c), (_, a))| comparar_item(*i, c, a)).collect();
    let fora = &copia.macros_fora_do_limite() | &atual.macros_fora_do_limite();
    itens.extend(fora.into_iter().map(|i| ItemComparado {
        item: Item::Macro(i).nome(),
        resultado: Veredito::NaoComparado,
        motivo: Some(FORA_DO_LIMITE.into()),
        posicoes: vec![],
    }));
    Comparacao {
        resumo: copia.resumo(arquivo),
        outro_firmware: copia.teclado.firmware != atual.teclado.firmware,
        igual: itens.iter().all(|i| i.resultado == Veredito::Igual),
        itens,
        copia: copia.valores(),
        atual: atual.valores(),
    }
}

fn comparar_item(item: Item, copia: &Dado, atual: &Dado) -> ItemComparado {
    let com = |resultado, motivo, posicoes| ItemComparado { item: item.nome(), resultado, motivo, posicoes };
    match (copia, atual) {
        (Dado::Faltando(m), _) => com(Veredito::NaoComparado, Some(format!("Falta na cópia. {m}")), vec![]),
        (_, Dado::Faltando(m)) => com(Veredito::NaoComparado, Some(format!("Não foi lido agora. {m}")), vec![]),
        (Dado::Lido(c), Dado::Lido(a)) if item.iguais(c, a) => com(Veredito::Igual, None, vec![]),
        (Dado::Lido(c), Dado::Lido(a)) => {
            let pares = item.posicoes(c).into_iter().zip(item.posicoes(a)).enumerate();
            let posicoes = pares
                .filter(|(_, (c, a))| c != a)
                .map(|(indice, (copia, atual))| Posicao { indice, copia, atual })
                .collect();
            com(Veredito::Diferente, None, posicoes)
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "tipo", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ErroCopia {
    Bloqueada { motivo: MotivoBloqueio },
    EmAndamento,
    /// Nada foi salvo.
    Interrompida { cabo_saiu: bool, mensagem: String },
    /// A pessoa desistiu. Nada foi salvo.
    Cancelada,
    Arquivo { mensagem: String },
    /// O arquivo não é uma cópia que este app possa usar.
    Recusada { motivo: String },
}

#[cfg(test)]
pub mod testes;
