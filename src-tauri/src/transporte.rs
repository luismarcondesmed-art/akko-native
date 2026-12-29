//! Troca de um pedido por sua resposta, pelo cabo ou pelo receptor, com os
//! tempos de docs/PROTOCOLO.md (seção 3).
use crate::canal::{Canal, Erro, Evento};
use crate::permitidos::modelo_certo;
use crate::protocolo::leitura::{
    CMD_DEBOUNCE, CMD_IDENTIFICACAO, CMD_LUZ_LATERAL, CMD_LUZ_PRINCIPAL, CMD_SONO, CMD_VERSAO_RADIO,
};
use crate::originais::macros::MacroSalva;
use crate::protocolo::cores::{self, Cores};
use crate::protocolo::macros::{self, MacroCrua};
use crate::protocolo::quadro::{Checksum, Quadro, montar};
use crate::protocolo::receptor::{ALVO_TECLADO, CMD_BUSCAR_RESPOSTA, CMD_SELECIONAR, CMD_STATUS, StatusReceptor};
use crate::relogio::Relogio;
use std::rc::Rc;
use std::time::Duration;

const PAUSA: Duration = Duration::from_millis(10);
const PAUSA_RADIO: Duration = Duration::from_millis(100);
const ENTRE_TENTATIVAS_RADIO: Duration = Duration::from_millis(500);
const CONSULTAS_DE_STATUS: usize = 5;
const TENTATIVAS: usize = 3;
const PAUSA_APOS_GRAVAR: Duration = Duration::from_millis(100);
/// Novas leituras enquanto o teclado ainda devolve o valor antigo.
const ESPERAS_PELO_VALOR_NOVO: [Duration; 2] = [Duration::from_millis(200), Duration::from_millis(400)];
/// Primeiro byte do aviso de gravação na memória; o segundo é 1 no início e 0
/// no fim.
const EVENTO_MEMORIA: u8 = 0x0F;
/// Primeiro byte do aviso de troca de perfil; o segundo é o perfil, de 0 a 3.
pub const EVENTO_PERFIL: u8 = 0x01;
/// Valor do firmware de outro teclado; o site não espera nada além do envio.
const ENTRE_PAGINAS: Duration = Duration::from_millis(30);
const ENTRE_AVISOS: Duration = Duration::from_millis(20);
const AVISOS_ESPERADOS: usize = 50;
/// Pelo receptor, pausa depois de gravar. No teste de 2026-12-24 nenhum aviso de fim chegou.
const ESPERA_PELO_FIM_NO_RADIO: Duration = Duration::from_millis(250);
/// Com a pausa curta, a releitura tem mais tempo que pelo cabo. Só ela se repete.
const ESPERAS_PELO_VALOR_NOVO_NO_RADIO: [Duration; 3] =
    [Duration::from_millis(200), Duration::from_millis(400), Duration::from_millis(800)];
const LEITURAS_POR_PAGINA: usize = 8;

/// Consultado antes de cada envio. Verdadeiro manda abandonar a leitura.
pub type Interromper = Rc<dyn Fn() -> bool>;

fn enviar(canal: &dyn Canal, interromper: &Interromper, q: &Quadro) -> Result<(), Erro> {
    if interromper() { Err(Erro::Interrompido) } else { canal.enviar(q) }
}

pub trait Transporte {
    /// Envia uma leitura e devolve a resposta, já com o eco conferido.
    /// Só serve para comandos que repetem o código na resposta.
    fn consultar(&mut self, comando: u8) -> Result<Quadro, Erro>;
    /// Lê uma página, cuja resposta não repete o comando. `pedido` é o quadro inteiro.
    fn ler_pagina(&mut self, pedido: &Quadro) -> Result<Quadro, Erro>;
}

/// Como ler de volta o que foi gravado.
pub enum Releitura {
    Consulta(u8),
    Pagina(Quadro),
}

impl Releitura {
    fn ler(&self, t: &mut dyn Transporte) -> Result<Quadro, Erro> {
        match self {
            Self::Consulta(comando) => t.consultar(*comando),
            Self::Pagina(pedido) => t.ler_pagina(pedido),
        }
    }
}

fn conferir_eco(comando: u8, r: Quadro) -> Result<Quadro, Erro> {
    if r[0] != comando {
        return Err(Erro::EcoInesperado { pedido: comando, recebido: r[0] });
    }
    // Nas luzes o pedido devolvido sem resposta passaria por "desligada" e
    // confirmaria uma gravação que ninguém conferiu. No sono, seriam quatro zeros, e
    // o profundo nunca é zero, nem o debounce. Em outros comandos (80, 84, 89) a resposta certa pode
    // ser igual ao pedido.
    if let CMD_LUZ_PRINCIPAL | CMD_LUZ_LATERAL | CMD_SONO | CMD_DEBOUNCE = comando
        && r == montar(comando, &[], Checksum::Bit7)
    {
        return Err(Erro::SoEco(comando));
    }
    Ok(r)
}

