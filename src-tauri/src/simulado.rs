//! Dispositivos simulados para os testes. As respostas vêm da captura real de
//! docs/dados/captura-2026-12-22.txt.
use crate::canal::{Canal, Dispositivo, Erro, Evento};
use crate::barramento::{Barramento, Porta};
use crate::permitidos::{self, Guarda};
use crate::originais::macros::MacroSalva;
use crate::protocolo::cores::Cores;
use crate::protocolo::macros::MacroCrua;
use crate::protocolo::quadro::{Checksum, Quadro, montar};
use crate::relogio::Relogio;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

const CAPTURA: &str = include_str!("../../docs/dados/captura-2026-12-22.txt");

pub fn quadro(b: &[u8]) -> Quadro {
    let mut q = [0u8; 64];
    q[..b.len()].copy_from_slice(b);
    q
}

/// Resposta capturada para o pedido, escrito como no arquivo ("8F").
pub fn captura(pedido: &str) -> Quadro {
    let linha = CAPTURA
        .lines()
        .find_map(|l| l.split_once(" | ").filter(|(p, _)| *p == pedido))
        .unwrap_or_else(|| panic!("{pedido} não está na captura"));
    let b: Vec<u8> = linha.1.split_whitespace().map(|x| u8::from_str_radix(x, 16).unwrap()).collect();
    b.try_into().expect("64 bytes")
}

/// Valores da captura.
pub const LUZES: [[u8; 7]; 2] = [[1, 2, 4, 7, 0xFA, 0xFA, 0xFA], [4, 3, 4, 7, 0xFF, 0xFF, 0xFF]];

#[derive(Default)]
pub struct RelogioSimulado(Cell<Duration>);

impl Relogio for RelogioSimulado {
    fn agora(&self) -> Duration {
        self.0.get()
    }
    fn esperar(&self, d: Duration) {
        self.0.set(self.0.get() + d);
    }
}

