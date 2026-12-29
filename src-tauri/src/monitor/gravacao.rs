//! Fila das gravações, e a das luzes e do perfil: ler, trocar só o pedido, gravar uma vez, reler e comparar.
//! Regras em docs/contratos/F07.md, "Base comum das gravações", e F09.md.
//! A das teclas está em teclas.rs; as do sono e da resposta das teclas, em ajustes.rs; a das macros, em macros.rs.
use super::ajustes::{AjusteDebounce, AjusteSono, DesfazerAjuste};
use super::cores::{CoresDesfeitas, PedidoDeCores};
use super::macros::{BuscaDeMacros, DesfazerMacro, PedidoDeMacro, Uso};
use super::teclas::{AcaoDeTecla, BuscaDeCopias, Desfeitas, FaltaDaCopia, PedidoDeTecla, TeclaLida};
use super::{Conexao, Configuracao, ID_SUPORTADO, INTERVALO_BATIMENTO, Leitura, Monitor, Situacao, ler_teclado};
use crate::barramento::Barramento;
use crate::canal::Erro;
use crate::originais::Originais;
use crate::protocolo::leitura::{self, Identificacao, Luz, Perfil, Sono};
use crate::protocolo::luz::{self, AlvoLuz, Bytes, Memoria, MudancaLuz};
use crate::protocolo::perfil;
use crate::protocolo::quadro::Quadro;
use crate::protocolo::sono::{MudancaSono, Tempos};
use crate::protocolo::tecla;
use crate::transporte::{EVENTO_PERFIL, EnvioParado, Releitura, Transporte};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
use std::time::Duration;

/// O que o app pode gravar. Cada alvo só entra depois do seu teste no aparelho:
/// estes entraram em 2026-12-23. `Alvo::Debounce` (F35), em 2026-12-24, e
/// `Alvo::Cores` (F19), em 2026-12-27, só pelo receptor.
pub(super) const LIBERADAS: &[Alvo] =
    &[Alvo::Principal, Alvo::Lateral, Alvo::Perfil, Alvo::Tecla, Alvo::Sono, Alvo::Debounce, Alvo::Cores];
/// O mesmo para o receptor 2,4 GHz (F40): todos passaram no teste. As
/// macros não entram: `permitidos.rs` as recusa pelo rádio.
pub(super) const LIBERADAS_PELO_RECEPTOR: &[Alvo] = LIBERADAS;
/// Combinações de teclas (F14), gravadas pelo alvo `Tecla`. A releitura não mostra a
/// ordem em que o teclado as pressiona; a pessoa viu Ctrl+C copiar em 2026-12-23.
pub(super) const COMBINACOES_LIBERADAS: bool = true;
/// Índices de macro (F17) que o app grava, de 0 a 15. Cada um só entra depois do seu
/// teste no aparelho.
pub(super) const MACROS_LIBERADAS: &[u8] = &[];
/// Índices cuja leitura traz mesmo a macro deles. Nos outros, zeros não querem dizer
/// "vazia" (docs/contratos/F17.md).
pub(super) const MACROS_PROVADAS: &[u8] = &[0];
/// Gravar uma macro só de zeros. O site nunca faz isso.
pub(super) const LIMPAR_MACRO_LIBERADO: bool = false;

/// Tipos de tecla de macro (F18), de 0 a 2. A macro também precisa estar em
/// `MACROS_LIBERADAS`. O 1 e o 2 repetem sem fim, e só a pessoa vê se param.
pub(super) const TIPOS_DE_MACRO_LIBERADOS: &[u8] = &[];

/// Intervalo mínimo entre gravações do mesmo alvo. Não se sabe se cada uma vai
/// para a memória permanente do teclado.
const ENTRE_GRAVACOES: Duration = Duration::from_secs(1);
/// O site espera o mesmo entre o aviso de troca de perfil e a leitura.
const PAUSA_APOS_AVISO: Duration = Duration::from_millis(100);
/// Espera até atender outro aviso de perfil depois de 1, 2, 3 ou mais que não
/// trouxeram novidade. Evita reler sem parar se o próprio pedido provocar o aviso.
const ESPERA_APOS_AVISO_VAZIO: [Duration; 4] =
    [Duration::from_secs(2), Duration::from_secs(4), Duration::from_secs(8), Duration::from_secs(10)];
/// Sem avisos vazios por este tempo, a contagem recomeça.
const ESQUECER_AVISOS_VAZIOS: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Alvo {
    Principal,
    Lateral,
    Perfil,
    Tecla,
    Sono,
    /// "Resposta das teclas" na tela.
    Debounce,
    /// Cor de cada tecla, em qualquer um dos padrões.
    Cores,
    /// Qualquer uma delas. A liberação é por índice, fora de `LIBERADAS`.
    Macro,
}

impl Alvo {
    pub const TODOS: [Self; 8] =
        [Self::Principal, Self::Lateral, Self::Perfil, Self::Tecla, Self::Sono, Self::Debounce, Self::Cores, Self::Macro];

    fn luz(self) -> Option<AlvoLuz> {
        match self {
            Self::Principal => Some(AlvoLuz::Principal),
            Self::Lateral => Some(AlvoLuz::Lateral),
            Self::Perfil | Self::Tecla | Self::Sono | Self::Debounce | Self::Cores | Self::Macro => None,
        }
    }
}

impl From<AlvoLuz> for Alvo {
    fn from(a: AlvoLuz) -> Self {
        match a {
            AlvoLuz::Principal => Self::Principal,
            AlvoLuz::Lateral => Self::Lateral,
        }
    }
}

/// Os que têm desfazer e original. As teclas têm comandos próprios.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AlvoComVolta {
    Principal,
    Lateral,
    Sono,
    Debounce,
}