/// As páginas de um padrão, se o canal as aceitar.
fn cores_preparadas(canal: &dyn Canal, padrao: u8, c: &Cores) -> Result<Vec<Quadro>, EnvioParado> {
    let paginas = cores::quadros(padrao, c).filter(|_| canal.preparar_cores(padrao, c));
    paginas.ok_or(EnvioParado::NadaSaiu(Erro::ComandoBloqueado(cores::CMD_GRAVAR)))
}

/// Gravação de uma macro que não terminou.
#[derive(Debug)]
pub enum MacroParada {
    NadaSaiu(Erro),
    /// Pelo menos uma página foi enviada: não se sabe o que ficou no teclado.
    NoMeio(Erro),
}

pub struct Cabo {
    canal: Box<dyn Canal>,
    relogio: Rc<dyn Relogio>,
    interromper: Interromper,
    /// Recebidos desde a última gravação.
    avisos: Vec<Evento>,
    /// Perfil do último aviso de troca que ninguém atendeu ainda.
    perfil_avisado: Option<u8>,
    /// Quantos avisos de troca de perfil já chegaram, atendidos ou não.
    trocas_avisadas: usize,
    /// Última resposta a um comando com eco.
    ultimo_eco: Option<Quadro>,
    /// Última resposta aceita por `ler_pagina`.
    ultima_pagina: Option<Quadro>,
}

impl Cabo {
    pub fn novo(canal: Box<dyn Canal>, relogio: Rc<dyn Relogio>, interromper: Interromper) -> Self {
        Self {
            canal,
            relogio,
            interromper,
            avisos: vec![],
            perfil_avisado: None,
            trocas_avisadas: 0,
            ultimo_eco: None,
            ultima_pagina: None,
        }
    }

    fn trocar(&self, q: &Quadro) -> Result<Quadro, Erro> {
        self.relogio.esperar(PAUSA);
        enviar(&*self.canal, &self.interromper, q)?;
        self.relogio.esperar(PAUSA);
        self.canal.ler()
    }

    /// Único lugar que esvazia o canal de avisos, para que nenhuma troca de
    /// perfil se perca quando os outros avisos são descartados.
    fn receber(&mut self) -> Vec<Evento> {
        let novos = self.canal.eventos();
        if let Some(e) = novos.iter().rfind(|e| e[0] == EVENTO_PERFIL) {
            self.perfil_avisado = Some(e[1]);
        }
        self.trocas_avisadas += novos.iter().filter(|e| e[0] == EVENTO_PERFIL).count();
        novos
    }

    /// Índice do último aviso de troca de perfil ainda não atendido, como veio do
    /// teclado. Não envia nada a ele.
    pub fn perfil_avisado(&mut self) -> Option<u8> {
        self.receber();
        self.perfil_avisado
    }

    /// Se este número mudou entre duas leituras, o perfil também pode ter mudado,
    /// mesmo que já tenha voltado. Não envia nada ao teclado.
    pub fn trocas_avisadas(&mut self) -> usize {
        self.receber();
        self.trocas_avisadas
    }

    /// Dá por atendidos os avisos de troca de perfil que chegaram até aqui.
    pub fn atender_aviso_de_perfil(&mut self) {
        self.receber();
        self.perfil_avisado = None;
    }

    /// Avisos que o teclado mandou desde a última gravação.
    pub fn avisos(&self) -> &[Evento] {
        &self.avisos
    }

    /// Envia uma gravação, uma única vez, e espera o teclado terminar, mesmo que
    /// o app esteja fechando. `Interrompido` e `ComandoBloqueado` garantem que
    /// nada foi enviado; depois de qualquer outro erro não se sabe.
    pub fn gravar(&mut self, q: &Quadro) -> Result<(), Erro> {
        self.receber();
        self.avisos.clear();
        self.relogio.esperar(PAUSA);
        enviar(&*self.canal, &self.interromper, q)?;
        // Se a gravação voltar como resposta a uma página, não é a página.
        self.ultimo_eco = Some(*q);
        self.relogio.esperar(PAUSA_APOS_GRAVAR);
        self.esperar_memoria();
        Ok(())
    }

