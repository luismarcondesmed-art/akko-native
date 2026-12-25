//! Leitura e gravação das macros. Contrato em docs/contratos/F17.md.
//!
//! O conteúdo de uma macro pode ser algo digitado pela pessoa: nenhum erro daqui o
//! cita, e `Estado::para_o_log` o deixa de fora.
use super::copia::ler_item;
use super::gravacao::{Alvo, ErroGravacao, Gravacao, Gravacoes, MotivoBloqueio, Onde, Resultado, sem_resposta};
use super::teclas::{FaltaDaCopia, RespostaDasTeclas, recusado};
use super::{ID_SUPORTADO, INTERVALO_BATIMENTO, Monitor, Painel, Situacao};
use crate::barramento::Barramento;
use crate::canal::Erro;
use crate::copia::Item;
use crate::originais::macros::{MacroSalva, NOME_MAX, Pendencia};
use crate::protocolo::leitura::{self, Identificacao};
use crate::protocolo::macros::{self, Forma, Macro, MacroCrua, QUANTAS};
use crate::protocolo::tecla;
use crate::transporte::MacroParada;
use serde::Serialize;
use std::collections::BTreeMap;
use std::sync::atomic::Ordering;

/// Uma macro, de 0 a 15, em cada cópia de segurança; `None` na que não a tem.
pub type BuscaDeMacros = Box<dyn Fn(u8) -> Vec<Option<MacroCrua>>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SituacaoDaMacro {
    Vazia,
    /// Veio só com zeros, em um índice cuja leitura ainda não foi provada.
    NaoSeSabe,
    Editavel,
    /// Bem formada, com algo que o app não cria.
    Preservada,
    /// O app não conseguiria devolvê-la, e por isso não grava por cima.
    Intocavel,
    /// Uma gravação dela começou e não foi conferida.
    Incompleta,
}

/// Tecla que toca uma macro.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Uso {
    /// Como em `Item::nome`: "teclas1", "fnWindows1".
    pub onde: String,
    pub indice: u8,
    pub tipo: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemDeMacro {
    pub situacao: SituacaoDaMacro,
    /// Só em `Editavel`.
    #[serde(rename = "macro")]
    pub conteudo: Option<Macro>,
    /// Usados pelos eventos, de `macros::EVENTOS_MAX`.
    pub bytes: usize,
    pub nome: Option<String>,
    pub usos: Vec<Uso>,
    pub pode_desfazer: bool,
    pub pode_voltar: bool,
}

/// Em páginas já enviadas.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ProgressoDaMacro {
    pub indice: u8,
    pub pagina: usize,
    pub paginas: usize,
}

/// Para a tela. Some quando o painel é relido.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MacrosLidas {
    /// Uma por índice, de 0 a 15.
    pub itens: Vec<ItemDeMacro>,
    /// Falso se algum perfil ou camada Fn não foi lido: não se sabe se há mais usos.
    pub usos_completos: bool,
    pub progresso: Option<ProgressoDaMacro>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PedidoDeMacro {
    /// De 0 a 15.
    pub indice: u8,
    pub acao: AcaoDeMacro,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AcaoDeMacro {
    /// `ciente_do_risco`: a pessoa aceitou perder o que o app não consegue ver.
    Gravar { nova: Macro, ciente_do_risco: bool },
    /// A que não terminou.
    GravarDeNovo,
    /// Com uma gravação que não terminou, é a que havia antes dela.
    Desfazer,
    VoltarAoOriginal,
    Limpar,
}

pub(super) struct DesfazerMacro {
    antes: MacroCrua,
    gravada: MacroCrua,
}

/// Em itens: as 16 macros, os 4 perfis e as 4 camadas Fn.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AndamentoDaLeitura {
    pub feitos: usize,
    pub total: usize,
}

/// Um pedido de `ler_macros` ainda sem resposta. O que já foi lido fica no painel.
pub(super) struct LeituraDasMacros {
    responder: Vec<RespostaDasTeclas>,
    /// Quantas vezes ela já começou, contando a primeira.
    inicios: usize,
}

