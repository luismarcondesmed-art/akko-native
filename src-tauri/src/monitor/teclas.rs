//! Leitura das teclas de um perfil e troca da função de uma delas.
//! Contratos em docs/contratos/F12.md e, para as teclas que tocam uma macro, F18.md.
use super::gravacao::{Alvo, ErroGravacao, Gravacao, Gravacoes, Lido, MotivoBloqueio, Onde, Resultado, sem_resposta};
use super::{ID_SUPORTADO, Monitor};
use crate::barramento::Barramento;
use crate::canal::Erro;
use crate::copia::Item;
use crate::protocolo::leitura;
use crate::protocolo::macros::{Forma, MacroCrua};
use crate::protocolo::perfil;
use crate::protocolo::tecla::{self, Matriz, VALORES_POR_PAGINA, Valor};
use crate::transporte::Releitura;
use serde::Serialize;
use std::collections::BTreeMap;

/// As teclas de um perfil, de 0 a 3, em cada cópia de segurança; `None` na que
/// não as tem.
pub type BuscaDeCopias = Box<dyn Fn(u8) -> Vec<Option<Matriz>>>;
pub type RespostaDasTeclas = Box<dyn FnOnce(Result<(), ErroGravacao>) + Send>;

/// Para a tela. Some quando o painel é relido.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TeclasLidas {
    /// De 1 a 4.
    pub perfil: u8,
    /// Uma por índice da matriz, com ou sem tecla.
    pub valores: Vec<String>,
    /// Índices.
    pub pode_desfazer: Vec<u8>,
    /// Função que cada tecla já gravada pelo app tinha antes da primeira vez.
    pub originais: BTreeMap<u8, String>,
    /// Índices em que o app consegue gravar o original, e ele não é o atual.
    pub pode_voltar: Vec<u8>,
}

/// O que veio no lugar do pedido.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct TeclaLida {
    pub valor: String,
    /// Índices de outras teclas que mudaram junto.
    pub outras: Vec<u8>,
    /// A macro que a tecla toca não é mais a que foi conferida antes de gravar.
    #[serde(rename = "macroMudou")]
    pub macro_mudou: bool,
}