pub struct Estado {
    pub sem_fio: bool,
    pub id: u16,
    pub bateria: u8,
    /// Byte 3 do F7.
    pub byte3: u8,
    /// Byte 6 do F7.
    pub byte6: u8,
    /// Pelo rádio: o teclado não recebe nem responde nada.
    pub dormindo: bool,
    /// Dorme logo depois de receber este comando, sem responder.
    pub dorme_ao_receber: Option<u8>,
    /// Dorme antes de receber este comando, que se perde.
    pub dorme_antes_de: Option<u8>,
    /// Pelo rádio, a gravação também deixa uma resposta para o FC.
    pub gravacao_responde: bool,
    /// Respostas prontas que ninguém buscou, na ordem.
    pub atrasadas: Vec<Quadro>,
    /// Por quantos F7 as atrasadas ainda não aparecem.
    pub atraso: usize,
    pub radio_pronto: bool,
    /// Quantos F7 depois do pedido até a resposta aparecer.
    pub consultas_ate_responder: usize,
    pub ecos_errados: usize,
    /// Quantas leituras de luz ainda devolvem só o pedido.
    pub so_eco: usize,
    /// Quantos F7 ainda serão respondidos com lixo.
    pub status_invalidos: usize,
    /// Comandos que o teclado responde sempre com eco errado.
    pub sempre_errado: Vec<u8>,
    pub envios_ate_desconectar: Option<usize>,
    /// Executado antes do enésimo envio (contando de zero).
    pub no_envio: Option<(usize, Box<dyn FnOnce()>)>,
    /// Valor atual de cada luz, bytes 1 a 7.
    pub luzes: [[u8; 7]; 2],
    /// Mexe no valor recebido em uma gravação.
    pub ao_gravar: Option<fn(&mut [u8; 7])>,
    /// Quantas leituras de luz ainda devolvem o valor anterior à gravação.
    pub leituras_atrasadas: usize,
    /// De 0 a 3.
    pub perfil: u8,
    /// Mexe no perfil recebido em uma gravação.
    pub ao_trocar: Option<fn(u8) -> u8>,
    /// Quantas leituras de perfil ainda devolvem o de antes da gravação.
    pub perfis_atrasados: usize,
    /// Quantas leituras de perfil ainda devolvem só o pedido.
    pub perfil_so_eco: usize,
    /// Respostas das leituras paginadas que diferem do padrão, pelos 5 primeiros
    /// bytes do pedido.
    pub paginas: HashMap<[u8; 5], Quadro>,
    /// Quantas leituras paginadas ainda devolvem a resposta anterior.
    pub paginas_atrasadas: usize,
    /// Leituras paginadas que devolvem só o pedido.
    pub paginas_so_eco: Vec<u8>,
    /// Leituras paginadas que nunca se repetem.
    pub paginas_instaveis: Vec<u8>,
    /// A partir de quantos envios a resposta para de mudar.
    pub congela_em: Option<usize>,
    pedido: Quadro,
    ultima_resposta: Quadro,
    /// Mexe no quadro recebido na gravação de uma tecla: 1 perfil, 2 índice, 8 a
    /// 11 função.
    pub ao_gravar_tecla: Option<fn(&mut Quadro)>,
    /// Resposta `91`.
    pub sono: Quadro,
    /// Mexe no quadro recebido na gravação do sono.
    pub ao_gravar_sono: Option<fn(&mut Quadro)>,
    pub sonos_atrasados: usize,
    /// Resposta `86`.
    pub debounce: Quadro,
    /// Mexe na resposta depois da gravação do debounce.
    pub ao_gravar_debounce: Option<fn(&mut Quadro)>,
    sono_antigo: Quadro,
    /// Quantas leituras paginadas ainda devolvem a página de antes da gravação.
    pub teclas_atrasadas: usize,
    pagina_antiga: Option<([u8; 5], Quadro)>,
    /// Entregues na próxima consulta, a qualquer momento, como os de Fn.
    pub avisos_soltos: Vec<Evento>,
    perfil_antigo: u8,
    /// Entregues um por consulta depois de cada gravação.
    pub avisos: Vec<Evento>,
    pub gravacoes: Vec<Quadro>,
    /// A memória de cada macro.
    pub macros: Vec<[u8; 256]>,
    /// As páginas recebidas só passam para a memória depois da última.
    pub macro_so_no_fim: bool,
    /// A leitura da macro N traz a 2N, como no firmware de outro teclado.
    pub macro_no_indice_errado: bool,
    /// Mexe em cada página recebida.
    pub ao_gravar_macro: Option<fn(&mut Quadro)>,
    /// Quantas leituras de macro ainda devolvem o que havia antes.
    pub macros_atrasadas: usize,
    /// Perde o canal ao receber esta página, que não chega.
    pub macro_cai_na_pagina: Option<u8>,
    /// O mesmo para as cores.
    pub cores_caem_na_pagina: Option<u8>,
    /// Mexe em cada página de cores recebida.
    pub ao_gravar_cores: Option<fn(&mut Quadro)>,
    /// A página recebida também vai para a macro 5.
    pub macro_atinge_outra: bool,
    /// Gravar uma tecla também estraga a macro 0.
    pub macro_muda_com_a_tecla: bool,
    macros_antigas: Vec<[u8; 256]>,
    macros_na_ram: Vec<[u8; 256]>,
    antigas: [[u8; 7]; 2],
    guarda: Guarda,
    enviados: Vec<u8>,
    ultimo: u8,
    pendentes: Vec<(Quadro, usize)>,
}

/// Teclado no cabo ou receptor com teclado. Clones compartilham o estado.
#[derive(Clone)]
pub struct Simulado(Rc<RefCell<Estado>>);