/// O que `continuar_macros` já leu. Não vai para a tela.
pub(super) struct Parciais {
    lidas: Lidas,
    faltam: std::vec::IntoIter<Item>,
    /// `Gravacoes::mudancas` quando esta leitura começou.
    mudancas: u64,
}

/// Quantas vezes uma leitura pode começar até o app desistir dela.
pub(super) const INICIOS_MAX: usize = 5;

type UsosPorItem = BTreeMap<String, Option<Vec<(u8, Uso)>>>;

/// O que o painel guarda.
#[derive(Clone)]
pub(super) struct Lidas {
    pub(super) itens: Vec<MacroCrua>,
    /// Um por perfil e camada Fn, com o índice da macro; `None` no que não foi lido.
    usos: UsosPorItem,
}

fn itens_com_teclas() -> impl Iterator<Item = Item> {
    Item::todos().into_iter().filter(|i| i.tem_teclas())
}

/// `b` são os bytes de um item com teclas.
fn usos_em(item: Item, b: &[u8]) -> Vec<(u8, Uso)> {
    let teclas = (0u8..).zip(b.as_chunks::<4>().0).filter(|(_, v)| v[0] == tecla::DE_MACRO);
    teclas.map(|(indice, v)| (v[2], Uso { onde: item.nome(), indice, tipo: v[1] })).collect()
}

fn usos_da(usos: &UsosPorItem, indice: u8) -> Vec<Uso> {
    usos.values().flatten().flatten().filter(|(i, _)| *i == indice).map(|(_, u)| u.clone()).collect()
}

fn completos(usos: &UsosPorItem) -> bool {
    usos.values().all(Option::is_some)
}

impl Parciais {
    fn novas(mudancas: u64) -> Self {
        let faltam: Vec<_> = (0..QUANTAS).map(Item::Macro).chain(itens_com_teclas()).collect();
        Self { lidas: Lidas { itens: vec![], usos: UsosPorItem::new() }, faltam: faltam.into_iter(), mudancas }
    }
}

impl Painel {
    /// Uma leitura fora de `ler_macros`. Se ela discorda do que a leitura em curso já
    /// trouxe, algo mudou no meio, e o que já foi lido não vale mais.
    fn anotar_macro(&mut self, indice: u8, m: &MacroCrua) {
        let onde = indice as usize;
        self.macros_parciais.take_if(|p| p.lidas.itens.get(onde).is_some_and(|x| x != m));
        if let Some(l) = &mut self.macros {
            l.itens[onde] = m.clone();
        }
    }

    pub(super) fn anotar_usos(&mut self, item: Item, b: &[u8]) {
        let (nome, usos) = (item.nome(), Some(usos_em(item, b)));
        self.macros_parciais.take_if(|p| p.lidas.usos.get(&nome).is_some_and(|x| x.is_some() && *x != usos));
        if let Some(l) = &mut self.macros {
            l.usos.insert(nome, usos);
        }
    }
}

const NAO_CONFIRMA: &str =
    "O app ainda não sabe se o teclado informa certo esta macro, e não teria como confirmar a gravação";

fn nao_liberada() -> ErroGravacao {
    ErroGravacao::Bloqueada { motivo: MotivoBloqueio::NaoLiberada }
}

fn nao_salvo(mensagem: String) -> ErroGravacao {
    ErroGravacao::OriginalNaoSalvo { mensagem }
}

impl Gravacoes {
    fn exigir_macro_liberada(&self, indice: u8) -> Result<(), ErroGravacao> {
        if self.macros_liberadas.contains(&indice) { Ok(()) } else { Err(nao_liberada()) }
    }

    fn salva(&self, indice: u8) -> Option<MacroSalva> {
        self.originais.macros.original(ID_SUPORTADO, indice)
    }