    /// Envia as páginas de uma macro, em ordem e uma vez cada, e espera o teclado
    /// terminar. Depois da primeira, vai até o fim mesmo que o app esteja fechando:
    /// parar no meio seria pior. `enviada` recebe quantas já foram.
    pub fn gravar_macro(
        &mut self,
        indice: u8,
        m: &MacroCrua,
        salva: Option<&MacroSalva>,
        enviada: impl FnMut(usize),
    ) -> Result<(), MacroParada> {
        let paginas = m.quadros(indice).filter(|_| self.canal.preparar_macro(indice, m, salva));
        let paginas = paginas.ok_or(MacroParada::NadaSaiu(Erro::ComandoBloqueado(macros::CMD_GRAVAR)))?;
        self.gravar_paginas(&paginas, enviada)
    }

    /// Grava as cores de um padrão, de 0 a 4, do mesmo jeito.
    pub fn gravar_cores(&mut self, padrao: u8, c: &Cores) -> Result<(), EnvioParado> {
        let paginas = cores_preparadas(&*self.canal, padrao, c)?;
        self.gravar_paginas(&paginas, |_| {}).map_err(|e| match e {
            MacroParada::NadaSaiu(e) => EnvioParado::NadaSaiu(e),
            MacroParada::NoMeio(e) => EnvioParado::NaoSeSabe(e),
        })
    }

    fn gravar_paginas(&mut self, paginas: &[Quadro], mut enviada: impl FnMut(usize)) -> Result<(), MacroParada> {
        self.receber();
        self.avisos.clear();
        for (n, q) in paginas.iter().enumerate() {
            self.relogio.esperar(if n == 0 { PAUSA } else { ENTRE_PAGINAS });
            let enviado = if n == 0 { enviar(&*self.canal, &self.interromper, q) } else { self.canal.enviar(q) };
            if let Err(e) = enviado {
                self.canal.abandonar_paginas();
                let nada = n == 0 && matches!(e, Erro::Interrompido | Erro::ComandoBloqueado(_));
                return Err(if nada { MacroParada::NadaSaiu(e) } else { MacroParada::NoMeio(e) });
            }
            self.ultimo_eco = Some(*q);
            enviada(n + 1);
        }
        self.relogio.esperar(PAUSA_APOS_GRAVAR);
        self.esperar_memoria();
        Ok(())
    }

    /// Entre o início e o fim da gravação na memória nada pode ser enviado. Só
    /// olha os avisos novos: um início sem fim é esperado uma única vez.
    fn esperar_memoria(&mut self) {
        let mut novos = self.receber();
        for _ in 0..AVISOS_ESPERADOS {
            let ocupado = novos.iter().rfind(|e| e[0] == EVENTO_MEMORIA).is_some_and(|e| e[1] == 1);
            if !ocupado {
                break;
            }
            self.relogio.esperar(ENTRE_AVISOS);
            novos.extend(self.receber());
        }
        self.avisos.extend(novos);
    }

    /// Lê o valor gravado, com mais tempo se `antigo` reconhecer o de antes.
    pub fn reler_apos_gravar(&mut self, comando: u8, antigo: impl Fn(&Quadro) -> bool) -> Result<Quadro, Erro> {
        self.reler_ate_mudar(|t| t.consultar(comando), antigo)
    }

    pub fn reler(&mut self, o_que: &Releitura, antigo: impl Fn(&Quadro) -> bool) -> Result<Quadro, Erro> {
        self.reler_ate_mudar(|t| o_que.ler(t), antigo)
    }

    /// O mesmo para um valor que está em uma página.
    pub fn reler_pagina_apos_gravar(
        &mut self,
        pedido: &Quadro,
        antigo: impl Fn(&Quadro) -> bool,
    ) -> Result<Quadro, Erro> {
        self.reler_ate_mudar(|t| t.ler_pagina(pedido), antigo)
    }

    /// O mesmo para um valor de várias páginas.
    pub fn reler_paginas_apos_gravar(
        &mut self,
        pedidos: &[Quadro],
        antigo: impl Fn(&Vec<u8>) -> bool,
    ) -> Result<Vec<u8>, Erro> {
        let ler = |t: &mut Self| pedidos.iter().map(|p| t.ler_pagina(p)).collect::<Result<Vec<_>, _>>();
        self.reler_ate_mudar(|t| ler(t).map(|p| p.concat()), antigo)
    }