impl Simulado {
    fn novo(sem_fio: bool) -> Self {
        Self(Rc::new(RefCell::new(Estado {
            sem_fio,
            id: 3095,
            bateria: 80,
            byte3: 0,
            byte6: 1,
            dormindo: false,
            dorme_ao_receber: None,
            dorme_antes_de: None,
            gravacao_responde: false,
            atrasadas: vec![],
            atraso: 0,
            radio_pronto: true,
            consultas_ate_responder: 1,
            ecos_errados: 0,
            so_eco: 0,
            status_invalidos: 0,
            sempre_errado: vec![],
            envios_ate_desconectar: None,
            no_envio: None,
            luzes: LUZES,
            ao_gravar: None,
            leituras_atrasadas: 0,
            perfil: 0,
            ao_trocar: None,
            perfis_atrasados: 0,
            perfil_so_eco: 0,
            paginas: HashMap::new(),
            paginas_atrasadas: 0,
            paginas_so_eco: vec![],
            paginas_instaveis: vec![],
            congela_em: None,
            ao_gravar_tecla: None,
            sono: captura("91"),
            ao_gravar_sono: None,
            sonos_atrasados: 0,
            debounce: captura("86"),
            ao_gravar_debounce: None,
            sono_antigo: captura("91"),
            teclas_atrasadas: 0,
            pagina_antiga: None,
            pedido: [0; 64],
            ultima_resposta: [0; 64],
            avisos_soltos: vec![],
            perfil_antigo: 0,
            avisos: vec![],
            gravacoes: vec![],
            macros: vec![[0; 256]; 32],
            macro_so_no_fim: false,
            macro_no_indice_errado: false,
            ao_gravar_macro: None,
            macros_atrasadas: 0,
            macro_cai_na_pagina: None,
            cores_caem_na_pagina: None,
            ao_gravar_cores: None,
            macro_atinge_outra: false,
            macro_muda_com_a_tecla: false,
            macros_antigas: vec![[0; 256]; 32],
            macros_na_ram: vec![[0; 256]; 32],
            antigas: LUZES,
            guarda: Guarda::nova(sem_fio),
            enviados: vec![],
            ultimo: 0,
            pendentes: vec![],
        })))
    }
    pub fn cabo() -> Self {
        Self::novo(false)
    }
    pub fn receptor() -> Self {
        Self::novo(true)
    }
    pub fn ajustar(&self, f: impl FnOnce(&mut Estado)) {
        f(&mut self.0.borrow_mut());
    }
    pub fn enviados(&self) -> Vec<u8> {
        self.0.borrow().enviados.clone()
    }
    pub fn limpar(&self) {
        self.0.borrow_mut().enviados.clear();
    }
}

impl Estado {
    /// Sem eco. O padrão é a captura do perfil 1, da camada 1 do Windows e do
    /// padrão 1 de cores, repetida nos outros índices; as macros vêm zeradas.
    fn pagina(&mut self) -> Quadro {
        let p = self.pedido;
        if self.paginas_atrasadas > 0 {
            self.paginas_atrasadas -= 1;
            return self.ultima_resposta;
        }
        if self.paginas_so_eco.contains(&p[0]) {
            return p;
        }
        if self.paginas_instaveis.contains(&p[0]) {
            return quadro(&[self.enviados.len() as u8, 1]);
        }
        if let Some((_, antiga)) = self.pagina_antiga.filter(|(c, _)| self.teclas_atrasadas > 0 && *c == p[..5]) {
            self.teclas_atrasadas -= 1;
            return antiga;
        }
        if p[0] == 0x8B && self.macros_atrasadas > 0 {
            self.macros_atrasadas -= 1;
            return self.pagina_de_macro(&self.macros_antigas, &p);
        }
        self.guardada(&p)
    }

    fn pagina_de_macro(&self, macros: &[[u8; 256]], p: &Quadro) -> Quadro {
        let indice = p[1] as usize * if self.macro_no_indice_errado { 2 } else { 1 };
        macros[indice].as_chunks::<64>().0[p[2] as usize]
    }

    /// Troca uma macro, como outro programa faria.
    pub fn por_macro(&mut self, indice: usize, b: &[u8]) {
        self.macros[indice] = [0; 256];
        self.macros[indice][..b.len()].copy_from_slice(b);
    }

    fn receber_macro(&mut self, mut q: Quadro) {
        if let Some(f) = self.ao_gravar_macro {
            f(&mut q);
        }
        if q[2] == 0 {
            self.macros_antigas = self.macros.clone();
        }
        let i = q[2] as usize * 56;
        let destino = if self.macro_so_no_fim { &mut self.macros_na_ram } else { &mut self.macros };
        destino[q[1] as usize][i..i + 56].copy_from_slice(&q[8..]);
        if self.macro_atinge_outra {
            destino[5][i..i + 56].copy_from_slice(&q[8..]);
        }
        if self.macro_so_no_fim && q[4] == 1 {
            self.macros[q[1] as usize] = self.macros_na_ram[q[1] as usize];
        }
    }