    /// Se o app pode pôr esta macro no teclado, vinda de onde for.
    fn exigir_gravavel(&self, indice: u8, m: &MacroCrua) -> Result<(), ErroGravacao> {
        match m.forma() {
            Forma::Editavel(_) => Ok(()),
            Forma::Vazia if self.limpar_liberado => Ok(()),
            Forma::Vazia => Err(nao_liberada()),
            Forma::Preservada { .. } if self.salva(indice).is_some_and(|s| s.e_de(indice, m)) => Ok(()),
            _ => Err(recusado("O app não consegue gravar esta macro de novo")),
        }
    }

    /// `Err` se há um arquivo de pendência ilegível: não se sabe de qual macro é.
    pub(super) fn macro_pendente(&self) -> Result<Option<Pendencia>, ErroGravacao> {
        self.originais.macros.pendencia().map(|p| p.cloned()).map_err(nao_salvo)
    }

    /// O nome dado pela pessoa acompanha a macro que o próprio app trocou.
    fn levar_nome(&mut self, indice: u8, antes: &MacroCrua, nova: &MacroCrua) {
        let guardadas = &mut self.originais.macros;
        if let Some(nome) = guardadas.nome(ID_SUPORTADO, indice, antes).map(String::from)
            && nova.forma() != Forma::Vazia
        {
            // Sem o nome a tela mostra "Macro N": não vale desfazer a gravação por isso.
            let _ = guardadas.nomear(ID_SUPORTADO, indice, &nome, nova);
        }
    }

    fn macro_conferida(&mut self, p: Pendencia) {
        // Se o arquivo não puder ser apagado, a próxima leitura confere outra vez.
        let _ = self.originais.macros.trocar_pendencia(None);
        self.levar_nome(p.indice, &p.antes, &p.nova);
        if p.antes != p.nova {
            self.macros.insert(p.indice, DesfazerMacro { antes: p.antes, gravada: p.nova });
        }
    }
}

impl<B: Barramento, P: FnMut(&super::Estado)> Monitor<B, P> {
    /// Lê um item e confirma que o teclado certo continua respondendo. Essa
    /// confirmação também é a que o canal exige antes de uma gravação.
    pub(super) fn ler_conferido(&mut self, onde: impl Into<Onde>, item: Item) -> Result<Vec<u8>, Erro> {
        let onde = onde.into();
        let t = self.transporte(onde)?;
        let b = ler_item(t, item)?;
        let ident = Identificacao::ler(&t.consultar(leitura::CMD_IDENTIFICACAO)?);
        match (ident.bootloader, ident.id) {
            (true, _) => return Err(Erro::ModoDeAtualizacao),
            (_, ID_SUPORTADO) => {}
            (_, 0) => return Err(Erro::SemIdentificacao),
            // Outro teclado no mesmo lugar.
            _ => return Err(Erro::Desconectado),
        }
        if let Onde::Cabo(i) = onde {
            self.cabos[i].verificar_em = self.relogio.agora() + INTERVALO_BATIMENTO;
        }
        if item.conferir(&b).is_err() {
            return Err(Erro::SemTeclas);
        }
        Ok(b)
    }

    /// Nada foi enviado ainda: a falha não é "incerto".
    pub(super) fn falha_ao_ler(&mut self, onde: impl Into<Onde>, e: Erro) -> ErroGravacao {
        self.nada_saiu(onde.into(), e)
    }

    fn ler_usos(&mut self, i: usize) -> Result<UsosPorItem, Erro> {
        let mut usos = UsosPorItem::new();
        for item in itens_com_teclas() {
            let lido = match self.ler_conferido(i, item) {
                Ok(b) => {
                    if let Situacao::Pronto(p) = &mut self.cabos[i].situacao {
                        p.anotar_usos(item, &b);
                    }
                    Some(usos_em(item, &b))
                }
                Err(e) if e.encerra_a_leitura() => return Err(e),
                Err(_) => None,
            };
            usos.insert(item.nome(), lido);
        }
        Ok(usos)
    }