/// Por que nenhuma cópia permite a gravação.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FaltaDaCopia {
    Nenhuma,
    /// Há cópias, mas sem as teclas deste perfil.
    Incompleta,
    /// As teclas mudaram depois da cópia, e não foi pelo app.
    Antiga,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PedidoDeTecla {
    /// De 1 a 4.
    pub perfil: u8,
    pub indice: u8,
    pub acao: AcaoDeTecla,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AcaoDeTecla {
    /// Como "00002900".
    Mudar(String),
    Desfazer,
    /// Função de fábrica.
    Restaurar,
    VoltarAoOriginal,
}

pub(super) struct DesfazerTecla {
    antes: Valor,
    /// O que havia na macro que a tecla tocava: o valor só diz qual.
    macro_antes: Option<MacroCrua>,
    gravado: Valor,
}

/// Por perfil, de 0 a 3, e índice.
pub(super) type Desfeitas = BTreeMap<(u8, u8), DesfazerTecla>;

pub(super) fn recusado(motivo: impl Into<String>) -> ErroGravacao {
    ErroGravacao::Recusado { motivo: motivo.into() }
}

/// Com o que a macro de uma tecla precisa ser igual.
enum Esperada {
    DaTela,
    /// A de quando a tecla foi trocada, se o app a guardou.
    Guardada(Option<MacroCrua>),
}

fn numero_do_perfil(numero: u8) -> Result<u8, ErroGravacao> {
    let p = numero.checked_sub(1).filter(|p| *p < perfil::QUANTOS);
    p.ok_or_else(|| recusado(format!("Não existe o perfil {numero}")))
}

/// A cópia vale se guarda cada tecla como está agora ou como estava antes de o app
/// mudar. A que vai ser trocada, se tem uma função que o app não sabe gravar
/// (`sabe_gravar`), precisa estar como agora: a cópia seria o único lugar onde ela
/// continua.
fn copia_serve(copia: &Matriz, atual: &Matriz, originais: &BTreeMap<u8, Valor>, trocada: u8, sabe_gravar: bool) -> bool {
    (0u8..).zip(copia.iter().zip(atual)).all(|(i, (c, a))| {
        c == a || originais.get(&i) == Some(c) && (i != trocada || sabe_gravar)
    })
}

impl Gravacoes {
    fn sabe_gravar(&self, v: &Valor) -> bool {
        let v = tecla::normal(v);
        tecla::conhecida(&v) || self.combinacoes && tecla::combinacao(&v) || self.toca_macro_liberada(&v)
    }

    fn toca_macro_liberada(&self, v: &Valor) -> bool {
        tecla::de_macro(v).is_some_and(|(tipo, m)| self.tipos_de_macro.contains(&tipo) && self.macros_liberadas.contains(&m))
    }

    /// Vale também para desfazer e para voltar ao original.
    fn exigir_liberada(&self, v: &Valor) -> Result<(), ErroGravacao> {
        if tecla::combinacao(v) && !self.combinacoes || tecla::de_macro(v).is_some() && !self.toca_macro_liberada(v) {
            return Err(ErroGravacao::Bloqueada { motivo: MotivoBloqueio::NaoLiberada });
        }
        Ok(())
    }
}

impl<B: Barramento, P: FnMut(&super::Estado)> Monitor<B, P> {
    /// `numero` vai de 1 a 4. O resultado aparece no estado antes da resposta.
    pub fn ler_teclas(&mut self, numero: u8, responder: RespostaDasTeclas) {
        let lido = self.ler_teclas_do(numero);
        self.compor_e_publicar();
        responder(lido);
    }

    fn ler_teclas_do(&mut self, numero: u8) -> Result<(), ErroGravacao> {
        let p = numero_do_perfil(numero)?;
        // Pelo cabo, ler não depende de a gravação estar liberada.
        let i = match self.bloqueio_da_conexao() {
            None => Onde::Cabo(self.cabo_pronto()?),
            Some(MotivoBloqueio::SoPeloCabo) => self.onde_gravar(Alvo::Tecla)?,
            Some(motivo) => return Err(ErroGravacao::Bloqueada { motivo }),
        };
        self.ler_matriz_antes(i, p).map(|_| ())
    }

    pub(super) fn teclas_para_a_tela(&self) -> Option<TeclasLidas> {
        let painel = self.painel_em_uso()?;
        let (p, m) = painel.teclas.as_ref()?;
        let desfeitas = &self.gravacoes.teclas;
        let originais = self.gravacoes.originais.teclas(ID_SUPORTADO, *p);
        let sem_pendencia = matches!(self.gravacoes.macro_pendente(), Ok(None));
        // Uma tecla de macro só volta se a macro ainda é a mesma. Sem as macros na tela,
        // quem confere é a gravação.
        let gravavel = |v: &Valor, guardada: Option<&MacroCrua>| {
            let mesma = |(_, n): (u8, u8)| {
                let atual = painel.macros.as_ref().map(|l| &l.itens[n as usize]);
                sem_pendencia && guardada.is_some() && (atual.is_none() || atual == guardada)
            };
            self.gravacoes.sabe_gravar(v) && tecla::de_macro(v).is_none_or(mesma)
        };
        let da_original = |i: u8| self.gravacoes.originais.macro_da_tecla(ID_SUPORTADO, *p, i);
        Some(TeclasLidas {
            perfil: p + 1,
            valores: m.iter().map(tecla::escrever).collect(),
            pode_desfazer: desfeitas
                .iter()
                .filter(|((dp, i), d)| dp == p && m[*i as usize] == d.gravado && gravavel(&d.antes, d.macro_antes.as_ref()))
                .map(|((_, i), _)| *i)
                .collect(),
            pode_voltar: originais
                .iter()
                .filter(|(i, v)| gravavel(v, da_original(**i).as_ref()) && tecla::normal(v) != tecla::normal(&m[**i as usize]))
                .map(|(i, _)| *i)
                .collect(),
            originais: originais.iter().map(|(i, v)| (*i, tecla::escrever(v))).collect(),
        })
    }

    /// Lê as 128 posições.
    fn ler_matriz(&mut self, i: Onde, p: u8) -> Result<Matriz, Erro> {
        let item = Item::Teclas { perfil: p };
        let b = self.ler_conferido(i, item)?;
        let m = tecla::matriz(&b).ok_or(Erro::SemTeclas)?;
        if let Some(painel) = self.painel(i) {
            painel.teclas = Some((p, m));
            painel.anotar_usos(item, &b);
        }
        Ok(m)
    }

    /// Nada foi enviado ainda: a falha não é "incerto".
    fn ler_matriz_antes(&mut self, i: Onde, p: u8) -> Result<Matriz, ErroGravacao> {
        self.ler_matriz(i, p).map_err(|e| self.falha_ao_ler(i, e))
    }

    /// O site só grava no perfil ativo, e gravar em outro nunca foi testado.
    fn exigir_perfil_ativo(&mut self, i: Onde, p: u8) -> Result<(), ErroGravacao> {
        let lido = self.consultar_para_gravar(i, leitura::CMD_PERFIL)?[1];
        if self.gravacoes.perfil != Some(lido.saturating_add(1)) {
            // Mudou sem que o app soubesse, ou a resposta era vazia.
            self.marcar_releitura(i);
            return Err(sem_resposta("O perfil ativo mudou ou não foi confirmado. Tente de novo"));
        }
        if lido != p { Err(ErroGravacao::PerfilInativo { ativo: lido + 1 }) } else { Ok(()) }
    }

    fn exigir_sem_pendencia(&self) -> Result<(), ErroGravacao> {
        match self.gravacoes.macro_pendente()? {
            Some(p) => Err(ErroGravacao::MacroPendente { indice: p.indice }),
            None => Ok(()),
        }
    }

    /// Lê outra vez a macro que uma tecla vai tocar e confirma que ela existe, tem fim,
    /// não deixa nada apertado e é a esperada.
    fn conferir_macro_da_tecla(&mut self, i: usize, n: u8, esperada: Esperada) -> Result<MacroCrua, ErroGravacao> {
        let vista = self.macros_lidas(i).map(|l| l.itens[n as usize].clone());
        let lida = self.ler_macro(i, n).map_err(|e| self.falha_ao_ler(i, e))?;
        match esperada {
            Esperada::DaTela if vista.as_ref() != Some(&lida) => return Err(ErroGravacao::MudouNoTeclado),
            Esperada::Guardada(m) if m.as_ref() != Some(&lida) => {
                return Err(recusado("A macro que estava nesta tecla mudou"));
            }
            _ => {}
        }
        let serve = matches!(lida.forma(), Forma::Editavel(_) | Forma::Preservada { solta: true });
        if !serve || !self.gravacoes.macros_provadas.contains(&n) {
            return Err(recusado("O app não consegue confirmar que esta macro pode ser usada em uma tecla"));
        }
        Ok(lida)
    }

    /// Pelo receptor não há como saber.
    fn trocas_avisadas(&mut self, onde: Onde) -> usize {
        let Onde::Cabo(i) = onde else { return 0 };
        self.cabos[i].transporte.as_mut().map_or(0, |t| t.trocas_avisadas())
    }

    pub(super) fn gravar_tecla(&mut self, pedido: &PedidoDeTecla) -> Resultado {
        let i = self.onde_gravar(Alvo::Tecla)?;
        let (p, indice) = (numero_do_perfil(pedido.perfil)?, pedido.indice);
        let onde = indice as usize;
        let fabrica = tecla::fabrica(indice).ok_or_else(|| recusado(format!("Não há tecla na posição {indice}")))?;
        let pedida = match &pedido.acao {
            AcaoDeTecla::Mudar(texto) => {
                Some(tecla::ler(texto).ok_or_else(|| recusado(format!("Função desconhecida: {texto}")))?)
            }
            AcaoDeTecla::Restaurar => Some(fabrica),
            _ => None,
        };
        if let Some(v) = &pedida {
            self.gravacoes.exigir_liberada(v)?;
            if tecla::de_macro(v).is_some() {
                self.exigir_sem_pendencia()?;
            }
        }

        // Antes de falar com o teclado: a pasta pode estar na nuvem e demorar, e o
        // que for lido dele precisa ser recente na hora de gravar.
        let copias = (self.gravacoes.copias)(p);

        let trocas = self.trocas_avisadas(i);
        self.exigir_perfil_ativo(i, p)?;
        // O que está na tela: não grava por cima de algo que a pessoa não viu.
        let vistas = self.painel_em_uso().and_then(|painel| painel.teclas);
        let antes = self.ler_matriz_antes(i, p)?;
        if vistas != Some((p, antes)) {
            return Err(ErroGravacao::MudouNoTeclado);
        }
        let originais = self.gravacoes.originais.teclas(ID_SUPORTADO, p);
        let novo = tecla::normal(&match (&pedido.acao, pedida) {
            (_, Some(v)) => v,
            (AcaoDeTecla::Desfazer, _) => {
                let d = self.gravacoes.teclas.get(&(p, indice)).ok_or(ErroGravacao::SemVolta)?;
                if d.gravado != antes[onde] {
                    return Err(ErroGravacao::MudouNoTeclado);
                }
                d.antes
            }
            _ => *originais.get(&indice).ok_or(ErroGravacao::SemVolta)?,
        });
        if novo == tecla::normal(&antes[onde]) {
            return Ok(Gravacao { gravou: false });
        }
        self.gravacoes.exigir_liberada(&novo)?;
        let quadro = tecla::quadro(p, indice, &novo).ok_or_else(|| {
            recusado(format!("O app não grava a função {} nesta tecla", tecla::escrever(&novo)))
        })?;
        let mut depois = antes;
        depois[onde] = novo;
        if !tecla::tem_fn(&depois) {
            return Err(recusado("O perfil ficaria sem nenhuma tecla Fn"));
        }
        let toca = tecla::de_macro(&novo).map(|(_, n)| n);
        let tocava = tecla::de_macro(&antes[onde]).map(|(_, n)| n);
        let cabo = match i {
            Onde::Cabo(i) => Some(i),
            Onde::Receptor(_) => None,
        };
        let so_pelo_cabo = ErroGravacao::Bloqueada { motivo: MotivoBloqueio::SoPeloCabo };
        let conferida = match toca {
            Some(n) => {
                // As macros não são lidas pelo receptor.
                let i = cabo.ok_or(so_pelo_cabo.clone())?;
                self.exigir_sem_pendencia()?;
                let esperada = match &pedido.acao {
                    AcaoDeTecla::Desfazer => {
                        Esperada::Guardada(self.gravacoes.teclas.get(&(p, indice)).and_then(|d| d.macro_antes.clone()))
                    }
                    AcaoDeTecla::VoltarAoOriginal => {
                        Esperada::Guardada(self.gravacoes.originais.macro_da_tecla(ID_SUPORTADO, p, indice))
                    }
                    _ => Esperada::DaTela,
                };
                Some(self.conferir_macro_da_tecla(i, n, esperada)?)
            }
            None => None,
        };
        // O valor só diz qual macro a tecla tocava. Para poder voltar, guarda-se também
        // o que há nela.
        let macro_antes = match tocava {
            Some(n) if toca == Some(n) => conferida.clone(),
            Some(n) => {
                let i = cabo.ok_or(so_pelo_cabo)?;
                Some(self.ler_macro(i, n).map_err(|e| self.falha_ao_ler(i, e))?)
            }
            None => None,
        };
        let sabe_gravar = self.gravacoes.sabe_gravar(&antes[onde]);
        if !copias.iter().flatten().any(|c| copia_serve(c, &antes, &originais, indice, sabe_gravar)) {
            let motivo = match copias.iter().flatten().count() {
                _ if copias.is_empty() => FaltaDaCopia::Nenhuma,
                0 => FaltaDaCopia::Incompleta,
                _ => FaltaDaCopia::Antiga,
            };
            return Err(ErroGravacao::SemCopia { motivo, perfil: Some(p + 1) });
        }
        // Fn pode ter trocado o perfil enquanto as teclas eram lidas.
        self.exigir_perfil_ativo(i, p)?;
        if self.trocas_avisadas(i) != trocas {
            self.marcar_releitura(i);
            return Err(sem_resposta("O perfil ativo mudou durante a leitura. Tente de novo"));
        }
        self.conferir_teclado(i)?;
        self.gravacoes
            .originais
            .guardar_tecla(ID_SUPORTADO, p, indice, &antes[onde], macro_antes.as_ref())
            .map_err(|mensagem| ErroGravacao::OriginalNaoSalvo { mensagem })?;

        let desfazer = self.gravacoes.teclas.remove(&(p, indice));
        let pagina = Item::Teclas { perfil: p }.paginas()[onde / VALORES_POR_PAGINA];
        let byte = onde % VALORES_POR_PAGINA * 4;
        let enviado = self.gravar_e_reler(i, Alvo::Tecla, &quadro, Releitura::Pagina(pagina), |q| q[byte..byte + 4] == antes[onde]);
        if let Err(e) = enviado {
            if !e.incerto() {
                // Não chegou a sair.
                self.gravacoes.teclas.extend(desfazer.map(|d| ((p, indice), d)));
            }
            return Err(e);
        }
        let lida = self.ler_matriz(i, p).map_err(|e| self.ficou_incerto(i, e))?;

        let certa = tecla::normal(&lida[onde]) == novo;
        if certa {
            let desfazer = DesfazerTecla { antes: antes[onde], macro_antes, gravado: lida[onde] };
            self.gravacoes.teclas.insert((p, indice), desfazer);
        }
        let macro_mudou = match toca.zip(cabo) {
            Some((n, i)) => Some(self.ler_macro(i, n).map_err(|e| self.ficou_incerto(i, e))?) != conferida,
            None => false,
        };
        let outras: Vec<u8> = (0u8..)
            .zip(antes.iter().zip(&lida))
            .filter(|(j, (a, l))| *j != indice && a != l)
            .map(|(j, _)| j)
            .collect();
        if certa && outras.is_empty() && !macro_mudou {
            return Ok(Gravacao { gravou: true });
        }
        let lido = Lido::Tecla(TeclaLida { valor: tecla::escrever(&lida[onde]), outras, macro_mudou });
        Err(ErroGravacao::NaoConferiu { lido })
    }
}