    fn reler_ate_mudar<T>(
        &mut self,
        mut ler: impl FnMut(&mut Self) -> Result<T, Erro>,
        antigo: impl Fn(&T) -> bool,
    ) -> Result<T, Erro> {
        // O início pode ser avisado depois da pausa que segue o envio.
        self.esperar_memoria();
        let mut q = ler(self)?;
        for espera in ESPERAS_PELO_VALOR_NOVO {
            if !antigo(&q) {
                break;
            }
            self.relogio.esperar(espera);
            self.esperar_memoria();
            q = ler(self)?;
        }
        Ok(q)
    }
}

impl Transporte for Cabo {
    fn consultar(&mut self, comando: u8) -> Result<Quadro, Erro> {
        let q = montar(comando, &[], Checksum::Bit7);
        let trocar = || self.trocar(&q).and_then(|r| conferir_eco(comando, r));
        let mut resultado = trocar();
        for _ in 1..TENTATIVAS {
            match &resultado {
                Ok(_) => break,
                Err(e) if e.encerra_a_leitura() => break,
                // Outro programa pode ter lido ou escrito no meio.
                Err(_) => resultado = trocar(),
            }
        }
        if let Ok(r) = &resultado {
            self.ultimo_eco = Some(*r);
        }
        resultado
    }

    /// Lê uma página, cuja resposta não repete o comando. Só vale a que vier igual
    /// duas vezes seguidas e não puder ser de outro pedido. Quem chama confirma
    /// depois, com um comando que tem eco, que o teclado ainda responde.
    fn ler_pagina(&mut self, pedido: &Quadro) -> Result<Quadro, Erro> {
        self.esperar_memoria();
        let mut anterior = None;
        let mut confirmada = false;
        let mut falha = Erro::RespostaInstavel(pedido[0]);
        for _ in 0..LEITURAS_POR_PAGINA {
            match self.trocar(pedido) {
                Ok(r) if r == *pedido => (anterior, falha) = (None, Erro::SoEco(pedido[0])),
                // Atrasada, do último comando com eco.
                Ok(r) if self.ultimo_eco == Some(r) => anterior = None,
                Ok(r) if anterior == Some(r) => {
                    if self.ultima_pagina != Some(r) || confirmada {
                        self.ultima_pagina = Some(r);
                        return Ok(r);
                    }
                    // Igual à página anterior: ou são mesmo iguais, ou é a resposta
                    // dela, atrasada. Depois de outro comando, uma atrasada seria a dele.
                    self.consultar(CMD_IDENTIFICACAO)?;
                    confirmada = true;
                }
                Ok(r) => (anterior, falha) = (Some(r), Erro::RespostaInstavel(pedido[0])),
                Err(e) if e.encerra_a_leitura() => return Err(e),
                Err(e) => (anterior, falha) = (None, e),
            }
        }
        Err(falha)
    }
}

/// Gravação de um quadro que não terminou.
#[derive(Debug)]
pub enum EnvioParado {
    NadaSaiu(Erro),
    /// O envio falhou no meio: pode ter chegado ao teclado ou não.
    NaoSeSabe(Erro),
}

impl EnvioParado {
    /// Do erro devolvido pelo envio da gravação.
    pub fn de(e: Erro) -> Self {
        match e {
            Erro::Interrompido | Erro::ComandoBloqueado(_) => Self::NadaSaiu(e),
            _ => Self::NaoSeSabe(e),
        }
    }
}

pub struct Receptor {
    canal: Box<dyn Canal>,
    relogio: Rc<dyn Relogio>,
    interromper: Interromper,
    selecionado: bool,
    /// A última troca acabou bem, e nada foi pedido desde então.
    livre: bool,
    /// O teclado disse que é o modelo certo e, desde então, não sumiu do rádio.
    identificado: bool,
    /// Um pedido ficou sem resposta, e ela ainda pode aparecer como a de outro.
    em_duvida: bool,
    ultimo_eco: Option<Quadro>,
    ultima_pagina: Option<Quadro>,
    /// Se voltar como resposta a uma página, não é a página.
    ultima_gravacao: Option<Quadro>,
    /// Recebidos desde a última gravação, com o tempo desde o envio dela.
    avisos: Vec<(Duration, Evento)>,
}

impl Receptor {
    pub fn novo(canal: Box<dyn Canal>, relogio: Rc<dyn Relogio>, interromper: Interromper) -> Self {
        Self {
            canal,
            relogio,
            interromper,
            selecionado: false,
            livre: false,
            identificado: false,
            em_duvida: false,
            ultimo_eco: None,
            ultima_pagina: None,
            ultima_gravacao: None,
            avisos: vec![],
        }
    }

    /// Falso manda perguntar o modelo (`8F`) antes de gravar.
    pub fn identificado(&self) -> bool {
        self.identificado
    }