    fn receber_cores(&mut self, q: &Quadro) {
        let inicio = q[3] as usize * 56;
        for (i, b) in q[8..8 + q[4] as usize].iter().enumerate() {
            let n = inicio + i;
            let chave = [0x8C, q[1], 0xFF, (n / 64) as u8, 0];
            let mut pagina = self.pagina_em(chave);
            pagina[n % 64] = *b;
            self.paginas.insert(chave, pagina);
        }
    }

    fn guardada(&self, p: &Quadro) -> Quadro {
        if let Some(q) = self.paginas.get(&p[..5]) {
            return *q;
        }
        match p[0] {
            0x90 => captura(&format!("90 00 00 FF {:02X}", p[4])),
            0x8B => self.pagina_de_macro(&self.macros, p),
            c => captura(&format!("{c:02X} 00 FF {:02X}", p[3])),
        }
    }

    pub fn pagina_em(&self, chave: [u8; 5]) -> Quadro {
        self.guardada(&quadro(&chave))
    }

    pub fn pagina_de_teclas(&self, perfil: u8, pagina: u8) -> Quadro {
        self.guardada(&quadro(&[0x8A, perfil, 0xFF, pagina, 0]))
    }

    /// Muda uma tecla, como o próprio teclado ou outro programa faria.
    pub fn por_tecla(&mut self, perfil: u8, indice: u8, valor: [u8; 4]) {
        let chave = [0x8A, perfil, 0xFF, indice / 16, 0];
        let antiga = self.guardada(&quadro(&chave));
        let mut nova = antiga;
        let i = indice as usize % 16 * 4;
        nova[i..i + 4].copy_from_slice(&valor);
        self.pagina_antiga = Some((chave, antiga));
        self.paginas.insert(chave, nova);
    }

    fn resposta_do_teclado(&mut self, comando: u8) -> Quadro {
        if self.sempre_errado.contains(&comando) {
            return quadro(&[0x55]);
        }
        if self.ecos_errados > 0 {
            self.ecos_errados -= 1;
            return quadro(&[0x55]);
        }
        let mut q = captura(&format!("{comando:02X}"));
        if comando == 0x8F {
            q[1..3].copy_from_slice(&self.id.to_le_bytes());
        }
        if comando == 0x91 {
            let atrasado = self.sonos_atrasados > 0;
            self.sonos_atrasados = self.sonos_atrasados.saturating_sub(1);
            q = if atrasado { self.sono_antigo } else { self.sono };
        }
        if comando == 0x86 {
            q = self.debounce;
        }
        if comando == 0x84 {
            let atrasado = self.perfis_atrasados > 0;
            self.perfis_atrasados = self.perfis_atrasados.saturating_sub(1);
            q[1] = if atrasado { self.perfil_antigo } else { self.perfil };
            if self.perfil_so_eco > 0 {
                self.perfil_so_eco -= 1;
                q[1] = 0;
            }
        }
        if let 0x87 | 0x88 = comando {
            if self.so_eco > 0 {
                self.so_eco -= 1;
                return montar(comando, &[], Checksum::Bit7);
            }
            let i = comando as usize - 0x87;
            let atrasada = self.leituras_atrasadas > 0;
            self.leituras_atrasadas = self.leituras_atrasadas.saturating_sub(1);
            q[1..8].copy_from_slice(if atrasada { &self.antigas[i] } else { &self.luzes[i] });
        }
        q
    }
}