    fn ler_crua(&mut self, i: usize, indice: u8) -> Result<MacroCrua, Erro> {
        self.ler_conferido(i, Item::Macro(indice)).map(|b| MacroCrua::de_leitura(&b))
    }

    /// Lê uma macro e atualiza o que a tela mostra dela.
    pub(super) fn ler_macro(&mut self, i: usize, indice: u8) -> Result<MacroCrua, Erro> {
        let m = self.ler_crua(i, indice)?;
        let outra = self.macros_lidas(i).is_some_and(|l| l.itens[indice as usize] != m);
        if let Situacao::Pronto(p) = &mut self.cabos[i].situacao {
            p.anotar_macro(indice, &m);
        }
        if outra {
            self.gravacoes.macros_trocadas.push(indice);
        }
        Ok(m)
    }

    pub(super) fn macros_lidas(&mut self, i: usize) -> Option<&mut Lidas> {
        match &mut self.cabos[i].situacao {
            Situacao::Pronto(p) => p.macros.as_mut(),
            _ => None,
        }
    }

    /// Começa a ler as 16 macros e quem as usa. Quem lê é `continuar_macros`; o
    /// resultado aparece no estado antes da resposta. Um pedido feito no meio de outro
    /// espera o mesmo resultado.
    pub fn ler_macros(&mut self, responder: RespostaDasTeclas) {
        // Ler não depende de a gravação estar liberada.
        if let Some(motivo) = self.bloqueio_da_conexao() {
            return responder(Err(ErroGravacao::Bloqueada { motivo }));
        }
        let leitura = self.lendo_macros.get_or_insert(LeituraDasMacros { responder: vec![], inicios: 0 });
        leitura.responder.push(responder);
        self.compor_e_publicar();
    }

    /// Falso também enquanto a leitura espera o painel ser relido.
    pub fn lendo_macros(&self) -> bool {
        self.lendo_macros.is_some() && !self.cabos.iter().any(|c| c.pronto() && c.reler)
    }

    pub(super) fn andamento_das_macros(&self) -> Option<AndamentoDaLeitura> {
        self.lendo_macros.as_ref()?;
        let total = QUANTAS as usize + itens_com_teclas().count();
        let parciais = self.painel_em_uso().and_then(|p| p.macros_parciais.as_ref());
        Some(AndamentoDaLeitura { feitos: parciais.map_or(0, |p| total - p.faltam.len()), total })
    }

    /// O app está fechando: ninguém fica sem resposta.
    pub fn descartar_leitura_das_macros(&mut self) {
        self.encerrar_leitura_das_macros(Err(sem_resposta("O app está fechando")));
    }

    fn encerrar_leitura_das_macros(&mut self, resultado: Result<(), ErroGravacao>) {
        let Some(leitura) = self.lendo_macros.take() else { return };
        for c in &mut self.cabos {
            if let Situacao::Pronto(p) = &mut c.situacao {
                p.macros_parciais = None;
            }
        }
        // A tela deixa de mostrar o andamento antes de receber a resposta.
        self.compor_e_publicar();
        for responder in leitura.responder {
            responder(resultado.clone());
        }
    }

    /// Lê mais um item, se houver uma leitura das macros em curso.
    pub fn continuar_macros(&mut self) {
        if self.parar.load(Ordering::Relaxed) {
            return self.descartar_leitura_das_macros();
        }
        // O painel vai ser relido, e o que for lido agora iria embora com ele.
        if !self.lendo_macros() {
            return;
        }
        match self.ler_mais_um() {
            Ok(None) => self.compor_e_publicar(),
            Ok(Some(outras)) => {
                self.encerrar_leitura_das_macros(Ok(()));
                self.descartar_pedidos_das_macros(&outras);
            }
            Err(e) => self.encerrar_leitura_das_macros(Err(e)),
        }
    }