    /// Avisos do teclado durante a última gravação.
    pub fn avisos(&self) -> &[(Duration, Evento)] {
        &self.avisos
    }

    pub fn status(&mut self) -> Result<StatusReceptor, Erro> {
        self.relogio.esperar(PAUSA);
        enviar(&*self.canal, &self.interromper, &montar_do_receptor(CMD_STATUS, &[]))?;
        self.relogio.esperar(PAUSA);
        let s = StatusReceptor::ler(&self.canal.ler()?).ok_or(Erro::StatusInvalido)?;
        if s.teclado_ausente() {
            // Ao voltar, pode ser outro.
            self.identificado = false;
        }
        Ok(s)
    }

    /// Consulta o status até `pronto` aceitar. Uma leitura inválida conta como
    /// "ainda não".
    fn aguardar(&mut self, pronto: impl Fn(&StatusReceptor) -> bool) -> Result<Option<StatusReceptor>, Erro> {
        for _ in 0..CONSULTAS_DE_STATUS {
            // Logo depois de uma resposta o rádio já está livre: esperar só atrasaria a leitura.
            if !std::mem::take(&mut self.livre) {
                self.relogio.esperar(PAUSA_RADIO);
            }
            match self.status() {
                Ok(s) if pronto(&s) => return Ok(Some(s)),
                Ok(_) | Err(Erro::StatusInvalido) => {}
                Err(e) => return Err(e),
            }
        }
        Ok(None)
    }

    fn buscar_resposta(&self) -> Result<Quadro, Erro> {
        self.relogio.esperar(PAUSA);
        enviar(&*self.canal, &self.interromper, &montar_do_receptor(CMD_BUSCAR_RESPOSTA, &[]))?;
        self.relogio.esperar(PAUSA);
        self.canal.ler()
    }

    fn trocar(&mut self, q: &Quadro) -> Result<Quadro, Erro> {
        let status = self.aguardar(|s| s.radio_pronto)?.ok_or(Erro::RadioOcupado)?;
        if status.resposta_pendente {
            // Resposta atrasada de um pedido anterior: descarta, para que ela
            // não seja entregue como resposta deste.
            self.buscar_resposta()?;
        }
        self.livre = false;
        self.selecionar()?;
        self.relogio.esperar(PAUSA * 2);
        enviar(&*self.canal, &self.interromper, q)?;
        let havia_duvida = std::mem::replace(&mut self.em_duvida, true);
        self.relogio.esperar(PAUSA);
        self.aguardar(|s| s.resposta_pendente)?.ok_or(Erro::SemResposta)?;
        let r = self.buscar_resposta()?;
        self.em_duvida = havia_duvida;
        self.livre = true;
        Ok(r)
    }

    fn consultar_uma_vez(&mut self, comando: u8) -> Result<Quadro, Erro> {
        if comando == CMD_IDENTIFICACAO {
            self.identificado = false;
        }
        let r = self.trocar(&montar(comando, &[], Checksum::Bit7))?;
        let r = conferir_eco(comando, r).inspect_err(|_| self.em_duvida = true)?;
        if comando == CMD_IDENTIFICACAO {
            self.identificado = modelo_certo(&r);
        }
        self.ultimo_eco = Some(r);
        Ok(r)
    }

    /// O teclado responde na ordem em que recebe: com a resposta a outra pergunta em
    /// mãos, nenhuma anterior a ela pode mais aparecer.
    fn tirar_a_duvida(&mut self) -> Result<(), Erro> {
        self.consultar(CMD_VERSAO_RADIO)?;
        self.em_duvida = false;
        Ok(())
    }

    fn selecionar(&mut self) -> Result<(), Erro> {
        if !self.selecionado {
            self.relogio.esperar(PAUSA);
            enviar(&*self.canal, &self.interromper, &montar_do_receptor(CMD_SELECIONAR, &[ALVO_TECLADO]))?;
            self.selecionado = true;
        }
        Ok(())
    }

    /// Espera o rádio livre e sem resposta pendente. Desiste já se o teclado sumiu.
    fn preparar_gravacao(&mut self) -> Result<(), Erro> {
        for _ in 0..CONSULTAS_DE_STATUS {
            self.relogio.esperar(PAUSA_RADIO);
            match self.status() {
                Ok(s) if s.teclado_ausente() => return Err(Erro::SemResposta),
                Ok(s) if s.resposta_pendente => _ = self.buscar_resposta()?,
                // Sumiu e voltou desde a identificação: precisa dizer de novo quem é.
                Ok(_) if !self.identificado => return Err(Erro::SemResposta),
                Ok(s) if s.radio_pronto => return self.selecionar(),
                Ok(_) | Err(Erro::StatusInvalido) => {}
                Err(e) => return Err(e),
            }
        }
        Err(Erro::RadioOcupado)
    }