impl From<AlvoComVolta> for Alvo {
    fn from(a: AlvoComVolta) -> Self {
        match a {
            AlvoComVolta::Principal => Self::Principal,
            AlvoComVolta::Lateral => Self::Lateral,
            AlvoComVolta::Sono => Self::Sono,
            AlvoComVolta::Debounce => Self::Debounce,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum MotivoBloqueio {
    NaoLiberada,
    SemTeclado,
    SoPeloCabo,
    Lendo,
}

/// `None` no que o app nunca gravou.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct ValoresOriginais {
    pub principal: Option<Luz>,
    pub lateral: Option<Luz>,
    pub sono: Option<Sono>,
    pub debounce: Option<u8>,
}

/// O que o app grava em cada ligação, esteja ela em uso ou não.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct PorConexao {
    pub cabo: Vec<Alvo>,
    pub receptor: Vec<Alvo>,
}

/// O que a tela precisa saber para oferecer as gravações.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EstadoDaGravacao {
    /// `None`: pode gravar algo. Pelo receptor, nem tudo: veja `bloqueio_por_alvo`.
    pub bloqueio: Option<MotivoBloqueio>,
    /// `None`: este alvo pode ser gravado agora.
    pub bloqueio_por_alvo: BTreeMap<Alvo, Option<MotivoBloqueio>>,
    pub por_conexao: PorConexao,
    /// Pelo cabo. Cada alvo é liberado em separado, depois do seu teste no aparelho.
    pub liberadas: Vec<Alvo>,
    /// Só vale com `Tecla` em `liberadas`.
    pub combinacoes_liberadas: bool,
    /// Índices, de 0 a 15.
    pub macros_liberadas: Vec<u8>,
    pub limpar_liberado: bool,
    /// Gravados pelo alvo `Tecla`. Só valem para as macros liberadas.
    pub tipos_de_macro_liberados: Vec<u8>,
    pub em_andamento: Vec<Alvo>,
    pub pode_desfazer: Vec<Alvo>,
    pub original: ValoresOriginais,
}

