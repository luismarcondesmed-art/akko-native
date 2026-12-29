//! Dono único do HID: descobre os dispositivos, identifica o teclado, lê as
//! configurações e publica o estado quando ele muda.
//!
//! O `Monitor` é uma máquina de estados sem thread, para poder ser testada com
//! dispositivos simulados. `iniciar` a coloca em uma thread própria.
use crate::barramento::{Barramento, BarramentoHid, Porta};
use crate::canal::{Dispositivo, Erro};
use crate::originais::{ARQUIVO, Originais};
use crate::protocolo::leitura::{self, Identificacao, Luz, Opcoes, Perfil, Sono};
use crate::protocolo::luz::{self, AlvoLuz, Bytes};
use crate::protocolo::cores::Cores;
use crate::protocolo::macros::MacroCrua;
use crate::protocolo::quadro::Quadro;
use crate::protocolo::sono::{self, Tempos};
use crate::protocolo::tecla::Matriz;
use crate::protocolo::receptor::StatusReceptor;
use crate::relogio::{Relogio, RelogioReal, agora_em_ms};
use crate::transporte::{Cabo, Interromper, Receptor, Transporte};
use copia::{CopiaEmCurso, Finalidade, Progresso, RespostaDaCopia};
use cores::CoresLidas;
use historico::Historico;
use gravacao::{Alvo, EstadoDaGravacao, Gravacoes, Operacao, Resposta};
use macros::{AndamentoDaLeitura, BuscaDeMacros, LeituraDasMacros, Lidas, MacrosLidas, Parciais, ProgressoDaMacro};
use portas::PortasInstaveis;
use teclas::{BuscaDeCopias, RespostaDasTeclas, TeclasLidas};
use serde::Serialize;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

mod ajustes;
pub mod copia;
pub mod cores;
pub mod gravacao;
pub(crate) mod historico;
pub mod macros;
pub mod portas;
pub mod teclas;

pub use crate::permitidos::ID_SUPORTADO;
const NOME_DO_MODELO: &str = "5087 V3";

/// Intervalo entre as enumerações.
const CICLO: Duration = Duration::from_secs(1);
const INTERVALO_STATUS: Duration = Duration::from_secs(2);
/// Com o painel lido. Cada consulta é um envio, e é o envio que derruba o receptor
/// (docs/PROTOCOLO.md, 3.2). Uma gravação faz as suas próprias consultas.
const INTERVALO_STATUS_PRONTO: Duration = Duration::from_secs(30);
/// Com o teclado sem responder há mais de `CONSULTAS_COM_PRESSA` consultas.
const INTERVALO_STATUS_AUSENTE: Duration = Duration::from_secs(15);
const CONSULTAS_COM_PRESSA: u32 = 30;
/// Confirma que o teclado no cabo ainda é o mesmo e responde, inclusive quando
/// ele é religado rápido demais para a enumeração perceber.
const INTERVALO_BATIMENTO: Duration = Duration::from_secs(3);
const NOVA_TENTATIVA_USB: Duration = Duration::from_secs(3);
/// Maior pelo rádio, para não gastar a bateria com pedidos sem resposta.
const NOVA_TENTATIVA_RADIO: Duration = Duration::from_secs(10);
const FALHAS_SEGUIDAS_MAX: usize = 2;
/// Espera antes de voltar a abrir um receptor que caiu. Na segunda queda seguida o app
/// para: cada envio pode derrubá-lo de novo (docs/PROTOCOLO.md, 3.2).
const ESPERA_APOS_QUEDA: Duration = Duration::from_secs(3);
const QUEDAS_PARA_PARAR: usize = 2;
/// Direto no computador, um receptor travado recusa os envios sem sair do USB: tentar de
/// novo não corta a digitação. Depois da última, só religando, reabrindo o app, pedindo ou
/// quando o computador acorda.
const ESPERA_DO_TRAVADO: [Duration; 2] = [Duration::from_secs(5 * 60), Duration::from_secs(30 * 60)];
/// Folga além do combinado a partir da qual o computador esteve suspenso.
const FOLGA_DA_SUSPENSAO: Duration = Duration::from_secs(10);
/// Ao acordar, o USB e o rádio ainda estão se refazendo.
const SILENCIO_AO_ACORDAR: Duration = Duration::from_secs(5);
/// Tempo para o serviço reiniciar a porta USB depois do pedido. Se o receptor sai nesse
/// meio, foi o serviço, e não uma queda.
const PRAZO_DO_REINICIO: Duration = Duration::from_secs(20);
const SILENCIO_APOS_REINICIO: Duration = Duration::from_secs(2);
/// Cada reinício corta a digitação por cerca de 1 s.
const REINICIOS_POR_HORA: usize = 3;
const UMA_HORA: Duration = Duration::from_secs(3600);
/// Consultas de status boas em seguida para esquecer as quedas anteriores.
const STATUS_BONS_PARA_ESQUECER: u32 = 10;
/// Depois de cair, o receptor real volta em cerca de 1 s. Até este tempo a tela não diz
/// que ele saiu.
const VOLTA_DA_QUEDA: Duration = Duration::from_secs(5);
/// Ausência a partir da qual o receptor foi retirado, e não só reiniciou.
const AUSENCIA_PARA_ESQUECER: Duration = Duration::from_secs(15);
/// Respostas de status inválidas seguidas até reabrir o receptor. Antes disso
/// é provável que outro programa esteja usando o mesmo canal.
const STATUS_INVALIDOS_MAX: usize = 3;
/// Espera antes de reler sozinho os itens que falharam. Depois da última, só o
/// usuário pede de novo.
const ESPERA_PARA_COMPLETAR: [Duration; 3] =
    [Duration::from_secs(5), Duration::from_secs(20), Duration::from_secs(60)];