    /// Depois do último item, as macros que não são mais as que a tela mostrava.
    fn ler_mais_um(&mut self) -> Result<Option<Vec<u8>>, ErroGravacao> {
        let saiu = || sem_resposta("O teclado saiu do cabo durante a leitura");
        let i = self.cabo_pronto().map_err(|_| saiu())?;
        let mudancas = self.gravacoes.mudancas;
        let Situacao::Pronto(painel) = &mut self.cabos[i].situacao else { return Err(saiu()) };
        // Uma macro, uma tecla ou o perfil mudou, ou o painel foi relido: juntar o que
        // foi lido antes com o que vem depois misturaria dois estados.
        if painel.macros_parciais.as_ref().is_none_or(|p| p.mudancas != mudancas) {
            painel.macros_parciais = None;
            if let Some(l) = &mut self.lendo_macros {
                if l.inicios >= INICIOS_MAX {
                    return Err(sem_resposta("O teclado mudou várias vezes durante a leitura das macros"));
                }
                l.inicios += 1;
            }
            painel.macros_parciais = Some(Parciais::novas(mudancas));
        }
        let Some(item) = painel.macros_parciais.as_mut().and_then(|p| p.faltam.next()) else { return Err(saiu()) };
        let lido = match self.ler_conferido(i, item) {
            // Sem um perfil ou uma camada ainda dá para mostrar as macros, mas não gravar.
            Err(e) if item.tem_teclas() && !e.encerra_a_leitura() => None,
            r => Some(r.map_err(|e| self.falha_ao_ler(i, e))?),
        };
        let Situacao::Pronto(painel) = &mut self.cabos[i].situacao else { return Err(saiu()) };
        let Some(p) = &mut painel.macros_parciais else { return Err(saiu()) };
        match (item, lido) {
            (Item::Macro(_), Some(b)) => p.lidas.itens.push(MacroCrua::de_leitura(&b)),
            (_, b) => {
                p.lidas.usos.insert(item.nome(), b.map(|b| usos_em(item, &b)));
            }
        }
        if p.faltam.len() > 0 {
            return Ok(None);
        }
        let Some(Parciais { lidas, .. }) = painel.macros_parciais.take() else { return Err(saiu()) };
        let itens = lidas.itens.clone();
        let vistas = painel.macros.replace(lidas).map(|l| l.itens).unwrap_or_default();
        self.revisar_pendencia(&itens);
        Ok(Some((0..QUANTAS).filter(|n| vistas.get(*n as usize) != itens.get(*n as usize)).collect()))
    }

    /// Uma gravação que ficou sem conferir pode ter terminado, ou nem começado.
    fn revisar_pendencia(&mut self, itens: &[MacroCrua]) {
        let g = &mut self.gravacoes;
        let Ok(Some(p)) = g.macro_pendente() else { return };
        let lida = &itens[p.indice as usize];
        let provada = g.macros_provadas.contains(&p.indice);
        // Em um índice não provado, só uma mudança mostra que a leitura é dele.
        if *lida == p.nova && (provada || p.nova != p.antes) {
            g.macro_conferida(p);
        } else if *lida == p.antes && provada {
            let _ = g.originais.macros.trocar_pendencia(None);
        }
    }