impl Default for EstadoDaGravacao {
    fn default() -> Self {
        Self {
            bloqueio: Some(MotivoBloqueio::SemTeclado),
            bloqueio_por_alvo: Alvo::TODOS.into_iter().map(|a| (a, Some(MotivoBloqueio::SemTeclado))).collect(),
            por_conexao: PorConexao::default(),
            liberadas: vec![],
            combinacoes_liberadas: false,
            macros_liberadas: vec![],
            limpar_liberado: false,
            tipos_de_macro_liberados: vec![],
            em_andamento: vec![],
            pode_desfazer: vec![],
            original: ValoresOriginais::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Gravacao {
    /// Falso se o teclado já estava assim.
    pub gravou: bool,
}

/// Valor que o teclado devolveu no lugar do pedido.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Lido {
    Luz(Luz),
    Perfil(Perfil),
    Tecla(TeclaLida),
    Sono(Sono),
    Debounce { debounce: u8 },
    /// Quantas teclas ficaram com outra cor.
    #[serde(rename_all = "camelCase")]
    Cores { cores_diferentes: usize },
}

/// Por que uma gravação pelo receptor ficou sem conferência.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Causa {
    ReceptorCaiu,
    /// O app parou de falar com o receptor e vai reler pelo cabo.
    CaboLigado,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "tipo", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ErroGravacao {
    // Nada foi gravado:
    Bloqueada { motivo: MotivoBloqueio },
    Recusado { motivo: String },
    SemResposta { mensagem: String },
    OriginalNaoSalvo { mensagem: String },
    SemVolta,
    MudouNoTeclado,
    /// Falta uma cópia de segurança com as teclas deste perfil, de 1 a 4, ou com a
    /// macro, se não há perfil.
    SemCopia { motivo: FaltaDaCopia, perfil: Option<u8> },
    /// As teclas só são gravadas no perfil ativo, de 1 a 4.
    PerfilInativo { ativo: u8 },
    /// Uma macro só é trocada quando nenhuma tecla a toca.
    MacroEmUso { usos: Vec<Uso> },
    /// A gravação desta macro, de 0 a 15, não terminou.
    MacroPendente { indice: u8 },
    /// Só pelo receptor: o teclado não respondeu. Com `enviado`, não se sabe se ele
    /// recebeu a gravação; sem, nada saiu.
    TecladoDormiu { enviado: bool },
    // Foi enviado:
    NaoConferiu { lido: Lido },
    /// `causa` só existe pelo receptor.
    Incerto { cabo_saiu: bool, causa: Option<Causa>, mensagem: String },
}

impl ErroGravacao {
    /// Sem nenhum valor do teclado nem o que a pessoa escreveu.
    pub fn para_o_historico(&self) -> String {
        match self {
            Self::Recusado { motivo } => motivo.clone(),
            Self::SemResposta { mensagem } | Self::OriginalNaoSalvo { mensagem } => mensagem.clone(),
            Self::Incerto { cabo_saiu, causa, mensagem } => format!("não se sabe se gravou (cabo saiu: {cabo_saiu}, causa: {causa:?}): {mensagem}"),
            Self::NaoConferiu { .. } => "o teclado ficou com outro valor".into(),
            Self::MacroEmUso { .. } => "a macro está em uso".into(),
            outro => format!("{outro:?}"),
        }
    }

    /// Saiu do app, e não se sabe o que ficou no teclado.
    pub(super) fn incerto(&self) -> bool {
        matches!(self, Self::Incerto { .. } | Self::TecladoDormiu { enviado: true })
    }
}

/// Teclado em uso: posição entre os cabos ou entre os receptores.
#[derive(Clone, Copy, Debug)]
pub(super) enum Onde {
    Cabo(usize),
    Receptor(usize),
}

/// As teclas e as macros só usam o cabo.
impl From<usize> for Onde {
    fn from(i: usize) -> Self {
        Self::Cabo(i)
    }
}

pub type Resultado = Result<Gravacao, ErroGravacao>;
pub type Resposta = Box<dyn FnOnce(Resultado) + Send>;

#[derive(Clone, Debug)]
pub enum Operacao {
    Mudar(MudancaLuz),
    Desfazer,
    VoltarAoOriginal,
    /// De 1 a 4. Só para `Alvo::Perfil`, que não aceita as outras operações.
    IrParaPerfil(u8),
    /// Só para `Alvo::Tecla`, que também não aceita as outras.
    Tecla(PedidoDeTecla),
    /// Só para `Alvo::Sono`.
    MudarSono(MudancaSono),
    /// De 1 a 10. Só para `Alvo::Debounce`.
    MudarDebounce(u8),
    /// Só para `Alvo::Cores`.
    Cores(PedidoDeCores),
    /// Só para `Alvo::Macro`.
    Macro(PedidoDeMacro),
}

impl Operacao {
    fn serve_para(&self, alvo: Alvo) -> bool {
        match self {
            Self::IrParaPerfil(_) => alvo == Alvo::Perfil,
            Self::Tecla(_) => alvo == Alvo::Tecla,
            Self::MudarSono(_) => alvo == Alvo::Sono,
            Self::MudarDebounce(_) => alvo == Alvo::Debounce,
            Self::Cores(_) => alvo == Alvo::Cores,
            Self::Macro(_) => alvo == Alvo::Macro,
            Self::Mudar(_) => alvo.luz().is_some(),
            Self::Desfazer | Self::VoltarAoOriginal => matches!(alvo, Alvo::Sono | Alvo::Debounce) || alvo.luz().is_some(),
        }
    }

    /// Pedidos seguidos destes viram uma só gravação.
    fn junta(&self) -> bool {
        matches!(self, Self::Mudar(_) | Self::IrParaPerfil(_) | Self::MudarSono(_) | Self::MudarDebounce(_))
    }
}

struct Pendente {
    /// Posição entre os pedidos de todos os alvos.
    ordem: u64,
    operacao: Operacao,
    responder: Resposta,
}

struct Desfazer {
    antes: Bytes,
    gravado: Bytes,
}

#[derive(Default)]
struct Fila {
    itens: VecDeque<Pendente>,
    executando: bool,
    ultima: Option<Duration>,
}

#[derive(Default)]
struct PorLuz {
    desfazer: Option<Desfazer>,
    memoria: Memoria,
}

pub(super) struct Gravacoes {
    pub(super) liberadas: Vec<Alvo>,
    pub(super) pelo_receptor: Vec<Alvo>,
    pub(super) combinacoes: bool,
    pub(super) originais: Originais,
    pub(super) copias: BuscaDeCopias,
    pub(super) teclas: Desfeitas,
    pub(super) macros_liberadas: Vec<u8>,
    pub(super) macros_provadas: Vec<u8>,
    /// Gravações enviadas que mudam uma macro, uma tecla ou o perfil.
    pub(super) mudancas: u64,
    /// As que a gravação em curso achou diferentes do que a tela mostrava.
    pub(super) macros_trocadas: Vec<u8>,
    pub(super) tipos_de_macro: Vec<u8>,
    pub(super) limpar_liberado: bool,
    pub(super) copias_das_macros: BuscaDeMacros,
    /// Por índice. Não são de um perfil: a troca dele não as esquece.
    pub(super) macros: BTreeMap<u8, DesfazerMacro>,
    /// Na ordem de `Alvo`.
    filas: [Fila; 8],
    pedidos: u64,
    /// Na ordem de `AlvoLuz`.
    luzes: [PorLuz; 2],
    pub(super) sono: Option<DesfazerAjuste<Tempos>>,
    pub(super) debounce: Option<DesfazerAjuste<u8>>,
    pub(super) cores: CoresDesfeitas,
    /// Último perfil lido.
    pub(super) perfil: Option<u8>,
    /// Avisos de perfil seguidos cuja releitura não trouxe novidade.
    avisos_vazios: usize,
    /// Até quando os próximos avisos de perfil esperam.
    avisos_livres_em: Duration,
}

impl Gravacoes {
    pub(super) fn novo(originais: Originais, copias: BuscaDeCopias, copias_das_macros: BuscaDeMacros) -> Self {
        Self {
            liberadas: LIBERADAS.to_vec(),
            pelo_receptor: LIBERADAS_PELO_RECEPTOR.to_vec(),
            combinacoes: COMBINACOES_LIBERADAS,
            originais,
            copias,
            teclas: Desfeitas::new(),
            macros_liberadas: MACROS_LIBERADAS.to_vec(),
            macros_provadas: MACROS_PROVADAS.to_vec(),
            mudancas: 0,
            macros_trocadas: vec![],
            tipos_de_macro: TIPOS_DE_MACRO_LIBERADOS.to_vec(),
            limpar_liberado: LIMPAR_MACRO_LIBERADO,
            copias_das_macros,
            macros: BTreeMap::new(),
            filas: Default::default(),
            pedidos: 0,
            luzes: Default::default(),
            sono: None,
            debounce: None,
            cores: CoresDesfeitas::new(),
            perfil: None,
            avisos_vazios: 0,
            avisos_livres_em: Duration::ZERO,
        }
    }

    pub(super) fn observar(&mut self, luzes: &[Option<Bytes>; 2], perfil: Option<u8>) {
        if perfil.is_some() && perfil != self.perfil {
            // O valor de antes pode ser de outro perfil.
            self.esquecer_desfazer();
            self.perfil = perfil;
        }
        for alvo in AlvoLuz::TODOS {
            if let Some(b) = &luzes[alvo as usize] {
                self.luzes[alvo as usize].memoria.observar(alvo, b);
            }
        }
    }

    fn esquecer_desfazer(&mut self) {
        for l in &mut self.luzes {
            l.desfazer = None;
        }
        // Não se sabe se estes são de cada perfil.
        self.sono = None;
        self.debounce = None;
        self.cores.clear();
    }

    pub(super) fn estado(&self, conexao: &Conexao, lendo: bool, lido: Option<&Configuracao>) -> EstadoDaGravacao {
        let nenhuma = self.liberadas.is_empty().then_some(MotivoBloqueio::NaoLiberada);
        let bloqueio = match conexao {
            Conexao::Receptor if !self.pelo_receptor.is_empty() => lendo.then_some(MotivoBloqueio::Lendo),
            _ => nenhuma.or_else(|| bloqueio_por(conexao, lendo)),
        };
        let original = |a: AlvoLuz| self.originais.ler(ID_SUPORTADO, a).map(|b| a.decodificar(&b));
        EstadoDaGravacao {
            bloqueio,
            bloqueio_por_alvo: Alvo::TODOS.into_iter().map(|a| (a, self.bloqueio(a, conexao, lendo))).collect(),
            por_conexao: PorConexao {
                cabo: Alvo::TODOS.into_iter().filter(|a| self.liberada(*a)).collect(),
                receptor: self.pelo_receptor.clone(),
            },
            liberadas: self.liberadas.clone(),
            combinacoes_liberadas: self.combinacoes,
            macros_liberadas: self.macros_liberadas.clone(),
            limpar_liberado: self.limpar_liberado,
            tipos_de_macro_liberados: self.tipos_de_macro.clone(),
            em_andamento: Alvo::TODOS
                .into_iter()
                .filter(|a| {
                    let f = &self.filas[*a as usize];
                    f.executando || !f.itens.is_empty()
                })
                .collect(),
            pode_desfazer: Alvo::TODOS.into_iter().filter(|a| lido.is_some_and(|c| self.pode_desfazer(*a, c))).collect(),
            original: ValoresOriginais {
                principal: original(AlvoLuz::Principal),
                lateral: original(AlvoLuz::Lateral),
                sono: self.originais.sono(ID_SUPORTADO).map(|t| Sono::de(&t)),
                debounce: self.originais.debounce(ID_SUPORTADO),
            },
        }
    }

    pub(super) fn gravou_agora(&mut self, alvo: Alvo, agora: Duration) {
        if matches!(alvo, Alvo::Macro | Alvo::Tecla | Alvo::Perfil) {
            self.mudancas += 1;
        }
        self.filas[alvo as usize].ultima = Some(agora);
    }

    fn bloqueio(&self, alvo: Alvo, conexao: &Conexao, lendo: bool) -> Option<MotivoBloqueio> {
        match conexao {
            Conexao::Receptor if self.pelo_receptor.contains(&alvo) => lendo.then_some(MotivoBloqueio::Lendo),
            _ if !self.liberada(alvo) => Some(MotivoBloqueio::NaoLiberada),
            _ => bloqueio_por(conexao, lendo),
        }
    }

    /// Pelo cabo.
    fn liberada(&self, alvo: Alvo) -> bool {
        if alvo == Alvo::Macro { !self.macros_liberadas.is_empty() } else { self.liberadas.contains(&alvo) }
    }

    /// Falso para o perfil, que não tem desfazer, e para as teclas e as macros, que
    /// têm o seu.
    fn pode_desfazer(&self, alvo: Alvo, lido: &Configuracao) -> bool {
        if let Some(l) = alvo.luz() {
            let desfazer = self.luzes[l as usize].desfazer.as_ref();
            return desfazer
                .zip(lido.luzes[l as usize].as_ref())
                .is_some_and(|(d, b)| luz::equivalentes(l, &d.gravado, b));
        }
        match alvo {
            Alvo::Sono => self.sono.as_ref().is_some_and(|d| lido.tempos == Some(d.gravado)),
            Alvo::Debounce => self.debounce.as_ref().is_some_and(|d| lido.debounce == Some(d.gravado)),
            _ => false,
        }
    }
}

/// Pelo cabo, seja qual for o alvo.
fn bloqueio_por(conexao: &Conexao, lendo: bool) -> Option<MotivoBloqueio> {
    match conexao {
        Conexao::Identificando => Some(MotivoBloqueio::Lendo),
        Conexao::Cabo if lendo => Some(MotivoBloqueio::Lendo),
        Conexao::Cabo => None,
        Conexao::Receptor => Some(MotivoBloqueio::SoPeloCabo),
        _ => Some(MotivoBloqueio::SemTeclado),
    }
}

/// A releitura do painel falhou antes de qualquer envio.
fn sem_painel(e: ErroGravacao) -> ErroGravacao {
    match e {
        ErroGravacao::TecladoDormiu { .. } => ErroGravacao::TecladoDormiu { enviado: false },
        _ => sem_resposta("O painel não pôde ser relido"),
    }
}

pub(super) fn sem_resposta(e: impl ToString) -> ErroGravacao {
    ErroGravacao::SemResposta { mensagem: e.to_string() }
}

impl<B: Barramento, P: FnMut(&super::Estado)> Monitor<B, P> {
    /// Põe o pedido na fila. Quem executa é `atender_gravacoes`.
    pub fn pedir(&mut self, alvo: impl Into<Alvo>, operacao: Operacao, responder: Resposta) {
        let alvo = alvo.into();
        debug_assert!(operacao.serve_para(alvo));
        if let Some(motivo) = self.bloqueio(alvo) {
            return responder(Err(ErroGravacao::Bloqueada { motivo }));
        }
        let g = &mut self.gravacoes;
        g.pedidos += 1;
        g.filas[alvo as usize].itens.push_back(Pendente { ordem: g.pedidos, operacao, responder });
        self.compor_e_publicar();
    }

    /// Quando a próxima gravação da fila pode ser feita.
    pub fn proxima_gravacao(&self) -> Option<Duration> {
        Alvo::TODOS.into_iter().filter_map(|a| self.vencimento(a)).min()
    }

    /// Até que ordem os pedidos do alvo podem ser atendidos. Uma mudança
    /// pedida antes da troca de perfil é do perfil de antes, e vice-versa.
    fn limite(&self, alvo: Alvo) -> u64 {
        let primeiro = |a: Alvo| self.gravacoes.filas[a as usize].itens.front().map_or(u64::MAX, |p| p.ordem);
        match alvo {
            Alvo::Perfil => {
                Alvo::TODOS.into_iter().filter(|a| *a != alvo).map(primeiro).min().unwrap_or(u64::MAX)
            }
            _ => primeiro(Alvo::Perfil),
        }
    }

    fn vencimento(&self, alvo: Alvo) -> Option<Duration> {
        let f = &self.gravacoes.filas[alvo as usize];
        let livre = f.itens.front().is_some_and(|p| p.ordem < self.limite(alvo));
        livre.then(|| f.ultima.map_or(Duration::ZERO, |u| u + ENTRE_GRAVACOES))
    }

    pub fn atender_gravacoes(&mut self) {
        if self.proxima_gravacao().is_some_and(|v| v <= self.relogio.agora()) {
            // Se o perfil acabou de mudar por Fn, o desfazer já não vale.
            self.atender_avisos();
        }
        for alvo in Alvo::TODOS {
            if self.vencimento(alvo).is_some_and(|v| v <= self.relogio.agora()) {
                self.atender_alvo(alvo);
            }
        }
    }

    /// O app está fechando: ninguém fica sem resposta.
    pub fn descartar_gravacoes(&mut self) {
        for alvo in Alvo::TODOS {
            self.esvaziar_fila(alvo, "O app está fechando");
        }
    }

    fn esvaziar_fila(&mut self, alvo: Alvo, mensagem: &str) {
        self.esvaziar_fila_ate(alvo, u64::MAX, mensagem);
    }

    /// Descarta os pedidos feitos antes da ordem `limite`.
    fn esvaziar_fila_ate(&mut self, alvo: Alvo, limite: u64, mensagem: &str) {
        let itens = &mut self.gravacoes.filas[alvo as usize].itens;
        let quantos = itens.iter().take_while(|p| p.ordem < limite).count();
        for p in itens.drain(..quantos).collect::<Vec<_>>() {
            (p.responder)(Err(sem_resposta(mensagem)));
        }
    }

    /// Uma leitura achou estas macros diferentes do que a tela mostrava. O que foi
    /// pedido antes disso era para a macro que a pessoa via.
    pub(super) fn descartar_pedidos_das_macros(&mut self, indices: &[u8]) {
        let da_macro = |p: &Pendente| match &p.operacao {
            Operacao::Macro(m) => indices.contains(&m.indice),
            Operacao::Tecla(PedidoDeTecla { acao: AcaoDeTecla::Mudar(texto), .. }) => {
                tecla::ler(texto).and_then(|v| tecla::de_macro(&v)).is_some_and(|(_, n)| indices.contains(&n))
            }
            _ => false,
        };
        let mut descartados = vec![];
        for alvo in [Alvo::Tecla, Alvo::Macro] {
            let itens = &mut self.gravacoes.filas[alvo as usize].itens;
            let (saem, ficam): (VecDeque<_>, VecDeque<_>) = std::mem::take(itens).into_iter().partition(da_macro);
            *itens = ficam;
            descartados.extend(saem);
        }
        if descartados.is_empty() {
            return;
        }
        self.compor_e_publicar();
        for p in descartados {
            (p.responder)(Err(sem_resposta("Não enviado: as macros mudaram no teclado. Confira e tente de novo")));
        }
    }

    fn bloqueio(&self, alvo: Alvo) -> Option<MotivoBloqueio> {
        self.gravacoes.bloqueio(alvo, &self.compor().conexao, self.lendo)
    }

    /// Mudanças seguidas viram uma só gravação; desfazer e voltar vão sozinhos.
    fn proximo_lote(&mut self, alvo: Alvo) -> Vec<Pendente> {
        let limite = self.limite(alvo);
        let fila = &mut self.gravacoes.filas[alvo as usize].itens;
        let mudancas = fila.iter().take_while(|p| p.operacao.junta() && p.ordem < limite).count();
        fila.drain(..mudancas.max(1).min(fila.len())).collect()
    }

    fn atender_alvo(&mut self, alvo: Alvo) {
        let lote = self.proximo_lote(alvo);
        self.gravacoes.filas[alvo as usize].executando = true;
        let operacoes: Vec<_> = lote.iter().map(|p| p.operacao.clone()).collect();
        let mut recusas = vec![None; lote.len()];
        let resultado = match (alvo.luz(), &operacoes[0]) {
            (Some(luz), _) => self.gravar_luz(luz, &operacoes, &mut recusas),
            (_, Operacao::Tecla(pedido)) => self.gravar_tecla(pedido),
            (_, Operacao::Macro(pedido)) => self.gravar_macro(pedido),
            (_, Operacao::Cores(pedido)) => self.gravar_cores(pedido),
            _ if alvo == Alvo::Sono => self.gravar_ajuste::<AjusteSono>(&operacoes, &mut recusas),
            _ if alvo == Alvo::Debounce => self.gravar_ajuste::<AjusteDebounce>(&operacoes, &mut recusas),
            _ => self.trocar_perfil(&operacoes, &mut recusas),
        };
        self.gravacoes.filas[alvo as usize].executando = false;
        // O valor novo chega à tela antes da resposta.
        self.compor_e_publicar();
        for (p, recusa) in lote.into_iter().zip(recusas) {
            (p.responder)(recusa.map_or_else(|| resultado.clone(), Err));
        }
        let trocadas = std::mem::take(&mut self.gravacoes.macros_trocadas);
        self.descartar_pedidos_das_macros(&trocadas);
        if resultado.as_ref().is_err_and(ErroGravacao::incerto) {
            // Sem saber o perfil, as mudanças pedidas depois também não valem.
            let perdidas = if alvo == Alvo::Perfil { &Alvo::TODOS[..] } else { &[alvo] };
            for a in perdidas {
                self.esvaziar_fila(*a, "Não enviado: a gravação anterior não pôde ser conferida");
            }
            self.compor_e_publicar();
        } else if matches!(alvo, Alvo::Tecla | Alvo::Macro) && resultado == Err(ErroGravacao::MudouNoTeclado) {
            // Foram pedidas olhando para o que havia antes.
            let o_que = if alvo == Alvo::Tecla { "as teclas" } else { "as macros" };
            self.esvaziar_fila(alvo, &format!("Não enviado: {o_que} mudaram no teclado. Confira e tente de novo"));
            self.compor_e_publicar();
        } else if alvo == Alvo::Perfil && resultado.is_err() {
            // As mudanças seguintes eram para o perfil que não veio. As que
            // vêm depois de outra troca ainda na fila continuam valendo.
            let limite = self.limite(Alvo::Principal);
            for a in Alvo::TODOS.into_iter().filter(|a| *a != Alvo::Perfil) {
                self.esvaziar_fila_ate(a, limite, "Não enviado: a troca de perfil pedida antes não aconteceu");
            }
            self.compor_e_publicar();
        }
    }

    /// O teclado do cabo, se o alvo puder ser gravado agora.
    pub(super) fn cabo_para_gravar(&self, alvo: Alvo) -> Result<usize, ErroGravacao> {
        if let Some(motivo) = self.bloqueio(alvo) {
            return Err(ErroGravacao::Bloqueada { motivo });
        }
        self.cabo_pronto()
    }

    /// O teclado em uso, se o alvo puder ser gravado por essa ligação agora.
    pub(super) fn onde_gravar(&self, alvo: Alvo) -> Result<Onde, ErroGravacao> {
        if let Some(motivo) = self.bloqueio(alvo) {
            return Err(ErroGravacao::Bloqueada { motivo });
        }
        let receptor = || self.receptores.iter().position(|r| r.pronto()).map(Onde::Receptor);
        let onde = self.cabos.iter().position(|c| c.pronto()).map(Onde::Cabo).or_else(receptor);
        onde.ok_or(ErroGravacao::Bloqueada { motivo: MotivoBloqueio::SemTeclado })
    }

    /// Para o que só se lê pelo cabo.
    pub(super) fn bloqueio_da_conexao(&self) -> Option<MotivoBloqueio> {
        bloqueio_por(&self.compor().conexao, self.lendo)
    }

    pub(super) fn cabo_pronto(&self) -> Result<usize, ErroGravacao> {
        let pronto = self.cabos.iter().position(|c| c.pronto());
        pronto.ok_or(ErroGravacao::Bloqueada { motivo: MotivoBloqueio::SemTeclado })
    }

    fn trocar_perfil(&mut self, ops: &[Operacao], recusas: &mut [Option<ErroGravacao>]) -> Resultado {
        let i = self.onde_gravar(Alvo::Perfil)?;
        let mut pedido = None;
        for (op, recusa) in ops.iter().zip(recusas) {
            let Operacao::IrParaPerfil(numero) = op else { unreachable!("o lote só tem trocas de perfil") };
            match numero.checked_sub(1).and_then(|p| Some((p, perfil::quadro(p)?))) {
                Some(p) => pedido = Some(p),
                None => *recusa = Some(ErroGravacao::Recusado { motivo: format!("Não existe o perfil {numero}") }),
            }
        }
        // Todos recusados: cada um já tem a sua resposta.
        let Some((novo, quadro)) = pedido else { return Ok(Gravacao { gravou: false }) };

        self.conferir_teclado(i)?;
        let mut antes = self.consultar_para_gravar(i, leitura::CMD_PERFIL)?[1];
        if antes == novo {
            let avisado = match i {
                Onde::Cabo(i) => self.cabos[i].transporte.as_mut().and_then(|t| t.perfil_avisado()),
                Onde::Receptor(_) => None,
            };
            if self.gravacoes.perfil == Some(novo + 1) && avisado.is_none_or(|p| p == novo) {
                return Ok(Gravacao { gravou: false });
            }
            // Ou mudou por Fn sem que o app soubesse, e o painel é outro, ou esta
            // resposta era vazia e só parecia o perfil 1. Nada foi enviado, então
            // uma falha aqui não é "incerto".
            let lido = self.reler_painel(i).map_err(sem_painel)?;
            let Some(lido) = lido else { return Err(sem_resposta("O teclado não informou o perfil ativo")) };
            if lido.numero == novo + 1 {
                return Ok(Gravacao { gravou: false });
            }
            antes = lido.numero - 1;
            self.conferir_teclado(i)?;
        }
        let relido = self.gravar_e_reler(i, Alvo::Perfil, &quadro, Releitura::Consulta(leitura::CMD_PERFIL), |q| q[1] == antes)?[1];
        let avisado = match i {
            Onde::Cabo(i) => {
                self.cabos[i].transporte.as_ref().is_some_and(|t| t.avisos().contains(&[EVENTO_PERFIL, novo]))
            }
            Onde::Receptor(_) => false,
        };
        let lido = self.reler_painel(i)?;

        // A resposta "perfil 1" é igual ao pedido: sozinha, ela não prova nada.
        let provado = novo != 0 || relido == novo || avisado;
        match lido {
            Some(p) if p.numero == novo + 1 && provado => Ok(Gravacao { gravou: true }),
            Some(p) if p.numero != novo + 1 => Err(ErroGravacao::NaoConferiu { lido: Lido::Perfil(p) }),
            _ => {
                self.marcar_releitura(i);
                let mensagem = "O teclado não confirmou em qual perfil ficou".into();
                Err(ErroGravacao::Incerto { cabo_saiu: false, causa: None, mensagem })
            }
        }
    }

    /// Lê tudo outra vez depois de uma troca de perfil, com `lendo` ligado, porque
    /// não se sabe o que cada perfil guarda. Devolve o perfil lido.
    fn reler_painel(&mut self, onde: impl Into<Onde>) -> Result<Option<Perfil>, ErroGravacao> {
        let onde = onde.into();
        let lendo = std::mem::replace(&mut self.lendo, true);
        self.compor_e_publicar();
        if let Onde::Cabo(i) = onde
            && let Some(t) = self.cabos[i].transporte.as_mut()
        {
            // Os avisos até aqui são desta troca.
            t.atender_aviso_de_perfil();
        }
        let leitura = self.transporte(onde).and_then(ler_teclado);
        self.lendo = lendo;
        match leitura {
            Ok(Leitura::Painel(mut p)) => {
                let agora = self.relogio.agora();
                p.agendar(agora);
                let lido = p.configuracao.perfil.clone();
                self.gravacoes.observar(&p.configuracao.luzes, lido.as_ref().map(|p| p.numero));
                match onde {
                    Onde::Cabo(i) => {
                        self.cabos[i].situacao = Situacao::Pronto(p);
                        self.cabos[i].verificar_em = agora + INTERVALO_BATIMENTO;
                    }
                    Onde::Receptor(i) => self.receptores[i].situacao = Situacao::Pronto(p),
                }
                Ok(lido)
            }
            Ok(Leitura::NaoSuportado(_)) => {
                self.identificar_de_novo(onde);
                let mensagem = "Outro teclado foi ligado no lugar".into();
                Err(ErroGravacao::Incerto { cabo_saiu: matches!(onde, Onde::Cabo(_)), causa: None, mensagem })
            }
            Err(e) => Err(self.ficou_incerto(onde, e)),
        }
    }

    fn gravar_luz(&mut self, alvo: AlvoLuz, ops: &[Operacao], recusas: &mut [Option<ErroGravacao>]) -> Resultado {
        let i = self.onde_gravar(alvo.into())?;
        let original = self.gravacoes.originais.ler(ID_SUPORTADO, alvo);
        let volta = match ops[0] {
            Operacao::Mudar(_) => None,
            Operacao::Desfazer => {
                Some(self.gravacoes.luzes[alvo as usize].desfazer.as_ref().ok_or(ErroGravacao::SemVolta)?.antes)
            }
            Operacao::VoltarAoOriginal => Some(original.ok_or(ErroGravacao::SemVolta)?),
            Operacao::IrParaPerfil(_)
            | Operacao::Tecla(_)
            | Operacao::MudarSono(_)
            | Operacao::MudarDebounce(_)
            | Operacao::Cores(_)
            | Operacao::Macro(_) => unreachable!("têm as suas próprias filas"),
        };

        self.conferir_teclado(i)?;
        self.conferir_perfil_no_radio(i)?;
        let resposta = self.consultar_para_gravar(i, alvo.comando_de_leitura())?;
        self.guardar_lido(i, alvo, &resposta);
        let antes = luz::bytes(&resposta);

        let mut memoria = self.gravacoes.luzes[alvo as usize].memoria.clone();
        let novo = if let Some(b) = volta {
            let desfazer = &self.gravacoes.luzes[alvo as usize].desfazer;
            if matches!(ops[0], Operacao::Desfazer)
                && !desfazer.as_ref().is_some_and(|d| luz::equivalentes(alvo, &d.gravado, &antes))
            {
                return Err(ErroGravacao::MudouNoTeclado);
            }
            luz::normalizar(alvo, &b)
        } else {
            // Um por vez, na ordem: um pedido recusado não derruba os outros.
            let mut n = antes;
            for (op, recusa) in ops.iter().zip(recusas) {
                let Operacao::Mudar(m) = op else { unreachable!("o lote só tem mudanças") };
                let mut tentativa = memoria.clone();
                match luz::aplicar(alvo, &n, m, &mut tentativa) {
                    Ok(b) => (n, memoria) = (b, tentativa),
                    Err(motivo) => *recusa = Some(ErroGravacao::Recusado { motivo }),
                }
            }
            n
        };
        if luz::equivalentes(alvo, &novo, &antes) {
            return Ok(Gravacao { gravou: false });
        }
        if !luz::valida(alvo, &novo) {
            return Err(ErroGravacao::Recusado { motivo: "O valor guardado tem um campo que o app não grava".into() });
        }
        self.gravacoes
            .originais
            .guardar(ID_SUPORTADO, alvo, &resposta)
            .map_err(|mensagem| ErroGravacao::OriginalNaoSalvo { mensagem })?;

        let lida = self.gravar_e_reler(i, alvo.into(), &alvo.quadro(&novo), Releitura::Consulta(alvo.comando_de_leitura()), |q| {
            luz::equivalentes(alvo, &luz::bytes(q), &antes)
        })?;
        self.guardar_lido(i, alvo, &lida);
        let lida = luz::bytes(&lida);
        let p = &mut self.gravacoes.luzes[alvo as usize];
        if !luz::equivalentes(alvo, &lida, &novo) {
            p.desfazer = None;
            return Err(ErroGravacao::NaoConferiu { lido: Lido::Luz(alvo.decodificar(&lida)) });
        }
        memoria.observar(alvo, &lida);
        p.memoria = memoria;
        p.desfazer = Some(Desfazer { antes, gravado: lida });
        Ok(Gravacao { gravou: true })
    }

    /// O canal só aceita a gravação depois desta leitura. Pelo receptor ela vale para
    /// as seguintes, até ele cair ou o teclado sumir do rádio.
    pub(super) fn conferir_teclado(&mut self, onde: impl Into<Onde>) -> Result<(), ErroGravacao> {
        let onde = onde.into();
        if let Onde::Receptor(i) = onde
            && self.receptores[i].transporte.as_ref().is_some_and(|t| t.identificado())
        {
            return Ok(());
        }
        let q = self.consultar_para_gravar(onde, leitura::CMD_IDENTIFICACAO)?;
        let ident = Identificacao::ler(&q);
        if ident.id == ID_SUPORTADO && !ident.bootloader {
            if let Onde::Cabo(i) = onde {
                self.cabos[i].verificar_em = self.relogio.agora() + INTERVALO_BATIMENTO;
            }
            return Ok(());
        }
        self.identificar_de_novo(onde);
        Err(match (ident.bootloader, ident.id) {
            (true, _) => sem_resposta(Erro::ModoDeAtualizacao),
            (_, 0) => sem_resposta(Erro::SemIdentificacao),
            _ => ErroGravacao::Bloqueada { motivo: MotivoBloqueio::SemTeclado },
        })
    }

    pub(super) fn consultar_para_gravar(&mut self, onde: impl Into<Onde>, comando: u8) -> Result<Quadro, ErroGravacao> {
        let onde = onde.into();
        self.transporte(onde).and_then(|t| t.consultar(comando)).map_err(|e| self.nada_saiu(onde, e))
    }

    pub(super) fn transporte(&mut self, onde: Onde) -> Result<&mut dyn Transporte, Erro> {
        let t = match onde {
            Onde::Cabo(i) => self.cabos[i].transporte.as_mut().map(|t| t as &mut dyn Transporte),
            Onde::Receptor(i) => self.receptores[i].transporte.as_mut().map(|t| t as &mut dyn Transporte),
        };
        t.ok_or(Erro::Desconectado)
    }

    pub(super) fn painel(&mut self, onde: Onde) -> Option<&mut super::Painel> {
        let situacao = match onde {
            Onde::Cabo(i) => &mut self.cabos[i].situacao,
            Onde::Receptor(i) => &mut self.receptores[i].situacao,
        };
        if let Situacao::Pronto(p) = situacao { Some(p) } else { None }
    }

    /// O próximo passo relê tudo e mostra o valor real.
    pub(super) fn marcar_releitura(&mut self, onde: Onde) {
        match onde {
            Onde::Cabo(i) => self.cabos[i].reler = true,
            Onde::Receptor(i) => self.receptores[i].reler = true,
        }
    }

    /// Pelo receptor o app não vê a troca de perfil por Fn: sem isto, a mudança feita
    /// olhando para um perfil iria para outro. Pelo cabo, o aviso já basta.
    pub(super) fn conferir_perfil_no_radio(&mut self, onde: Onde) -> Result<(), ErroGravacao> {
        if let Onde::Cabo(_) = onde {
            return Ok(());
        }
        let ativo = self.consultar_para_gravar(onde, leitura::CMD_PERFIL)?[1];
        if self.gravacoes.perfil == Some(ativo.saturating_add(1)) {
            return Ok(());
        }
        self.reler_painel(onde).map_err(sem_painel)?;
        Err(ErroGravacao::MudouNoTeclado)
    }

    fn cabo_ligado(&self) -> bool {
        let ignorados = self.cabos_ignorados.borrow();
        self.barramento.vigia_do_cabo()().iter().any(|c| !ignorados.contains(c))
    }

    /// A troca falhou antes de a gravação sair.
    pub(super) fn nada_saiu(&mut self, onde: Onde, e: Erro) -> ErroGravacao {
        match onde {
            Onde::Cabo(i) if e.perdeu_o_canal() => self.identificar_de_novo(i),
            Onde::Cabo(_) => {}
            Onde::Receptor(i) if self.cabo_ligado() => {
                self.calar_receptor(i);
                return sem_resposta("O cabo foi ligado antes do envio");
            }
            Onde::Receptor(i) if e.perdeu_o_canal() => self.receptor_caiu(i, &e),
            Onde::Receptor(i) if matches!(e, Erro::SemResposta) => {
                self.teclado_dormiu(i);
                return ErroGravacao::TecladoDormiu { enviado: false };
            }
            Onde::Receptor(_) => {}
        }
        sem_resposta(e)
    }

    /// Envia uma única vez e lê o valor de volta, com tempo para o
    /// teclado trocar o que `antigo` reconhece.
    pub(super) fn gravar_e_reler(
        &mut self,
        onde: Onde,
        alvo: Alvo,
        q: &Quadro,
        o_que: Releitura,
        antigo: impl Fn(&Quadro) -> bool,
    ) -> Result<Quadro, ErroGravacao> {
        let resultado = match onde {
            Onde::Cabo(i) => self.cabos[i].transporte.as_mut().ok_or(EnvioParado::NadaSaiu(Erro::Desconectado)).and_then(|t| {
                t.gravar(q).map_err(EnvioParado::de)?;
                Ok(t.reler(&o_que, antigo))
            }),
            Onde::Receptor(i) => {
                self.receptores[i].transporte.as_mut().ok_or(EnvioParado::NadaSaiu(Erro::Desconectado)).and_then(|t| {
                    t.gravar(q)?;
                    Ok(t.reler(&o_que, antigo))
                })
            }
        };
        let lida = match resultado {
            Err(EnvioParado::NadaSaiu(e @ Erro::ComandoBloqueado(_))) => {
                return Err(ErroGravacao::Recusado { motivo: e.to_string() });
            }
            Err(EnvioParado::NadaSaiu(e)) => return Err(self.nada_saiu(onde, e)),
            Err(EnvioParado::NaoSeSabe(e)) => Err(e),
            Ok(lida) => lida,
        };
        self.depois_do_envio(onde, alvo, lida)
    }

    fn depois_do_envio(&mut self, onde: Onde, alvo: Alvo, lida: Result<Quadro, Erro>) -> Result<Quadro, ErroGravacao> {
        self.gravacoes.gravou_agora(alvo, self.relogio.agora());
        match alvo.luz() {
            None if alvo == Alvo::Perfil => self.gravacoes.esquecer_desfazer(),
            Some(l) if lida.is_err() => self.gravacoes.luzes[l as usize].desfazer = None,
            _ => {}
        }
        lida.map_err(|e| self.ficou_incerto(onde, e))
    }

    pub(super) fn ficou_incerto(&mut self, onde: impl Into<Onde>, e: Erro) -> ErroGravacao {
        let i = match onde.into() {
            Onde::Cabo(i) => i,
            Onde::Receptor(i) => return self.ficou_incerto_no_radio(i, e),
        };
        let presentes = self.barramento.vigia_do_cabo()();
        let cabo_saiu = e.perdeu_o_canal() || !presentes.contains(&self.cabos[i].dispositivo.chave());
        if cabo_saiu {
            self.identificar_de_novo(i);
        } else {
            // O próximo passo relê tudo e mostra o valor real.
            self.cabos[i].reler = true;
        }
        ErroGravacao::Incerto { cabo_saiu, causa: None, mensagem: e.to_string() }
    }

    fn ficou_incerto_no_radio(&mut self, i: usize, e: Erro) -> ErroGravacao {
        let mensagem = e.to_string();
        let causa = if self.cabo_ligado() {
            // O receptor não recebe mais nada, e o próximo passo lê pelo cabo.
            self.calar_receptor(i);
            Some(Causa::CaboLigado)
        } else if e.perdeu_o_canal() {
            self.receptor_caiu(i, &e);
            Some(Causa::ReceptorCaiu)
        } else if matches!(e, Erro::SemResposta) {
            self.teclado_dormiu(i);
            return ErroGravacao::TecladoDormiu { enviado: true };
        } else {
            self.receptores[i].reler = true;
            None
        };
        ErroGravacao::Incerto { cabo_saiu: false, causa, mensagem }
    }

    /// O perfil trocado por Fn chega como aviso. Relê o painel inteiro.
    pub(super) fn atender_avisos(&mut self) {
        for i in 0..self.cabos.len() {
            let c = &mut self.cabos[i];
            let Some(t) = c.transporte.as_mut() else { continue };
            let Some(avisado) = t.perfil_avisado() else { continue };
            let numero = avisado.saturating_add(1);
            if self.gravacoes.perfil != Some(numero) {
                // Vale já, mesmo que a releitura espere ou traga outro número.
                self.gravacoes.esquecer_desfazer();
            }
            let Situacao::Pronto(p) = &c.situacao else { continue };
            // Se já há uma releitura marcada, ela basta.
            if c.reler {
                t.atender_aviso_de_perfil();
                continue;
            }
            let agora = self.relogio.agora();
            if agora < self.gravacoes.avisos_livres_em {
                continue;
            }
            if agora >= self.gravacoes.avisos_livres_em + ESQUECER_AVISOS_VAZIOS {
                self.gravacoes.avisos_vazios = 0;
            }
            let antes = p.configuracao.clone();
            self.relogio.esperar(PAUSA_APOS_AVISO);
            // Uma falha aqui já deixa marcada a próxima leitura.
            if let Ok(lido) = self.reler_painel(i) {
                let c = &mut self.cabos[i];
                if matches!(&c.situacao, Situacao::Pronto(p) if p.configuracao == antes) {
                    let g = &mut self.gravacoes;
                    let n = g.avisos_vazios.min(ESPERA_APOS_AVISO_VAZIO.len() - 1);
                    g.avisos_vazios += 1;
                    g.avisos_livres_em = self.relogio.agora() + ESPERA_APOS_AVISO_VAZIO[n];
                } else {
                    self.gravacoes.avisos_vazios = 0;
                }
                // O aviso e a leitura discordam: uma das duas respostas era vazia
                // ou o teclado ainda não tinha terminado. Lê só mais uma vez.
                c.reler = avisado < perfil::QUANTOS && lido.is_some_and(|p| p.numero != numero);
            }
            self.compor_e_publicar();
        }
    }

    /// Fecha o canal; o próximo passo confere o ID antes de reler.
    pub(super) fn identificar_de_novo(&mut self, onde: impl Into<Onde>) {
        match onde.into() {
            Onde::Cabo(i) => {
                self.cabos[i].transporte = None;
                self.cabos[i].situacao = Situacao::Pendente;
            }
            // O canal é do receptor, que continua o mesmo.
            Onde::Receptor(i) => self.receptores[i].situacao = Situacao::Pendente,
        }
    }

    fn guardar_lido(&mut self, i: Onde, alvo: AlvoLuz, q: &Quadro) {
        if let Some(p) = self.painel(i) {
            p.configuracao.guardar_luz(alvo, q);
            p.configuracao.falhas.retain(|f| f.item != alvo.item());
        }
    }
}