    /// Envia uma gravação, uma única vez, e espera o teclado terminar. O receptor não
    /// diz se ela chegou: quem chama precisa reler.
    pub fn gravar(&mut self, q: &Quadro) -> Result<(), EnvioParado> {
        self.gravar_paginas(std::slice::from_ref(q))
    }

    /// Grava as cores de um padrão, de 0 a 4. Cada página espera o rádio ficar livre da
    /// anterior.
    pub fn gravar_cores(&mut self, padrao: u8, c: &Cores) -> Result<(), EnvioParado> {
        let paginas = cores_preparadas(&*self.canal, padrao, c)?;
        self.gravar_paginas(&paginas).inspect_err(|_| self.canal.abandonar_paginas())
    }

    fn gravar_paginas(&mut self, paginas: &[Quadro]) -> Result<(), EnvioParado> {
        self.livre = false;
        for (n, q) in paginas.iter().enumerate() {
            // Com uma página já enviada, nenhuma falha quer dizer que nada mudou.
            let parou = |e| if n == 0 { EnvioParado::de(e) } else { EnvioParado::NaoSeSabe(e) };
            self.preparar_gravacao().map_err(|e| if n == 0 { EnvioParado::NadaSaiu(e) } else { EnvioParado::NaoSeSabe(e) })?;
            self.relogio.esperar(PAUSA * 2);
            if n == 0 {
                self.canal.eventos();
                self.avisos.clear();
            }
            enviar(&*self.canal, &self.interromper, q).map_err(parou)?;
            self.ultima_gravacao = Some(*q);
            self.em_duvida = true;
        }
        let envio = self.relogio.agora();
        loop {
            self.relogio.esperar(ENTRE_AVISOS);
            let passou = self.relogio.agora() - envio;
            self.avisos.extend(self.canal.eventos().into_iter().map(|e| (passou, e)));
            let fim = self.avisos.iter().rfind(|(_, e)| e[0] == EVENTO_MEMORIA).is_some_and(|(_, e)| e[1] == 0);
            if passou >= ESPERA_PELO_FIM_NO_RADIO || fim && passou >= PAUSA_APOS_GRAVAR {
                return Ok(());
            }
        }
    }

    /// Lê o valor gravado, com mais tempo se `antigo` reconhecer o de antes.
    ///
    /// Nenhuma resposta de antes da gravação passa pelo valor novo.
    pub fn reler(&mut self, o_que: &Releitura, antigo: impl Fn(&Quadro) -> bool) -> Result<Quadro, Erro> {
        self.tirar_a_duvida()?;
        let mut q = o_que.ler(self)?;
        for espera in ESPERAS_PELO_VALOR_NOVO_NO_RADIO {
            if !antigo(&q) {
                break;
            }
            self.relogio.esperar(espera);
            q = o_que.ler(self)?;
        }
        Ok(q)
    }
}

impl Transporte for Receptor {
    fn consultar(&mut self, comando: u8) -> Result<Quadro, Erro> {
        if self.em_duvida && comando != CMD_VERSAO_RADIO {
            self.tirar_a_duvida()?;
        }
        let mut resultado = self.consultar_uma_vez(comando);
        for _ in 1..TENTATIVAS {
            match &resultado {
                Ok(_) => break,
                Err(e) if e.encerra_a_leitura() => break,
                Err(_) => {
                    // Outro programa pode ter trocado o alvo do receptor.
                    self.selecionado = false;
                    self.relogio.esperar(ENTRE_TENTATIVAS_RADIO);
                    resultado = self.consultar_uma_vez(comando);
                }
            }
        }
        if let Err(Erro::SemResposta) = resultado {
            self.identificado = false;
        }
        resultado
    }