    pub(super) fn macros_para_a_tela(&self) -> Option<MacrosLidas> {
        let lidas = self.painel_em_uso()?.macros.as_ref()?;
        let g = &self.gravacoes;
        // Com um arquivo ilegível nada pode ser gravado, nem de volta.
        let (pendente, travado) = match g.macro_pendente() {
            Ok(p) => (p, false),
            Err(_) => (None, true),
        };
        let item = |(n, m): (u8, &MacroCrua)| {
            let desta = pendente.as_ref().filter(|p| p.indice == n);
            let livre = !travado && (pendente.is_none() || desta.is_some()) && g.macros_liberadas.contains(&n);
            let gravavel = |m: &MacroCrua| livre && g.exigir_gravavel(n, m).is_ok();
            let forma = m.forma();
            let situacao = match forma {
                _ if desta.is_some() => SituacaoDaMacro::Incompleta,
                Forma::Vazia if g.macros_provadas.contains(&n) => SituacaoDaMacro::Vazia,
                Forma::Vazia => SituacaoDaMacro::NaoSeSabe,
                Forma::Editavel(_) => SituacaoDaMacro::Editavel,
                Forma::Preservada { .. } => SituacaoDaMacro::Preservada,
                Forma::Intocavel => SituacaoDaMacro::Intocavel,
            };
            let conteudo = match forma {
                Forma::Editavel(m) if desta.is_none() => Some(m),
                _ => None,
            };
            ItemDeMacro {
                situacao,
                conteudo,
                bytes: m.bytes_dos_eventos(),
                nome: g.originais.macros.nome(ID_SUPORTADO, n, m).map(String::from),
                usos: usos_da(&lidas.usos, n),
                pode_desfazer: match desta {
                    Some(p) => gravavel(&p.antes),
                    None => g.macros.get(&n).is_some_and(|d| d.gravada == *m && gravavel(&d.antes)),
                },
                pode_voltar: g.salva(n).is_some_and(|s| {
                    (desta.is_some() || s.conteudo() != m) && gravavel(s.conteudo())
                }),
            }
        };
        Some(MacrosLidas {
            itens: (0u8..).zip(&lidas.itens).map(item).collect(),
            usos_completos: completos(&lidas.usos),
            progresso: self.progresso_da_macro.clone(),
        })
    }

    /// O nome fica no computador. Vale enquanto o teclado tiver a mesma macro.
    pub fn nomear_macro(&mut self, indice: u8, nome: &str) -> Result<(), ErroGravacao> {
        let nome = nome.trim();
        if nome.chars().count() > NOME_MAX || nome.chars().any(char::is_control) {
            return Err(recusado(format!("O nome pode ter até {NOME_MAX} letras")));
        }
        let lidas = self.painel_em_uso().and_then(|p| p.macros.as_ref());
        let lida = lidas.and_then(|l| l.itens.get(indice as usize)).filter(|m| !matches!(m.forma(), Forma::Vazia | Forma::Intocavel));
        // Uma intocável pode ser só memória que não é macro, e o arquivo dos nomes não abre com ela.
        let lida = lida.cloned().ok_or_else(|| recusado("Não há macro para receber o nome"))?;
        let feito = self.gravacoes.originais.macros.nomear(ID_SUPORTADO, indice, nome, &lida);
        self.compor_e_publicar();
        feito.map_err(nao_salvo)
    }