impl Canal for Simulado {
    fn enviar(&self, q: &Quadro) -> Result<(), Erro> {
        let gancho = {
            let mut e = self.0.borrow_mut();
            let n = e.enviados.len();
            e.no_envio.take_if(|(quando, _)| *quando == n)
        };
        if let Some((_, f)) = gancho {
            f();
        }
        let mut e = self.0.borrow_mut();
        let em_paginas = matches!(q[0], 0x0B | 0x0C);
        if em_paginas && !e.guarda.liberar(q) {
            return Err(Erro::ComandoBloqueado(q[0]));
        }
        assert!(em_paginas || e.guarda.liberar(q), "comando proibido {:02X?}", &q[..9]);
        if let Some(n) = &mut e.envios_ate_desconectar {
            if *n == 0 {
                return Err(Erro::Desconectado);
            }
            *n -= 1;
        }
        if q[0] == 0x0B && e.macro_cai_na_pagina == Some(q[2]) || q[0] == 0x0C && e.cores_caem_na_pagina == Some(q[3]) {
            e.envios_ate_desconectar = Some(0);
            return Err(Erro::Desconectado);
        }
        e.enviados.push(q[0]);
        e.ultimo = q[0];
        e.pedido = *q;
        let do_receptor = e.sem_fio && permitidos::comando_do_receptor(q);
        if !do_receptor {
            e.dormindo |= e.dorme_antes_de == Some(q[0]);
            if e.dormindo {
                return Ok(());
            }
            if e.dorme_ao_receber == Some(q[0]) {
                e.dormindo = true;
            }
        }
        if q[0] == 4 {
            e.gravacoes.push(*q);
            e.perfil_antigo = e.perfil;
            e.perfil = e.ao_trocar.map_or(q[1], |f| f(q[1]));
        }
        if q[0] == 0x0A {
            e.gravacoes.push(*q);
            let mut q = *q;
            if let Some(f) = e.ao_gravar_tecla {
                f(&mut q);
            }
            e.por_tecla(q[1], q[2], [q[8], q[9], q[10], q[11]]);
            if e.macro_muda_com_a_tecla {
                e.macros[0][2] ^= 1;
            }
        }
        if q[0] == 0x0B {
            e.gravacoes.push(*q);
            e.receber_macro(*q);
        }
        if q[0] == 0x0C {
            e.gravacoes.push(*q);
            let mut q = *q;
            if let Some(f) = e.ao_gravar_cores {
                f(&mut q);
            }
            e.receber_cores(&q);
        }
        if q[0] == 0x11 {
            e.gravacoes.push(*q);
            e.sono_antigo = e.sono;
            e.sono[8..].copy_from_slice(&q[8..]);
            if let Some(f) = e.ao_gravar_sono {
                f(&mut e.sono);
            }
        }
        if q[0] == 6 {
            e.gravacoes.push(*q);
            e.debounce[1] = q[1];
            if let Some(f) = e.ao_gravar_debounce {
                f(&mut e.debounce);
            }
        }
        if let 7 | 8 = q[0] {
            let i = q[0] as usize - 7;
            e.gravacoes.push(*q);
            e.antigas[i] = e.luzes[i];
            let mut b: [u8; 7] = q[1..8].try_into().unwrap();
            if let Some(f) = e.ao_gravar {
                f(&mut b);
            }
            e.luzes[i] = b;
        }
        if e.sem_fio {
            if q[0] == 0xF7 {
                e.atraso = e.atraso.saturating_sub(1);
                for p in &mut e.pendentes {
                    p.1 = p.1.saturating_sub(1);
                }
            } else if !do_receptor && !e.dormindo {
                let espera = e.consultas_ate_responder;
                if permitidos::leitura_do_teclado(q) {
                    let r = if let 0x8A..=0x8C | 0x90 = q[0] { e.pagina() } else { e.resposta_do_teclado(q[0]) };
                    e.pendentes.push((r, espera));
                } else if e.gravacao_responde {
                    e.pendentes.push((*q, espera));
                }
            }
        }
        Ok(())
    }

    fn ler(&self) -> Result<Quadro, Erro> {
        let mut e = self.0.borrow_mut();
        if e.envios_ate_desconectar == Some(0) && e.enviados.is_empty() {
            return Err(Erro::Desconectado);
        }
        let ultimo = e.ultimo;
        if !e.sem_fio {
            let congelado = e.congela_em.is_some_and(|n| e.enviados.len() > n);
            let r = match ultimo {
                _ if congelado => e.ultima_resposta,
                0x8A..=0x8C | 0x90 => e.pagina(),
                _ => e.resposta_do_teclado(ultimo),
            };
            e.ultima_resposta = r;
            e.guarda.recebido(&r);
            return Ok(r);
        }
        let atrasada = e.atraso == 0 && !e.atrasadas.is_empty();
        let pronta = e.pendentes.iter().position(|p| p.1 == 0);
        let r = match (ultimo, pronta) {
            (0xFC, _) if atrasada => e.atrasadas.remove(0),
            (0xFC, Some(i)) => e.pendentes.remove(i).0,
            (0xFC, None) => quadro(&[]),
            _ if e.status_invalidos > 0 => {
                e.status_invalidos -= 1;
                quadro(&[0x8F])
            }
            _ => {
                let pronta = (atrasada || pronta.is_some()) as u8;
                quadro(&[pronta, e.bateria, 0, e.byte3, 1, e.radio_pronto as u8, e.byte6])
            }
        };
        e.guarda.recebido(&r);
        Ok(r)
    }