    /// Cada pedido só sai depois da resposta do anterior. Se alguma faltou, ou se veio
    /// a mesma página de novo, tira a dúvida antes de pedir outra vez.
    fn ler_pagina(&mut self, pedido: &Quadro) -> Result<Quadro, Erro> {
        let mut confirmando = false;
        let mut falha = Erro::RespostaInstavel(pedido[0]);
        for _ in 0..TENTATIVAS {
            if self.em_duvida || confirmando {
                self.tirar_a_duvida()?;
            }
            match self.trocar(pedido) {
                // O próprio pedido, ou a resposta a outro.
                Ok(r) if r == *pedido || [self.ultimo_eco, self.ultima_gravacao].contains(&Some(r)) => {
                    (self.em_duvida, falha) = (true, Erro::SoEco(pedido[0]));
                }
                Ok(r) if self.ultima_pagina == Some(r) && !confirmando => confirmando = true,
                Ok(r) => {
                    self.ultima_pagina = Some(r);
                    return Ok(r);
                }
                Err(e) if e.encerra_a_leitura() => return Err(e),
                Err(e) => {
                    self.selecionado = false;
                    self.relogio.esperar(ENTRE_TENTATIVAS_RADIO);
                    falha = e;
                }
            }
        }
        if let Erro::SemResposta = falha {
            self.identificado = false;
        }
        Err(falha)
    }
}