    pub(super) fn gravar_macro(&mut self, pedido: &PedidoDeMacro) -> Resultado {
        let i = self.cabo_para_gravar(Alvo::Macro)?;
        let n = pedido.indice;
        if n >= QUANTAS {
            return Err(recusado(format!("Não existe a macro {}", u16::from(n) + 1)));
        }
        let pedida = match &pedido.acao {
            AcaoDeMacro::Gravar { nova, .. } => Some(macros::montar(nova).map_err(recusado)?),
            AcaoDeMacro::Limpar => Some(MacroCrua::vazia()),
            _ => None,
        };
        self.gravacoes.exigir_macro_liberada(n)?;
        let pendente = self.gravacoes.macro_pendente()?;
        match (&pendente, &pedido.acao) {
            (Some(p), acao) if p.indice != n || matches!(acao, AcaoDeMacro::Gravar { .. } | AcaoDeMacro::Limpar) => {
                return Err(ErroGravacao::MacroPendente { indice: p.indice });
            }
            (None, AcaoDeMacro::GravarDeNovo) => return Err(ErroGravacao::SemVolta),
            _ => {}
        }
        if let Some(m) = &pedida {
            self.gravacoes.exigir_gravavel(n, m)?;
        }

        // Antes de falar com o teclado: a pasta pode estar na nuvem e demorar.
        let copias = (self.gravacoes.copias_das_macros)(n);

        self.conferir_teclado(i)?;
        let vista = self.macros_lidas(i).map(|l| l.itens[n as usize].clone());
        let usos = self.ler_usos(i).map_err(|e| self.falha_ao_ler(i, e))?;
        if let Some(l) = self.macros_lidas(i) {
            l.usos = usos.clone();
        }
        if !completos(&usos) {
            return Err(sem_resposta("Nem todas as teclas puderam ser lidas, e uma delas pode usar esta macro"));
        }
        let em_uso = usos_da(&usos, n);
        if !em_uso.is_empty() {
            return Err(ErroGravacao::MacroEmUso { usos: em_uso });
        }
        let antes = self.ler_macro(i, n).map_err(|e| self.falha_ao_ler(i, e))?;
        if vista.as_ref() != Some(&antes) {
            return Err(ErroGravacao::MudouNoTeclado);
        }

        let provada = self.gravacoes.macros_provadas.contains(&n);
        let nova = match (&pedido.acao, pedida, &pendente) {
            (_, Some(m), _) => m,
            (AcaoDeMacro::GravarDeNovo, _, Some(p)) => p.nova.clone(),
            (AcaoDeMacro::Desfazer, _, Some(p)) => p.antes.clone(),
            (AcaoDeMacro::Desfazer, ..) => {
                let d = self.gravacoes.macros.get(&n).ok_or(ErroGravacao::SemVolta)?;
                if d.gravada != antes {
                    return Err(ErroGravacao::MudouNoTeclado);
                }
                d.antes.clone()
            }
            _ => self.gravacoes.salva(n).ok_or(ErroGravacao::SemVolta)?.conteudo().clone(),
        };
        if nova == antes {
            if !provada {
                return Err(recusado(NAO_CONFIRMA));
            }
            if pendente.is_some() {
                self.gravacoes.originais.macros.trocar_pendencia(None).map_err(nao_salvo)?;
            }
            return Ok(Gravacao { gravou: false });
        }
        self.gravacoes.exigir_gravavel(n, &nova)?;
        if pendente.is_none() && antes.forma() == Forma::Intocavel {
            return Err(recusado("O app não conseguiria devolver a macro que está no teclado, e por isso não grava por cima"));
        }
        if let AcaoDeMacro::Gravar { ciente_do_risco: false, .. } | AcaoDeMacro::Limpar = pedido.acao
            && !provada
        {
            return Err(recusado("O app não consegue saber se já existe uma macro aqui"));
        }
        self.exigir_copia(&copias, n, &antes, pendente.as_ref())?;

        // O que havia antes da primeira tentativa, e não o que ela deixou pela metade.
        let anterior = pendente.as_ref().map_or(&antes, |p| &p.antes).clone();
        let guardadas = &mut self.gravacoes.originais.macros;
        guardadas.guardar_original(ID_SUPORTADO, n, &anterior).map_err(nao_salvo)?;
        let nova_pendencia = Pendencia { id: ID_SUPORTADO, indice: n, antes: anterior, nova: nova.clone() };
        guardadas.trocar_pendencia(Some(nova_pendencia.clone())).map_err(nao_salvo)?;
        if let Err(e) = self.conferir_teclado(i).and_then(|_| self.enviar_macro(i, n, &nova)) {
            if !matches!(e, ErroGravacao::Incerto { .. }) {
                // Nada saiu. Se o disco falhar, a próxima leitura confere.
                let _ = self.gravacoes.originais.macros.trocar_pendencia(pendente);
            }
            return Err(e);
        }
        self.conferir_macro(i, nova_pendencia)
    }