    fn preparar_cores(&self, padrao: u8, cores: &Cores) -> bool {
        self.0.borrow_mut().guarda.preparar_cores(padrao, cores)
    }

    fn preparar_macro(&self, indice: u8, m: &MacroCrua, salva: Option<&MacroSalva>) -> bool {
        self.0.borrow_mut().guarda.preparar_macro(indice, m, salva)
    }

    fn abandonar_paginas(&self) {
        self.0.borrow_mut().guarda.abandonar_paginas();
    }

    fn eventos(&self) -> Vec<Evento> {
        let mut e = self.0.borrow_mut();
        let mut v = std::mem::take(&mut e.avisos_soltos);
        if matches!(e.ultimo, 4 | 6 | 7 | 8 | 0x0A..=0x0C | 0x11) && !e.avisos.is_empty() {
            v.push(e.avisos.remove(0));
        }
        v
    }
}

/// Barramento USB com dispositivos que entram e saem.
#[derive(Clone, Default)]
pub struct BarramentoSimulado {
    pub plugados: Rc<RefCell<Vec<(Dispositivo, Simulado)>>>,
    pub falha_ao_abrir: Rc<Cell<bool>>,
    /// Pedidos feitos ao serviço. `None`: não há serviço.
    pub reinicios: Rc<Cell<Option<usize>>>,
}

impl BarramentoSimulado {
    pub fn plugar(&self, caminho: &str, s: &Simulado) {
        let sem_fio = s.0.borrow().sem_fio;
        let d = Dispositivo {
            vid: 0x3151,
            pid: if sem_fio { 0x5006 } else { 0x5002 },
            nome: caminho.into(),
            sem_fio,
            conhecido: true,
            caminho: std::ffi::CString::new(caminho).unwrap(),
        };
        self.plugados.borrow_mut().push((d, s.clone()));
    }
    /// Outro produto do fabricante. Abrir ou enviar algo a ele falha o teste.
    pub fn plugar_desconhecido(&self, caminho: &str) {
        self.plugar(caminho, &Simulado::cabo());
        self.plugados.borrow_mut().last_mut().unwrap().0.conhecido = false;
    }
    pub fn desplugar(&self, caminho: &str) {
        self.plugados.borrow_mut().retain(|(d, _)| d.nome != caminho);
    }
}

impl Barramento for BarramentoSimulado {
    fn enumerar(&mut self) -> Result<Vec<Dispositivo>, Erro> {
        Ok(self.plugados.borrow().iter().map(|(d, _)| d.clone()).collect())
    }
    fn abrir(&mut self, d: &Dispositivo) -> Result<Box<dyn Canal>, Erro> {
        if self.falha_ao_abrir.get() {
            return Err(Erro::Desconectado);
        }
        assert!(d.conhecido, "abriu um dispositivo desconhecido");
        let p = self.plugados.borrow();
        let (_, s) = p.iter().find(|(x, _)| x == d).ok_or(Erro::Desconectado)?;
        s.ajustar(|e| e.guarda = Guarda::nova(d.sem_fio));
        Ok(Box::new(s.clone()))
    }
    /// Cada caminho é uma porta. Os que têm "hub" no nome estão em um.
    fn porta(&self, d: &Dispositivo) -> Option<Porta> {
        Some(Porta { id: format!("porta de {}", d.nome), em_hub: Some(d.nome.contains("hub")) })
    }
    fn pedir_reinicio(&self) -> bool {
        self.reinicios.set(self.reinicios.get().map(|n| n + 1));
        self.reinicios.get().is_some()
    }
    fn vigia_do_cabo(&self) -> Rc<dyn Fn() -> Vec<String>> {
        let p = self.plugados.clone();
        Rc::new(move || p.borrow().iter().filter(|(d, _)| d.conhecido && !d.sem_fio).map(|(d, _)| d.chave()).collect())
    }
}