const PRAZO_PARA_ENCERRAR: Duration = Duration::from_secs(2);

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "tipo", rename_all = "camelCase")]
pub enum Conexao {
    /// Ainda não houve a primeira enumeração.
    Procurando,
    SemDispositivo,
    Identificando,
    Cabo,
    Receptor,
    ReceptorSemTeclado { detalhe: Option<String> },
    /// `id` é `None` para um produto a que o app nem chega a perguntar.
    NaoSuportado { id: Option<u32> },
    /// O receptor cai do USB quando o app fala com ele nesta porta, e corta a digitação.
    /// O app parou de tentar.
    #[serde(rename_all = "camelCase")]
    PortaInstavel { em_hub: Option<bool> },
    Erro { mensagem: String },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Teclado {
    pub id: u32,
    pub modelo: &'static str,
    pub firmware: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bateria {
    pub percentual: u8,
    /// Falso quando é só o último valor que o receptor guardou.
    pub atual: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FalhaDeLeitura {
    pub item: &'static str,
    pub motivo: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Configuracao {
    pub luz_principal: Option<Luz>,
    pub luz_lateral: Option<Luz>,
    pub sono: Option<Sono>,
    pub perfil: Option<Perfil>,
    pub opcoes: Option<Opcoes>,
    pub debounce: Option<u8>,
    pub versao_radio: Option<u16>,
    pub falhas: Vec<FalhaDeLeitura>,
    /// As luzes como foram lidas, na ordem de `AlvoLuz`.
    #[serde(skip)]
    luzes: [Option<Bytes>; 2],
    /// O sono como foi lido, se o app puder gravá-lo.
    #[serde(skip)]
    tempos: Option<Tempos>,
}

impl Configuracao {
    fn guardar_luz(&mut self, alvo: AlvoLuz, q: &Quadro) {
        let b = luz::bytes(q);
        let lida = Some(alvo.decodificar(&b));
        match alvo {
            AlvoLuz::Principal => self.luz_principal = lida,
            AlvoLuz::Lateral => self.luz_lateral = lida,
        }
        self.luzes[alvo as usize] = Some(b);
    }

    fn guardar_sono(&mut self, q: &Quadro) {
        self.sono = Some(leitura::sono(q));
        self.tempos = sono::tempos(q);
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Estado {
    /// Cresce a cada publicação; a interface descarta estados mais antigos.
    pub revisao: u64,
    pub conexao: Conexao,
    pub lendo: bool,
    pub receptor_presente: bool,
    pub teclado: Option<Teclado>,
    pub bateria: Option<Bateria>,
    pub configuracao: Option<Configuracao>,
    /// Momento da leitura, em ms desde 1970.
    pub lido_em: Option<u64>,
    pub gravacao: EstadoDaGravacao,
    /// Durante a leitura completa, para criar ou comparar uma cópia.
    pub copia: Option<Progresso>,
    /// Só depois de `ler_teclas`.
    pub teclas: Option<TeclasLidas>,
    /// Só depois de `ler_cores`.
    pub cores: Option<CoresLidas>,
    /// Só depois de `ler_macros`.
    pub macros: Option<MacrosLidas>,
    /// Durante `ler_macros`. Volta a zero se a leitura recomeça.
    pub leitura_das_macros: Option<AndamentoDaLeitura>,
}

impl Estado {
    /// Sem as macros, que podem ser algo digitado pela pessoa.
    pub fn para_o_log(&self) -> String {
        serde_json::to_string(&Self { macros: None, ..self.clone() }).unwrap_or_default()
    }
}

impl Default for Estado {
    fn default() -> Self {
        Self {
            revisao: 0,
            conexao: Conexao::Procurando,
            lendo: false,
            receptor_presente: false,
            teclado: None,
            bateria: None,
            configuracao: None,
            lido_em: None,
            gravacao: EstadoDaGravacao::default(),
            copia: None,
            teclas: None,
            cores: None,
            macros: None,
            leitura_das_macros: None,
        }
    }
}

struct Painel {
    identificacao: Identificacao,
    configuracao: Configuracao,
    lido_em: u64,
    /// Novas leituras automáticas já feitas dos itens que falharam.
    repeticoes: usize,
    completar_em: Option<Duration>,
    /// Perfil, de 0 a 3, e as suas teclas.
    teclas: Option<(u8, Matriz)>,
    /// Padrão, de 0 a 4, e as cores dele.
    cores: Option<(u8, Cores)>,
    macros: Option<Lidas>,
    /// O que a leitura em curso já trouxe. Some junto com o painel.
    macros_parciais: Option<Parciais>,
}

impl Painel {
    fn agendar(&mut self, agora: Duration) {
        let espera = ESPERA_PARA_COMPLETAR.get(self.repeticoes).filter(|_| !self.configuracao.falhas.is_empty());
        self.completar_em = espera.map(|e| agora + *e);
    }

    /// Relê os itens que falharam, se já for hora.
    fn completar(&mut self, t: &mut dyn Transporte, relogio: &dyn Relogio) -> Result<(), Erro> {
        if self.completar_em.is_none_or(|q| relogio.agora() < q) {
            return Ok(());
        }
        self.repeticoes += 1;
        ler_itens(t, &mut self.configuracao)?;
        self.agendar(relogio.agora());
        Ok(())
    }
}

enum Situacao {
    /// Deve ser identificado no próximo passo.
    Pendente,
    /// Só no receptor: há um cabo ligado e nada pode ser enviado.
    EmSilencio,
    /// Só no receptor: nada é enviado nesta porta até a pessoa pedir.
    PortaInstavel { em_hub: Option<bool> },
    Pronto(Box<Painel>),
    NaoSuportado(u32),
    /// Só no receptor. `tentar_em` vale quando o rádio diz que o teclado está
    /// presente, mas ele não respondeu.
    SemTeclado { detalhe: Option<String>, tentar_em: Duration },
    Falha { mensagem: String, tentar_em: Duration },
}

struct Conectado<T> {
    dispositivo: Dispositivo,
    /// Só no receptor, depois de atendido uma vez.
    porta: Option<Porta>,
    transporte: Option<T>,
    situacao: Situacao,
    /// Próximo batimento (cabo) ou próxima consulta de status (receptor).
    verificar_em: Duration,
    status: Option<StatusReceptor>,
    status_invalidos: usize,
    /// Consultas seguidas sem um painel na tela.
    consultas_sem_painel: u32,
    /// O usuário pediu nova leitura. O painel atual fica na tela até o fim dela.
    reler: bool,
}

impl<T> Conectado<T> {
    fn novo(dispositivo: Dispositivo) -> Self {
        Self {
            dispositivo,
            porta: None,
            transporte: None,
            situacao: Situacao::Pendente,
            verificar_em: Duration::ZERO,
            status: None,
            status_invalidos: 0,
            consultas_sem_painel: 0,
            reler: false,
        }
    }

    /// Fecha o canal e agenda outra tentativa.
    fn falhar(&mut self, mensagem: String, tentar_em: Duration) {
        self.transporte = None;
        self.status = None;
        self.status_invalidos = 0;
        self.situacao = Situacao::Falha { mensagem, tentar_em };
    }

    fn pronto(&self) -> bool {
        matches!(self.situacao, Situacao::Pronto(_))
    }
}

/// Quedas seguidas do receptor em uma porta, enquanto o app falava com ele.
struct Queda {
    porta: Porta,
    seguidas: usize,
    livre_em: Duration,
    /// O receptor saiu do USB desde então: a queda cortou a digitação.
    saiu: bool,
    /// Tentativas já feitas depois de parar.
    tentativas: usize,
}

/// As cópias de segurança no disco.
pub trait Copias: Clone {
    /// As teclas do perfil, de 0 a 3, em cada cópia; `None` na que não as tem.
    fn teclas(&self, perfil: u8) -> Vec<Option<Matriz>>;
    /// O mesmo para uma macro, de 0 a 15.
    fn macros(&self, indice: u8) -> Vec<Option<MacroCrua>>;
}

/// Para quem não vai gravar teclas nem macros.
#[derive(Clone)]
pub struct SemCopias;

impl Copias for SemCopias {
    fn teclas(&self, _perfil: u8) -> Vec<Option<Matriz>> {
        vec![]
    }
    fn macros(&self, _indice: u8) -> Vec<Option<MacroCrua>> {
        vec![]
    }
}

/// O que o app guarda no computador para poder voltar atrás.
pub struct Guardados {
    pub originais: Originais,
    pub copias: BuscaDeCopias,
    pub copias_das_macros: BuscaDeMacros,
    pub portas: PortasInstaveis,
}

pub struct Monitor<B: Barramento, P: FnMut(&Estado)> {
    barramento: B,
    relogio: Rc<dyn Relogio>,
    publicar: P,
    cabos: Vec<Conectado<Cabo>>,
    receptores: Vec<Conectado<Receptor>>,
    queda: Option<Queda>,
    /// Quando se pediu ao serviço para reiniciar a porta, na última hora.
    reinicios: Vec<Duration>,
    /// Nada é enviado ao receptor até aqui.
    silencio_ate: Duration,
    historico: Option<Historico>,
    /// Para dizer no histórico quanto demorou.
    identificando_desde: Option<Duration>,
    portas: PortasInstaveis,
    status_bons: u32,
    receptor_ausente_desde: Option<Duration>,
    /// Cabos de outro modelo: não impedem o uso do receptor.
    cabos_ignorados: Rc<RefCell<Vec<String>>>,
    ha_desconhecido: bool,
    /// Ligado quando o app está fechando.
    parar: Arc<AtomicBool>,
    falha_do_barramento: Option<String>,
    enumerou: bool,
    lendo: bool,
    gravacoes: Gravacoes,
    copia: Option<CopiaEmCurso>,
    progresso_da_macro: Option<ProgressoDaMacro>,
    lendo_macros: Option<LeituraDasMacros>,
    estado: Estado,
}

/// Resultado de identificar e ler um teclado.
enum Leitura {
    Painel(Box<Painel>),
    NaoSuportado(u32),
}

impl<B: Barramento, P: FnMut(&Estado)> Monitor<B, P> {
    pub fn novo(barramento: B, relogio: Rc<dyn Relogio>, parar: Arc<AtomicBool>, guarda: Guardados, publicar: P) -> Self {
        Self {
            barramento,
            relogio,
            publicar,
            cabos: vec![],
            receptores: vec![],
            queda: None,
            reinicios: vec![],
            silencio_ate: Duration::ZERO,
            historico: None,
            identificando_desde: None,
            portas: guarda.portas,
            status_bons: 0,
            receptor_ausente_desde: None,
            cabos_ignorados: Rc::default(),
            ha_desconhecido: false,
            parar,
            falha_do_barramento: None,
            enumerou: false,
            lendo: false,
            gravacoes: Gravacoes::novo(guarda.originais, guarda.copias, guarda.copias_das_macros),
            copia: None,
            progresso_da_macro: None,
            lendo_macros: None,
            estado: Estado::default(),
        }
    }

    /// Quanto a thread pode ficar parada à espera de um pedido.
    fn espera(&self, proximo_passo: Duration) -> Duration {
        // Com uma leitura longa em curso não há espera, só uma olhada nos pedidos.
        if self.copiando() || self.lendo_macros() {
            return Duration::ZERO;
        }
        let quando = self.proxima_gravacao().map_or(proximo_passo, |g| g.min(proximo_passo));
        quando.saturating_sub(self.relogio.agora())
    }

    /// Enumera, atende o que venceu e publica se algo mudou.
    pub fn passo(&mut self) {
        // Se o cabo apareceu no meio da leitura pelo receptor, é atendido já.
        while self.ciclo() && !self.parar.load(Ordering::Relaxed) {}
    }

    /// Verdadeiro se uma leitura pelo receptor foi interrompida.
    fn ciclo(&mut self) -> bool {
        match self.barramento.enumerar() {
            Ok(lista) => {
                self.falha_do_barramento = None;
                self.enumerou = true;
                let (conhecidos, outros): (Vec<_>, Vec<_>) = lista.into_iter().partition(|d| d.conhecido);
                self.ha_desconhecido = !outros.is_empty();
                let (sem_fio, com_fio): (Vec<_>, Vec<_>) = conhecidos.into_iter().partition(|d| d.sem_fio);
                sincronizar(&mut self.cabos, com_fio);
                // Sair sem erro numa troca nossa é a pessoa tirando o receptor: não é queda.
                let agora = self.relogio.agora();
                if self.reiniciado_pelo_servico(&sem_fio, agora) {
                    self.anotar("o serviço reiniciou a conexão do receptor");
                    self.queda = None;
                    self.silencio_ate = agora + SILENCIO_APOS_REINICIO;
                }
                if self.tirado_da_porta_direta(&sem_fio, agora) {
                    self.queda = None;
                }
                if let Some(q) = &mut self.queda {
                    q.saiu |= self.receptores.iter().any(|r| !sem_fio.contains(&r.dispositivo));
                }
                sincronizar(&mut self.receptores, sem_fio);
                if !self.receptores.is_empty() {
                    self.receptor_ausente_desde = None;
                } else if agora - *self.receptor_ausente_desde.get_or_insert(agora) >= AUSENCIA_PARA_ESQUECER {
                    self.queda = None;
                }
            }
            Err(e) => {
                self.cabos.clear();
                self.receptores.clear();
                self.falha_do_barramento = Some(e.to_string());
            }
        }
        self.atender_avisos();
        for i in 0..self.cabos.len() {
            self.atender_cabo(i);
        }
        *self.cabos_ignorados.borrow_mut() = self
            .cabos
            .iter()
            .filter(|c| matches!(c.situacao, Situacao::NaoSuportado(_)))
            .map(|c| c.dispositivo.chave())
            .collect();
        let interromper = self.interromper_receptor();
        let mut interrompido = false;
        for i in 0..self.receptores.len() {
            interrompido |= self.atender_receptor(i, &interromper);
        }
        if let Some(p) = self.painel_em_uso() {
            let (luzes, perfil) = (p.configuracao.luzes, p.configuracao.perfil.as_ref().map(|p| p.numero));
            self.gravacoes.observar(&luzes, perfil);
        }
        self.compor_e_publicar();
        interrompido
    }

    /// Com o cabo ligado, mesmo que ele ainda não responda, consultar o receptor
    /// o derruba do USB (docs/PROTOCOLO.md, 3.2).
    fn interromper_receptor(&self) -> Interromper {
        let (cabos, ignorados, parar) =
            (self.barramento.vigia_do_cabo(), self.cabos_ignorados.clone(), self.parar.clone());
        Rc::new(move || parar.load(Ordering::Relaxed) || cabos().iter().any(|c| !ignorados.borrow().contains(c)))
    }

    fn painel_em_uso(&self) -> Option<&Painel> {
        let situacoes = self.cabos.iter().map(|c| &c.situacao).chain(self.receptores.iter().map(|r| &r.situacao));
        situacoes.into_iter().find_map(|s| match s {
            Situacao::Pronto(p) => Some(&**p),
            _ => None,
        })
    }

    /// Pedido do usuário: lê tudo outra vez, inclusive o que tinha falhado.
    pub fn reler(&mut self) {
        self.lendo = true;
        self.compor_e_publicar();
        for c in &mut self.cabos {
            preparar_releitura(c);
        }
        for r in &mut self.receptores {
            preparar_releitura(r);
        }
        // Com o cabo ligado o pedido é para ele, e a porta do receptor segue marcada.
        if !self.interromper_receptor()() {
            for i in 0..self.receptores.len() {
                let porta = self.porta_do_receptor(i).id;
                self.portas.por_a_prova(&porta);
            }
            if let Some(q) = &mut self.queda {
                q.livre_em = Duration::ZERO;
                // Pode estar fora do USB neste instante.
                self.portas.por_a_prova(&q.porta.id);
            }
        }
        self.status_bons = 0;
        self.passo();
        self.lendo = false;
        self.compor_e_publicar();
    }

    fn atender_cabo(&mut self, i: usize) {
        let agora = self.relogio.agora();
        let reler = std::mem::take(&mut self.cabos[i].reler);
        match &self.cabos[i].situacao {
            _ if reler => {}
            Situacao::Pronto(p) if agora >= self.cabos[i].verificar_em => {
                let id = p.identificacao.id;
                let c = &mut self.cabos[i];
                let vivo = c.transporte.as_mut().map(|t| t.consultar(leitura::CMD_IDENTIFICACAO));
                match vivo {
                    Some(Ok(q)) if Identificacao::ler(&q).id == id => {
                        c.verificar_em = self.relogio.agora() + INTERVALO_BATIMENTO;
                        return self.completar_cabo(i);
                    }
                    Some(Err(Erro::Interrompido)) => return,
                    // Religado ou trocado: identifica de novo já neste passo.
                    _ => {
                        c.transporte = None;
                        c.situacao = Situacao::Pendente;
                    }
                }
            }
            Situacao::Pronto(_) => return self.completar_cabo(i),
            Situacao::Pendente => {}
            Situacao::Falha { tentar_em, .. } if agora >= *tentar_em => {}
            _ => return,
        }
        self.mostrar_identificando();
        let resultado = self.conectar_cabo(i);
        let agora = self.relogio.agora();
        let c = &mut self.cabos[i];
        match resultado {
            Ok(Leitura::Painel(mut p)) => {
                p.agendar(agora);
                c.situacao = Situacao::Pronto(p);
                c.verificar_em = agora + INTERVALO_BATIMENTO;
            }
            Ok(Leitura::NaoSuportado(id)) => {
                c.transporte = None;
                c.situacao = Situacao::NaoSuportado(id);
            }
            Err(e) => c.falhar(e.to_string(), agora + NOVA_TENTATIVA_USB),
        }
    }

    fn completar_cabo(&mut self, i: usize) {
        let c = &mut self.cabos[i];
        if let (Situacao::Pronto(p), Some(t)) = (&mut c.situacao, &mut c.transporte)
            && let Err(e) = p.completar(t, &*self.relogio)
        {
            c.falhar(e.to_string(), self.relogio.agora() + NOVA_TENTATIVA_USB);
        }
    }

    fn conectar_cabo(&mut self, i: usize) -> Result<Leitura, Erro> {
        let c = &mut self.cabos[i];
        if c.transporte.is_none() {
            c.transporte = {
                let parar = self.parar.clone();
                let interromper: Interromper = Rc::new(move || parar.load(Ordering::Relaxed));
                Some(Cabo::novo(self.barramento.abrir(&c.dispositivo)?, self.relogio.clone(), interromper))
            };
        }
        ler_teclado(c.transporte.as_mut().expect("aberto acima"))
    }

    /// Verdadeiro se uma leitura foi abandonada no meio.
    fn atender_receptor(&mut self, i: usize, interromper: &Interromper) -> bool {
        let porta = self.porta_do_receptor(i);
        // Direto no computador, o que se viu foi o receptor travar, e não a porta ser ruim:
        // a marca só vale enquanto ele não for ligado de novo nem o app reaberto.
        if porta.em_hub == Some(false) && self.queda.as_ref().is_none_or(|q| q.porta.id != porta.id) {
            self.portas.por_a_prova(&porta.id);
        }
        let agora = self.relogio.agora();
        if agora < self.silencio_ate {
            return false;
        }
        if self.portas.parada(&porta.id) && porta.em_hub == Some(false) {
            self.tentar_o_travado(&porta.id, agora);
        }
        if self.portas.parada(&porta.id) {
            self.parar_na_porta(i, porta.em_hub);
            return false;
        }
        let resultado = (!interromper()).then(|| self.consultar_receptor(i, interromper));
        match resultado {
            Some(Ok(())) => false,
            None | Some(Err(Erro::Interrompido)) => {
                self.calar_receptor(i);
                resultado.is_some()
            }
            Some(Err(e)) => {
                self.receptor_caiu(i, &e);
                false
            }
        }
    }

    fn tentar_o_travado(&mut self, porta: &str, agora: Duration) {
        if let Some(q) = self.queda.as_mut().filter(|q| q.porta.id == porta && !q.saiu)
            && let Some(espera) = ESPERA_DO_TRAVADO.get(q.tentativas)
            && agora >= q.livre_em + *espera
        {
            q.tentativas += 1;
            self.portas.por_a_prova(porta);
        }
    }

    /// O computador esteve suspenso. O que se sabia de um receptor direto nele não vale mais.
    fn acordou(&mut self) {
        self.anotar("o computador acordou da suspensão");
        self.silencio_ate = self.relogio.agora() + SILENCIO_AO_ACORDAR;
        if self.queda.as_ref().is_some_and(|q| q.porta.em_hub == Some(false)) {
            self.queda = None;
        }
        for r in &mut self.receptores {
            r.consultas_sem_painel = 0;
            r.verificar_em = Duration::ZERO;
        }
    }

    fn anotar_conexao(&mut self, novo: &Estado) {
        let texto = historico::descrever(&novo.conexao);
        let agora = self.relogio.agora();
        match (&novo.conexao, self.identificando_desde) {
            (Conexao::Identificando, desde) => {
                self.identificando_desde = desde.or(Some(agora));
                return self.anotar(&texto);
            }
            (Conexao::Cabo | Conexao::Receptor, Some(d)) => self.anotar(&format!("{texto} em {:.1} s", (agora - d).as_secs_f32())),
            _ => self.anotar(&texto),
        }
        self.identificando_desde = None;
        for f in novo.configuracao.iter().flat_map(|c| &c.falhas) {
            self.anotar(&format!("não foi lido: {}: {}", f.item, f.motivo));
        }
    }

    fn anotar(&self, texto: &str) {
        if let Some(h) = &self.historico {
            h.anotar(texto);
        }
    }

    /// Direto no computador, reiniciar a porta destrava o receptor (docs/PROTOCOLO.md, 3.2).
    fn pedir_reinicio(&mut self) {
        let agora = self.relogio.agora();
        self.reinicios.retain(|r| agora - *r < UMA_HORA);
        if self.reinicios.len() < REINICIOS_POR_HORA && self.barramento.pedir_reinicio() {
            self.anotar("pedido ao serviço para reiniciar a conexão do receptor");
            self.reinicios.push(agora);
        }
    }

    fn reiniciado_pelo_servico(&self, presentes: &[Dispositivo], agora: Duration) -> bool {
        self.queda.is_some()
            && self.reinicios.last().is_some_and(|r| agora - *r < PRAZO_DO_REINICIO)
            && self.receptores.iter().any(|r| !presentes.contains(&r.dispositivo))
    }

    /// Parado, o app não envia nada: passada a queda, se o receptor sai, foi a pessoa.
    fn tirado_da_porta_direta(&self, presentes: &[Dispositivo], agora: Duration) -> bool {
        self.queda.as_ref().is_some_and(|q| agora >= q.livre_em)
            && self.receptores.iter().any(|r| {
                matches!(r.situacao, Situacao::PortaInstavel { em_hub: Some(false) }) && !presentes.contains(&r.dispositivo)
            })
    }

    fn porta_do_receptor(&mut self, i: usize) -> Porta {
        let r = &mut self.receptores[i];
        if r.porta.is_none() {
            r.porta = self.barramento.porta(&r.dispositivo);
        }
        // O caminho também muda de uma porta para outra.
        r.porta.clone().unwrap_or_else(|| Porta { id: r.dispositivo.chave(), em_hub: None })
    }

    fn parar_na_porta(&mut self, i: usize, em_hub: Option<bool>) {
        self.calar_receptor(i);
        self.receptores[i].situacao = Situacao::PortaInstavel { em_hub };
    }

    /// Fecha o canal e esquece o que o receptor tinha informado.
    fn calar_receptor(&mut self, i: usize) {
        let r = &mut self.receptores[i];
        // Logo depois de uma queda o Windows pode não saber mais dizer a porta.
        *r = Conectado { porta: r.porta.take(), situacao: Situacao::EmSilencio, ..Conectado::novo(r.dispositivo.clone()) };
    }

    fn receptor_caiu(&mut self, i: usize, e: &Erro) {
        let porta = self.porta_do_receptor(i);
        if self.portas.parada(&porta.id) {
            return self.parar_na_porta(i, porta.em_hub);
        }
        let falava = self.receptores[i].transporte.is_some();
        if !(falava && e.perdeu_o_canal()) {
            // Continua no USB: não abriu, ou outro programa usa o mesmo canal.
            let tentar_em = self.relogio.agora() + NOVA_TENTATIVA_RADIO;
            return self.receptores[i].falhar(e.to_string(), tentar_em);
        }
        self.anotar(&format!("o receptor recusou um envio ({}): {e}", porta.id));
        self.calar_receptor(i);
        self.registrar_queda(porta.clone());
        if self.portas.parada(&porta.id) && porta.em_hub == Some(false) {
            self.pedir_reinicio();
        }
        self.receptores[i].situacao = if self.portas.parada(&porta.id) {
            Situacao::PortaInstavel { em_hub: porta.em_hub }
        } else {
            Situacao::Pendente
        };
    }

    /// Pergunta de novo daqui a pouco, ou assim que o rádio disser que ele voltou.
    fn teclado_dormiu(&mut self, i: usize) {
        let tentar_em = self.relogio.agora() + NOVA_TENTATIVA_RADIO;
        self.receptores[i].situacao = Situacao::SemTeclado { detalhe: Some(Erro::SemResposta.to_string()), tentar_em };
    }

    /// Um erro devolvido aqui fecha o canal do receptor.
    fn consultar_receptor(&mut self, i: usize, interromper: &Interromper) -> Result<(), Erro> {
        let agora = self.relogio.agora();
        let porta = self.porta_do_receptor(i).id;
        let r = &mut self.receptores[i];
        if r.transporte.is_none() {
            let falhou = matches!(r.situacao, Situacao::Falha { tentar_em, .. } if agora < tentar_em);
            if falhou || self.queda.as_ref().is_some_and(|q| q.porta.id == porta && agora < q.livre_em) {
                return Ok(());
            }
            self.status_bons = 0;
            let canal = self.barramento.abrir(&r.dispositivo)?;
            r.transporte = Some(Receptor::novo(canal, self.relogio.clone(), interromper.clone()));
            r.verificar_em = agora;
        }
        if agora >= r.verificar_em {
            let t = r.transporte.as_mut().expect("aberto acima");
            let status = match t.status() {
                // Pode ser a sobra de uma resposta lida por outro programa.
                Err(Erro::StatusInvalido) => t.status(),
                s => s,
            };
            r.verificar_em = self.relogio.agora() + INTERVALO_STATUS;
            match status {
                Ok(s) => {
                    let presente = !s.fora_do_radio_ou_carregando;
                    r.status = Some(s);
                    r.status_invalidos = 0;
                    if r.pronto() && presente {
                        r.consultas_sem_painel = 0;
                        r.verificar_em = self.relogio.agora() + INTERVALO_STATUS_PRONTO;
                    } else {
                        r.consultas_sem_painel += 1;
                        if r.consultas_sem_painel > CONSULTAS_COM_PRESSA {
                            r.verificar_em = self.relogio.agora() + INTERVALO_STATUS_AUSENTE;
                        }
                    }
                    // Uma falha anterior só sai da tela quando o receptor responde.
                    if matches!(r.situacao, Situacao::Falha { .. } | Situacao::EmSilencio | Situacao::PortaInstavel { .. }) {
                        r.situacao = Situacao::Pendente;
                    }
                }
                Err(e) => {
                    r.status_invalidos += 1;
                    if e.encerra_a_leitura() || r.status_invalidos >= STATUS_INVALIDOS_MAX {
                        return Err(e);
                    }
                    return Ok(());
                }
            }
            self.status_bons += 1;
            if self.status_bons >= STATUS_BONS_PARA_ESQUECER {
                self.queda = None;
                self.portas.desmarcar(&porta);
            }
        }
        // Sem status não se sabe se o teclado está no rádio.
        let Some(status) = &r.status else { return Ok(()) };
        if status.fora_do_radio_ou_carregando {
            r.situacao = Situacao::SemTeclado { detalhe: None, tentar_em: Duration::ZERO };
            return Ok(());
        }
        let reler = std::mem::take(&mut r.reler);
        match &mut r.situacao {
            _ if reler => {}
            Situacao::Pronto(p) => {
                return p.completar(r.transporte.as_mut().expect("aberto acima"), &*self.relogio);
            }
            Situacao::Pendente => {}
            Situacao::SemTeclado { tentar_em, .. } if agora >= *tentar_em => {}
            _ => return Ok(()),
        }
        self.mostrar_identificando();
        let r = &mut self.receptores[i];
        let resultado = ler_teclado(r.transporte.as_mut().expect("aberto acima"));
        let agora = self.relogio.agora();
        r.situacao = match resultado {
            Ok(Leitura::Painel(mut p)) => {
                p.agendar(agora);
                Situacao::Pronto(p)
            }
            Ok(Leitura::NaoSuportado(id)) => Situacao::NaoSuportado(id),
            Err(e) if e.encerra_a_leitura() => return Err(e),
            Err(e) => Situacao::SemTeclado { detalhe: Some(e.to_string()), tentar_em: agora + NOVA_TENTATIVA_RADIO },
        };
        Ok(())
    }

    fn registrar_queda(&mut self, porta: Porta) {
        let antes = self.queda.as_ref().filter(|q| q.porta.id == porta.id);
        let seguidas = antes.map_or(0, |q| q.seguidas) + 1;
        let (saiu, tentativas) = antes.map_or((false, 0), |q| (q.saiu, q.tentativas));
        // Já marcada: a pessoa pediu mais uma tentativa, e ela não deu certo.
        if seguidas >= QUEDAS_PARA_PARAR || self.portas.marcada(&porta.id) {
            self.portas.marcar(&porta.id);
        }
        self.status_bons = 0;
        self.queda = Some(Queda { porta, seguidas, livre_em: self.relogio.agora() + ESPERA_APOS_QUEDA, saiu, tentativas });
    }

    fn receptor_volta_logo(&self) -> bool {
        self.receptor_ausente_desde.is_some_and(|d| self.relogio.agora() - d < VOLTA_DA_QUEDA)
    }

    /// Avisa que há uma leitura demorada, mas não por cima de um erro já na tela.
    fn mostrar_identificando(&mut self) {
        if matches!(self.compor().conexao, Conexao::Identificando) {
            self.compor_e_publicar();
        }
    }

    fn compor(&self) -> Estado {
        let mut e = Estado {
            lendo: self.lendo,
            receptor_presente: !self.receptores.is_empty(),
            ..Estado::default()
        };
        let com_painel = |e: &mut Estado, conexao, p: &Painel| {
            e.conexao = conexao;
            e.teclado = Some(Teclado {
                id: p.identificacao.id,
                modelo: NOME_DO_MODELO,
                firmware: p.identificacao.firmware(),
            });
            e.configuracao = Some(p.configuracao.clone());
            e.lido_em = Some(p.lido_em);
        };

        let cabo_pronto = self.cabos.iter().find_map(|c| match &c.situacao {
            Situacao::Pronto(p) => Some(p),
            _ => None,
        });
        let receptor_pronto = self.receptores.iter().find_map(|r| match &r.situacao {
            Situacao::Pronto(p) => Some((r, p)),
            _ => None,
        });
        // Para a bateria: o receptor em uso ou, na falta dele, o que informar algo.
        let informante = receptor_pronto.map(|(r, _)| r).or_else(|| self.receptores.iter().find(|r| r.status.is_some()));

        if let Some(p) = cabo_pronto {
            com_painel(&mut e, Conexao::Cabo, p);
        } else if let Some((_, p)) = receptor_pronto {
            com_painel(&mut e, Conexao::Receptor, p);
        } else if let Some(m) = &self.falha_do_barramento {
            e.conexao = Conexao::Erro { mensagem: m.clone() };
        } else if !self.enumerou {
            e.conexao = Conexao::Procurando;
        } else {
            let situacoes = self.cabos.iter().map(|c| &c.situacao).chain(self.receptores.iter().map(|r| &r.situacao));
            // Um dispositivo ainda não avaliado vem antes de qualquer falha, e outro
            // modelo não esconde o que se passa com o teclado certo.
            let principal = situacoes.min_by_key(|s| match s {
                Situacao::Pendente => 0,
                Situacao::NaoSuportado(_) => 2,
                Situacao::EmSilencio => 3,
                _ => 1,
            });
            e.conexao = match principal {
                None if self.ha_desconhecido => Conexao::NaoSuportado { id: None },
                None => match &self.queda {
                    // Volta sozinho: a tela não pisca nesse meio.
                    Some(q) if self.receptor_volta_logo() => {
                        if self.portas.parada(&q.porta.id) {
                            Conexao::PortaInstavel { em_hub: q.porta.em_hub }
                        } else {
                            Conexao::Identificando
                        }
                    }
                    _ => Conexao::SemDispositivo,
                },
                Some(Situacao::NaoSuportado(id)) => Conexao::NaoSuportado { id: Some(*id) },
                Some(Situacao::SemTeclado { detalhe, .. }) => Conexao::ReceptorSemTeclado { detalhe: detalhe.clone() },
                Some(Situacao::PortaInstavel { em_hub }) => Conexao::PortaInstavel { em_hub: *em_hub },
                Some(Situacao::Falha { mensagem, .. }) => Conexao::Erro { mensagem: mensagem.clone() },
                Some(Situacao::Pendente | Situacao::EmSilencio | Situacao::Pronto(_)) => Conexao::Identificando,
            };
        }
        e.bateria = informante.and_then(|r| r.status.as_ref()).and_then(|s| {
            let atual = e.conexao == Conexao::Receptor && !s.fora_do_radio_ou_carregando;
            s.bateria.map(|percentual| Bateria { percentual, atual })
        });
        let lido = self.painel_em_uso().map(|p| &p.configuracao);
        e.gravacao = self.gravacoes.estado(&e.conexao, self.lendo, lido);
        e.teclas = self.teclas_para_a_tela();
        e.cores = self.cores_para_a_tela();
        e.macros = self.macros_para_a_tela();
        e.leitura_das_macros = self.andamento_das_macros();
        e.copia = self.copia.as_ref().map(CopiaEmCurso::progresso);
        e
    }

    fn compor_e_publicar(&mut self) {
        let mut novo = self.compor();
        novo.revisao = self.estado.revisao;
        if novo != self.estado || novo.revisao == 0 {
            novo.revisao += 1;
            if novo.conexao != self.estado.conexao {
                self.anotar_conexao(&novo);
            }
            self.estado = novo;
            (self.publicar)(&self.estado);
        }
    }
}

fn preparar_releitura<T>(c: &mut Conectado<T>) {
    if c.pronto() {
        c.reler = true;
    } else {
        c.situacao = Situacao::Pendente;
    }
    c.consultas_sem_painel = 0;
    c.verificar_em = Duration::ZERO;
}

/// Mantém o que continua plugado, descarta o que saiu e acrescenta o que entrou.
fn sincronizar<T>(atuais: &mut Vec<Conectado<T>>, lista: Vec<Dispositivo>) {
    atuais.retain(|a| lista.contains(&a.dispositivo));
    for d in lista {
        if !atuais.iter().any(|a| a.dispositivo == d) {
            atuais.push(Conectado::novo(d));
        }
    }
}

fn ler_teclado(t: &mut dyn Transporte) -> Result<Leitura, Erro> {
    let identificacao = Identificacao::ler(&t.consultar(leitura::CMD_IDENTIFICACAO)?);
    if identificacao.bootloader {
        return Err(Erro::ModoDeAtualizacao);
    }
    if identificacao.id == 0 {
        // Só o eco do pedido: o teclado ainda não está pronto.
        return Err(Erro::SemIdentificacao);
    }
    if identificacao.id != ID_SUPORTADO {
        return Ok(Leitura::NaoSuportado(identificacao.id));
    }
    let mut configuracao = Configuracao::default();
    ler_itens(t, &mut configuracao)?;
    let lido_em = agora_em_ms();
    Ok(Leitura::Painel(Box::new(Painel { identificacao, configuracao, lido_em, repeticoes: 0, completar_em: None, teclas: None, cores: None, macros: None, macros_parciais: None })))
}

/// Lê tudo ou, se já houve uma leitura, só os itens que falharam nela. Um item
/// que falha não derruba os outros: fica registrado em `falhas`.
fn ler_itens(t: &mut dyn Transporte, c: &mut Configuracao) -> Result<(), Erro> {
    let pendentes: Vec<_> = std::mem::take(&mut c.falhas).into_iter().map(|f| f.item).collect();
    let mut seguidas = 0;
    type Guardar = fn(&mut Configuracao, &Quadro) -> bool;
    let itens: [(u8, &'static str, Guardar); 7] = [
        (leitura::CMD_LUZ_PRINCIPAL, "luzPrincipal", |c, q| {
            c.guardar_luz(AlvoLuz::Principal, q);
            true
        }),
        (leitura::CMD_LUZ_LATERAL, "luzLateral", |c, q| {
            c.guardar_luz(AlvoLuz::Lateral, q);
            true
        }),
        (leitura::CMD_SONO, "sono", |c, q| {
            c.guardar_sono(q);
            true
        }),
        (leitura::CMD_PERFIL, "perfil", |c, q| {
            c.perfil = leitura::perfil(q);
            c.perfil.is_some()
        }),
        (leitura::CMD_OPCOES, "opcoes", |c, q| {
            c.opcoes = Some(leitura::opcoes(q));
            true
        }),
        (leitura::CMD_DEBOUNCE, "debounce", |c, q| {
            c.debounce = Some(leitura::debounce(q));
            true
        }),
        (leitura::CMD_VERSAO_RADIO, "versaoRadio", |c, q| {
            c.versao_radio = leitura::versao_radio(q);
            true
        }),
    ];
    for (comando, item, guardar) in itens {
        if !pendentes.is_empty() && !pendentes.contains(&item) {
            continue;
        }
        let motivo = if seguidas >= FALHAS_SEGUIDAS_MAX {
            "Não lido: o teclado parou de responder".to_string()
        } else {
            match t.consultar(comando) {
                Ok(q) => {
                    seguidas = 0;
                    if guardar(c, &q) {
                        continue;
                    }
                    format!("Valor fora da faixa: {}", q[1])
                }
                Err(e) if e.encerra_a_leitura() => return Err(e),
                Err(e) => {
                    seguidas += 1;
                    e.to_string()
                }
            }
        };
        c.falhas.push(FalhaDeLeitura { item, motivo });
    }
    Ok(())
}

pub enum Pedido {
    Reler,
    Gravar { alvo: Alvo, operacao: Operacao, responder: Resposta },
    /// Perfil de 1 a 4.
    LerTeclas(u8, RespostaDasTeclas),
    /// Padrão de 1 a 5.
    LerCores(u8, RespostaDasTeclas),
    LerMacros(RespostaDasTeclas),
    /// Índice, de 0 a 15, e nome. Não acessa o teclado.
    NomearMacro(u8, String, RespostaDasTeclas),
    LerTudo(Finalidade, RespostaDaCopia),
    CancelarCopia,
    Encerrar,
}

/// Ligação do app com a thread dona do HID.
pub struct Controle {
    pedidos: Sender<Pedido>,
    parar: Arc<AtomicBool>,
    thread: JoinHandle<()>,
}

impl Controle {
    /// Só enfileira. Falso se a thread parou.
    pub fn reler(&self) -> bool {
        self.pedidos.send(Pedido::Reler).is_ok()
    }

    /// Só enfileira. `responder` é descartado sem uso se a thread parou.
    pub fn gravar(&self, alvo: impl Into<Alvo>, operacao: Operacao, responder: Resposta) {
        let _ = self.pedidos.send(Pedido::Gravar { alvo: alvo.into(), operacao, responder });
    }

    /// Só enfileira. `responder` é descartado sem uso se a thread parou.
    pub fn ler_tudo(&self, para: Finalidade, responder: RespostaDaCopia) {
        let _ = self.pedidos.send(Pedido::LerTudo(para, responder));
    }

    /// Só enfileira. `perfil` vai de 1 a 4.
    pub fn ler_teclas(&self, perfil: u8, responder: RespostaDasTeclas) {
        let _ = self.pedidos.send(Pedido::LerTeclas(perfil, responder));
    }

    /// Só enfileira. `padrao` vai de 1 a 5.
    pub fn ler_cores(&self, padrao: u8, responder: RespostaDasTeclas) {
        let _ = self.pedidos.send(Pedido::LerCores(padrao, responder));
    }

    /// Só enfileira.
    pub fn ler_macros(&self, responder: RespostaDasTeclas) {
        let _ = self.pedidos.send(Pedido::LerMacros(responder));
    }

    /// Só enfileira. `indice` vai de 0 a 15.
    pub fn nomear_macro(&self, indice: u8, nome: String, responder: RespostaDasTeclas) {
        let _ = self.pedidos.send(Pedido::NomearMacro(indice, nome, responder));
    }

    pub fn cancelar_copia(&self) {
        let _ = self.pedidos.send(Pedido::CancelarCopia);
    }

    /// Deixa terminar a troca em andamento, para não abandonar o teclado no meio
    /// de um comando. Falso se passou do prazo.
    pub fn encerrar(&self) -> bool {
        self.parar.store(true, Ordering::Relaxed);
        // Falha se a thread já terminou, o que dá no mesmo.
        let _ = self.pedidos.send(Pedido::Encerrar);
        let inicio = Instant::now();
        while !self.thread.is_finished() {
            if inicio.elapsed() > PRAZO_PARA_ENCERRAR {
                return false;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        true
    }
}

/// Inicia a thread dona do HID. `publicar` é chamado nela, a cada mudança.
/// `pasta` guarda os valores originais do teclado; `copias` acha as cópias de
/// segurança, exigidas antes de gravar uma tecla ou uma macro.
pub fn iniciar(pasta: PathBuf, copias: impl Copias + Send + 'static, publicar: impl FnMut(&Estado) + Send + 'static) -> std::io::Result<Controle> {
    iniciar_com(BarramentoHid::default, pasta, copias, publicar)
}

fn iniciar_com<B: Barramento>(
    barramento: impl FnOnce() -> B + Send + 'static,
    pasta: PathBuf,
    copias: impl Copias + Send + 'static,
    publicar: impl FnMut(&Estado) + Send + 'static,
) -> std::io::Result<Controle> {
    let (pedidos, rx) = channel();
    let parar = Arc::new(AtomicBool::new(false));
    let p = parar.clone();
    let thread = std::thread::Builder::new().name("hid".into()).spawn(move || {
        let das_teclas = copias.clone();
        let guarda = Guardados {
            originais: Originais::abrir(pasta.join(ARQUIVO)),
            copias: Box::new(move |p| das_teclas.teclas(p)),
            copias_das_macros: Box::new(move |i| copias.macros(i)),
            portas: PortasInstaveis::abrir(pasta.join(portas::ARQUIVO)),
        };
        let mut m = Monitor::novo(barramento(), Rc::new(RelogioReal::novo()), p, guarda, publicar);
        let h = Historico::abrir(pasta.join(historico::ARQUIVO));
        historico::usar(&h);
        m.historico = Some(h);
        m.anotar(&format!("app aberto, versão {}", crate::instalado::versao()));
        laco(m, rx);
    })?;
    Ok(Controle { pedidos, parar, thread })
}

fn laco<B: Barramento, P: FnMut(&Estado)>(mut m: Monitor<B, P>, rx: Receiver<Pedido>) {
    m.passo();
    let mut proximo_passo = m.relogio.agora() + CICLO;
    loop {
        let (antes, espera) = (m.relogio.agora(), m.espera(proximo_passo));
        let recebido = rx.recv_timeout(espera);
        if m.relogio.agora() > antes + espera + FOLGA_DA_SUSPENSAO {
            m.acordou();
        }
        let mut pedido = match recebido {
            Ok(p) => Some(p),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        // Tudo o que já chegou é atendido junto: cliques repetidos viram uma
        // única leitura, e mudanças seguidas, uma única gravação.
        let mut reler = false;
        while let Some(p) = pedido {
            match p {
                Pedido::Reler => reler = true,
                Pedido::Gravar { alvo, operacao, responder } => m.pedir(alvo, operacao, responder),
                Pedido::LerTeclas(perfil, responder) => m.ler_teclas(perfil, responder),
                Pedido::LerCores(padrao, responder) => m.ler_cores(padrao, responder),
                Pedido::LerMacros(responder) => m.ler_macros(responder),
                Pedido::NomearMacro(indice, nome, responder) => responder(m.nomear_macro(indice, &nome)),
                Pedido::LerTudo(para, responder) => m.pedir_copia(para, responder),
                Pedido::CancelarCopia => m.cancelar_copia(),
                Pedido::Encerrar => {
                    m.anotar("app fechado");
                    m.descartar_copia();
                    m.descartar_leitura_das_macros();
                    return m.descartar_gravacoes();
                }
            }
            pedido = rx.try_recv().ok();
        }
        if reler || m.relogio.agora() >= proximo_passo {
            if reler { m.reler() } else { m.passo() }
            proximo_passo = m.relogio.agora() + CICLO;
        }
        m.atender_gravacoes();
        m.continuar_copia();
        m.continuar_macros();
    }
}

#[cfg(test)]
mod testes;
#[cfg(test)]
mod testes_gravacao;
#[cfg(test)]
mod testes_receptor;
#[cfg(test)]
mod testes_portas;
#[cfg(test)]
mod testes_perfil;
#[cfg(test)]
mod testes_copia;
#[cfg(test)]
mod testes_teclas;
#[cfg(test)]
mod testes_sono;
#[cfg(test)]
mod testes_debounce;
#[cfg(test)]
mod testes_cores;
#[cfg(test)]
mod testes_macros;
#[cfg(test)]
mod testes_tecla_macro;