/// Os comandos do próprio receptor vão sem checksum.
fn montar_do_receptor(comando: u8, dados: &[u8]) -> Quadro {
    let mut q = [0u8; 64];
    q[0] = comando;
    q[1..=dados.len()].copy_from_slice(dados);
    q
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::simulado::{RelogioSimulado, Simulado};

    fn nunca() -> Interromper {
        Rc::new(|| false)
    }

    #[test]
    fn interrompido_nao_envia_mais_nada_nem_tenta_de_novo() {
        let s = Simulado::receptor();
        let vezes = std::cell::Cell::new(0);
        // Deixa passar três envios.
        let i: Interromper = Rc::new(move || vezes.replace(vezes.get() + 1) >= 3);
        let mut r = Receptor::novo(Box::new(s.clone()), Rc::new(RelogioSimulado::default()), i);
        assert!(matches!(r.consultar(0x8F), Err(Erro::Interrompido)));
        assert_eq!(s.enviados(), vec![0xF7, 0xF6, 0x8F]);
    }

    fn receptor(s: &Simulado) -> (Receptor, Rc<RelogioSimulado>) {
        let r = Rc::new(RelogioSimulado::default());
        (Receptor::novo(Box::new(s.clone()), r.clone(), nunca()), r)
    }

    #[test]
    fn cabo_le_e_confere_o_eco() {
        let s = Simulado::cabo();
        let r = Rc::new(RelogioSimulado::default());
        let mut c = Cabo::novo(Box::new(s.clone()), r.clone(), nunca());
        assert_eq!(c.consultar(0x8F).unwrap()[1], 0x17);
        assert_eq!(s.enviados(), vec![0x8F]);
        assert_eq!(r.agora(), Duration::from_millis(20));
    }

    #[test]
    fn cabo_repete_com_eco_errado_e_desiste_com_erro() {
        let s = Simulado::cabo();
        s.ajustar(|e| e.ecos_errados = 1);
        let mut c = Cabo::novo(Box::new(s.clone()), Rc::new(RelogioSimulado::default()), nunca());
        assert!(c.consultar(0x87).is_ok());
        s.ajustar(|e| e.ecos_errados = 99);
        assert!(matches!(c.consultar(0x87), Err(Erro::EcoInesperado { pedido: 0x87, .. })));
    }

    #[test]
    fn gravacao_devolvida_como_resposta_nao_e_a_pagina() {
        let s = Simulado::cabo();
        let mut c = Cabo::novo(Box::new(s.clone()), Rc::new(RelogioSimulado::default()), nunca());
        c.consultar(0x8F).unwrap();
        let q = crate::protocolo::tecla::quadro(0, 90, &[0, 0, 0x48, 0]).unwrap();
        c.gravar(&q).unwrap();
        s.ajustar(|e| _ = e.paginas.insert([0x8A, 0, 0xFF, 5, 0], q));
        let pagina = crate::copia::Item::Teclas { perfil: 0 }.paginas()[5];
        assert!(c.ler_pagina(&pagina).is_err());
    }

    #[test]
    fn gravacao_devolvida_pelo_receptor_nao_e_a_pagina() {
        let s = Simulado::receptor();
        let (mut r, _) = receptor(&s);
        r.consultar(0x8F).unwrap();
        let q = crate::protocolo::tecla::quadro(0, 90, &[0, 0, 0x48, 0]).unwrap();
        r.gravar(&q).unwrap();
        s.ajustar(|e| _ = e.paginas.insert([0x8A, 0, 0xFF, 5, 0], q));
        let pagina = crate::copia::Item::Teclas { perfil: 0 }.paginas()[5];
        assert!(r.ler_pagina(&pagina).is_err());
    }

    #[test]
    fn receptor_segue_a_sequencia_do_site() {
        let s = Simulado::receptor();
        let (mut r, _) = receptor(&s);
        assert_eq!(r.consultar(0x8F).unwrap()[1], 0x17);
        assert_eq!(s.enviados(), vec![0xF7, 0xF6, 0x8F, 0xF7, 0xFC]);
        s.limpar();
        r.consultar(0x87).unwrap();
        assert_eq!(s.enviados(), vec![0xF7, 0x87, 0xF7, 0xFC], "F6 só na primeira vez");
    }

    #[test]
    fn receptor_nunca_pronto_nao_envia_nada_ao_teclado() {
        let s = Simulado::receptor();
        s.ajustar(|e| e.radio_pronto = false);
        let (mut r, _) = receptor(&s);
        assert!(matches!(r.consultar(0x8F), Err(Erro::RadioOcupado)));
        assert_eq!(s.enviados(), vec![0xF7; 5 * TENTATIVAS]);
    }

    #[test]
    fn receptor_espera_resposta_atrasada() {
        let s = Simulado::receptor();
        s.ajustar(|e| e.consultas_ate_responder = 4);
        let (mut r, _) = receptor(&s);
        assert_eq!(r.consultar(0x91).unwrap()[8], 0x78);
        assert_eq!(s.enviados().iter().filter(|c| **c == 0x91).count(), 1);
    }

    #[test]
    fn resposta_que_chega_depois_da_desistencia_nao_contamina_o_proximo_pedido() {
        let s = Simulado::receptor();
        s.ajustar(|e| e.consultas_ate_responder = 6);
        let (mut r, _) = receptor(&s);
        assert!(matches!(r.consultar_uma_vez(0x87), Err(Erro::SemResposta)));
        s.ajustar(|e| e.consultas_ate_responder = 1);
        assert_eq!(r.consultar_uma_vez(0x88).unwrap()[0], 0x88);
    }

    #[test]
    fn resposta_atrasada_nao_passa_por_leitura_nova() {
        let s = Simulado::receptor();
        s.ajustar(|e| e.consultas_ate_responder = 6);
        let (mut r, _) = receptor(&s);
        assert!(matches!(r.consultar_uma_vez(0x87), Err(Erro::SemResposta)));
        s.ajustar(|e| (e.consultas_ate_responder, e.luzes[0][2]) = (1, 1));
        assert_eq!(r.consultar(0x87).unwrap()[3], 1, "o valor de agora, não o de antes");

        // O mesmo com uma página, que nem o comando repete.
        let paginas = crate::copia::Item::Teclas { perfil: 0 }.paginas();
        s.ajustar(|e| e.consultas_ate_responder = 6);
        assert!(matches!(r.trocar(&paginas[0]), Err(Erro::SemResposta)));
        s.ajustar(|e| e.consultas_ate_responder = 1);
        let mut certa = [0; 64];
        s.ajustar(|e| certa = e.pagina_de_teclas(0, 1));
        assert_eq!(r.ler_pagina(&paginas[1]).unwrap(), certa);
    }

    #[test]
    fn receptor_sem_resposta_tenta_tres_vezes() {
        let s = Simulado::receptor();
        s.ajustar(|e| e.consultas_ate_responder = usize::MAX);
        let (mut r, _) = receptor(&s);
        assert!(matches!(r.consultar(0x8F), Err(Erro::SemResposta)));
        assert_eq!(s.enviados().iter().filter(|c| **c == 0x8F).count(), 3);
    }

    #[test]
    fn receptor_com_eco_errado() {
        let s = Simulado::receptor();
        s.ajustar(|e| e.ecos_errados = 2);
        let (mut r, _) = receptor(&s);
        assert!(r.consultar(0x8F).is_ok());
        s.ajustar(|e| e.ecos_errados = 99);
        assert!(matches!(r.consultar(0x8F), Err(Erro::EcoInesperado { .. })));
    }

    #[test]
    fn desconexao_no_meio_para_na_hora() {
        for quando in 1..=5 {
            let s = Simulado::receptor();
            s.ajustar(|e| e.envios_ate_desconectar = Some(quando - 1));
            let (mut r, _) = receptor(&s);
            assert!(matches!(r.consultar(0x8F), Err(Erro::Desconectado)), "no envio {quando}");
            assert_eq!(s.enviados().len(), quando - 1);
        }
    }

    #[test]
    fn status_do_receptor_vai_sem_checksum() {
        assert!(montar_do_receptor(CMD_STATUS, &[])[1..].iter().all(|b| *b == 0));
        assert_eq!(montar_do_receptor(CMD_SELECIONAR, &[ALVO_TECLADO])[..3], [0xF6, 0x0A, 0]);
    }
}