    /// Alguma cópia precisa trazer a macro como está agora ou como era antes de o app
    /// a gravar. Se o app não sabe devolver a de agora, só a primeira opção serve.
    fn exigir_copia(
        &self,
        copias: &[Option<MacroCrua>],
        n: u8,
        antes: &MacroCrua,
        pendente: Option<&Pendencia>,
    ) -> Result<(), ErroGravacao> {
        let salva = self.gravacoes.salva(n);
        let volta = !matches!(antes.forma(), Forma::Preservada { .. }) || salva.as_ref().is_none_or(|s| s.e_de(n, antes));
        let serve = |c: &MacroCrua| {
            c == antes
                || salva.as_ref().is_some_and(|s| s.e_de(n, c)) && (volta || pendente.is_some())
                || pendente.is_some_and(|p| p.antes == *c)
        };
        if copias.iter().flatten().any(serve) {
            return Ok(());
        }
        let motivo = match copias.iter().flatten().count() {
            _ if copias.is_empty() => FaltaDaCopia::Nenhuma,
            0 => FaltaDaCopia::Incompleta,
            _ => FaltaDaCopia::Antiga,
        };
        Err(ErroGravacao::SemCopia { motivo, perfil: None })
    }

    /// Só devolve `Incerto` se alguma página saiu.
    fn enviar_macro(&mut self, i: usize, indice: u8, nova: &MacroCrua) -> Result<(), ErroGravacao> {
        let salva = self.gravacoes.salva(indice);
        let paginas = nova.quadros(indice).map_or(0, |q| q.len());
        let mut t = self.cabos[i].transporte.take().ok_or_else(|| sem_resposta(Erro::Desconectado))?;
        let mostrar = |m: &mut Self, pagina| {
            m.progresso_da_macro = Some(ProgressoDaMacro { indice, pagina, paginas });
            m.compor_e_publicar();
        };
        mostrar(self, 0);
        let enviado = t.gravar_macro(indice, nova, salva.as_ref(), |pagina| mostrar(self, pagina));
        self.cabos[i].transporte = Some(t);
        self.progresso_da_macro = None;
        if !matches!(enviado, Err(MacroParada::NadaSaiu(_))) {
            self.gravacoes.gravou_agora(Alvo::Macro, self.relogio.agora());
            self.gravacoes.macros.remove(&indice);
        }
        enviado.map_err(|p| match p {
            MacroParada::NadaSaiu(e @ Erro::ComandoBloqueado(_)) => recusado(e.to_string()),
            MacroParada::NadaSaiu(e) => sem_resposta(e),
            MacroParada::NoMeio(e) => self.ficou_incerto(i, e),
        })
    }

    /// Só vale se a macro veio como foi pedida e nenhuma outra mudou. Senão, a
    /// pendência continua no disco.
    fn conferir_macro(&mut self, i: usize, p: Pendencia) -> Resultado {
        let vistas = self.macros_lidas(i).map(|l| l.itens.clone()).unwrap_or_default();
        let pedidos = Item::Macro(p.indice).paginas();
        let lida = match self.cabos[i].transporte.as_mut() {
            Some(t) => t.reler_paginas_apos_gravar(&pedidos, |b| MacroCrua::de_leitura(b) != p.nova),
            None => Err(Erro::Desconectado),
        };
        let lida = lida.map(|b| MacroCrua::de_leitura(&b)).map_err(|e| self.ficou_incerto(i, e))?;
        if let Some(l) = self.macros_lidas(i) {
            l.itens[p.indice as usize] = lida.clone();
        }
        let mut outras = vec![];
        for n in (0..QUANTAS).filter(|n| *n != p.indice) {
            let m = self.ler_macro(i, n).map_err(|e| self.ficou_incerto(i, e))?;
            if vistas.get(n as usize) != Some(&m) {
                outras.push((n + 1).to_string());
            }
        }
        let falha = match () {
            _ if lida != p.nova => "O teclado não devolveu a macro que foi gravada".to_string(),
            _ if !outras.is_empty() => format!("Outra macro mudou junto: {}", outras.join(", ")),
            _ => {
                self.gravacoes.macro_conferida(p);
                return Ok(Gravacao { gravou: true });
            }
        };
        Err(ErroGravacao::Incerto { cabo_saiu: false, causa: None, mensagem: falha })
    }
}
