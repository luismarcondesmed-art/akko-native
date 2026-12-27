//! Lista de quadros que podem chegar ao dispositivo.
//!
//! O canal real consulta esta lista antes de cada envio, para que um engano em
//! qualquer outra parte do app não vire uma gravação no teclado. As gravações
//! aceitas são só as das luzes (07 e 08), a do perfil ativo (04), a de uma única tecla
//! (0A), a dos tempos de sono (11), a da resposta das teclas (06), a das cores
//! de um padrão (0C) e a de uma macro inteira (0B), com cada campo dentro do contrato e
//! depois de o teclado dizer que é o modelo certo. Pelo receptor, todas menos as que
//! envolvem macros.
//!
//! Uma macro vai em até quatro páginas, e as cores, em sete. O conjunto é conferido
//! inteiro antes da primeira, e depois só passam as páginas dele, na ordem.
//!
//! O quadro inteiro é conferido, não só o comando: não se sabe se o firmware
//! verifica os limites dos índices que recebe.
use crate::originais::macros::MacroSalva;
use crate::protocolo::cores::{self, Cores};
use crate::protocolo::debounce;
use crate::protocolo::leitura::{CMD_IDENTIFICACAO, Identificacao};
use crate::protocolo::luz::{self, AlvoLuz};
use crate::protocolo::macros::{self, Forma, MacroCrua};
use crate::protocolo::perfil;
use crate::protocolo::quadro::Quadro;
use crate::protocolo::receptor::{ALVO_TECLADO, CMD_BUSCAR_RESPOSTA, CMD_SELECIONAR, CMD_STATUS, StatusReceptor};
use crate::protocolo::sono;
use crate::protocolo::tecla;
use std::collections::VecDeque;

/// Único modelo com que o app conversa: o 5087 V3.
pub const ID_SUPORTADO: u32 = 3095;
const TUDO: u8 = 0xFF;

fn soma_confere(q: &Quadro) -> bool {
    q[7] == 255 - q[..7].iter().fold(0u8, |s, b| s.wrapping_add(*b))
}

fn vazio(b: &[u8]) -> bool {
    b.iter().all(|b| *b == 0)
}

/// Leituras atendidas pelo teclado, pelo cabo ou repassadas pelo receptor.
/// Índices e páginas: docs/PROTOCOLO.md, seções 7 a 9.
pub fn leitura_do_teclado(q: &Quadro) -> bool {
    let dados = match q[0] {
        0x80 | 0x83..=0x89 | 0x8F | 0x91 | 0x97 => vazio(&q[1..7]),
        0x8A => q[1] < 4 && q[2] == TUDO && q[3] < 8 && vazio(&q[4..7]),
        0x8B => q[1] < 16 && q[2] < 4 && vazio(&q[3..7]),
        0x8C => q[1] < 5 && q[2] == TUDO && q[3] < 6 && vazio(&q[4..7]),
        0x90 => q[1] < 2 && q[2] < 2 && q[3] == TUDO && q[4] < 8 && vazio(&q[5..7]),
        _ => false,
    };
    dados && soma_confere(q) && vazio(&q[8..])
}

/// Comandos atendidos pelo próprio receptor.
pub fn comando_do_receptor(q: &Quadro) -> bool {
    match q[0] {
        // O receptor aceita o status com ou sem checksum (PROTOCOLO, seção 12).
        CMD_STATUS => vazio(&q[1..7]) && (q[7] == 0 || soma_confere(q)) && vazio(&q[8..]),
        CMD_BUSCAR_RESPOSTA => vazio(&q[1..]),
        CMD_SELECIONAR => q[1] == ALVO_TECLADO && vazio(&q[2..]),
        _ => false,
    }
}

fn sem_gravar(q: &Quadro, sem_fio: bool) -> bool {
    leitura_do_teclado(q) || (sem_fio && comando_do_receptor(q))
}

/// Gravação de luz com todos os campos válidos, checksum Bit8 e o resto zerado.
pub fn gravacao_de_luz(q: &Quadro) -> bool {
    let Some(alvo) = AlvoLuz::TODOS.into_iter().find(|a| a.comando_de_gravacao() == q[0]) else { return false };
    let b = luz::bytes(q);
    luz::valida(alvo, &b) && *q == alvo.quadro(&b)
}

/// Troca para um dos quatro perfis, com checksum Bit7 e o resto zerado.
pub fn gravacao_de_perfil(q: &Quadro) -> bool {
    q[0] == perfil::CMD_GRAVAR && perfil::quadro(q[1]).as_ref() == Some(q)
}

/// Uma única tecla, com função, combinação ou macro conhecida, checksum Bit7 e o resto zerado. A
/// gravação do perfil inteiro (índice FF) não passa.
pub fn gravacao_de_tecla(q: &Quadro) -> bool {
    let valor = [q[8], q[9], q[10], q[11]];
    q[0] == tecla::CMD_GRAVAR && tecla::quadro(q[1], q[2], &valor).as_ref() == Some(q)
}

/// Os quatro tempos de sono dentro da faixa, checksum Bit7 e o resto zerado.
pub fn gravacao_de_sono(q: &Quadro) -> bool {
    let tempos = q[8..16].try_into().expect("oito bytes");
    q[0] == sono::CMD_GRAVAR && sono::quadro(&tempos).as_ref() == Some(q)
}

/// A resposta das teclas, de 1 a 10, checksum Bit7 e o resto zerado.
pub fn gravacao_de_debounce(q: &Quadro) -> bool {
    q[0] == debounce::CMD_GRAVAR && debounce::quadro(q[1]).as_ref() == Some(q)
}

/// Resposta de `8F` do modelo suportado, fora do modo de atualização.
pub fn modelo_certo(r: &Quadro) -> bool {
    let i = Identificacao::ler(r);
    r[0] == CMD_IDENTIFICACAO && i.id == ID_SUPORTADO && !i.bootloader
}

/// Porta de um canal aberto. Acompanha as trocas para saber se o teclado do
/// outro lado é o certo.
pub struct Guarda {
    sem_fio: bool,
    ultimo: u8,
    /// Só no receptor: a próxima resposta buscada é a da identificação.
    perguntou: bool,
    confirmado: bool,
    /// Páginas que faltam da macro ou das cores preparadas.
    paginas: VecDeque<Quadro>,
    /// A primeira já saiu.
    no_meio: bool,
}

impl Guarda {
    pub fn nova(sem_fio: bool) -> Self {
        Self { sem_fio, ultimo: 0, perguntou: false, confirmado: false, paginas: VecDeque::new(), no_meio: false }
    }

    /// Confere uma macro inteira. Só depois disso as páginas dela passam, em ordem e
    /// uma vez cada. A que o app não sabe criar precisa estar salva no disco.
    pub fn preparar_macro(&mut self, indice: u8, m: &MacroCrua, salva: Option<&MacroSalva>) -> bool {
        self.abandonar_paginas();
        let pode = match m.forma() {
            Forma::Vazia | Forma::Editavel(_) => true,
            Forma::Preservada { .. } => salva.is_some_and(|s| s.e_de(indice, m)),
            Forma::Intocavel => false,
        };
        let Some(paginas) = m.quadros(indice).filter(|_| pode && !self.sem_fio) else { return false };
        self.paginas = paginas.into();
        true
    }

    /// O mesmo para as cores de um padrão, que o receptor também aceita.
    pub fn preparar_cores(&mut self, padrao: u8, c: &Cores) -> bool {
        self.abandonar_paginas();
        let Some(paginas) = cores::quadros(padrao, c) else { return false };
        self.paginas = paginas.into();
        true
    }

    /// As páginas que faltam deixam de passar, e os outros comandos voltam.
    pub fn abandonar_paginas(&mut self) {
        self.paginas.clear();
        self.no_meio = false;
    }

    fn liberar_pagina(&mut self, q: &Quadro) -> bool {
        // Pelo receptor o teclado pode sumir entre duas páginas, e voltar outro.
        let certo = self.confirmado || self.no_meio && !self.sem_fio;
        if self.paginas.front() != Some(q) || !certo {
            return false;
        }
        self.paginas.pop_front();
        self.no_meio = !self.paginas.is_empty();
        self.confirmado &= self.sem_fio;
        self.ultimo = q[0];
        true
    }

    /// Verdadeiro se o quadro pode ser enviado agora. Pelo cabo, cada identificação
    /// vale para uma única gravação: repetir exige perguntar de novo quem está lá.
    /// Pelo receptor, vale até o canal fechar ou o teclado sumir do rádio.
    pub fn liberar(&mut self, q: &Quadro) -> bool {
        if let macros::CMD_GRAVAR | cores::CMD_GRAVAR = q[0] {
            return self.liberar_pagina(q);
        }
        if self.no_meio && !(self.sem_fio && comando_do_receptor(q)) {
            return false;
        }
        let grava = gravacao_de_luz(q)
            || gravacao_de_perfil(q)
            || gravacao_de_sono(q)
            || gravacao_de_debounce(q)
            || gravacao_de_tecla(q) && !(self.sem_fio && tecla::de_macro(&[q[8], q[9], q[10], q[11]]).is_some());
        if !(sem_gravar(q, self.sem_fio) || grava && self.confirmado) {
            return false;
        }
        if grava && !self.sem_fio || q[0] == CMD_IDENTIFICACAO {
            self.confirmado = false;
        }
        if !matches!(q[0], CMD_STATUS | CMD_BUSCAR_RESPOSTA) {
            self.perguntou = q[0] == CMD_IDENTIFICACAO;
        }
        self.ultimo = q[0];
        true
    }

    pub fn recebido(&mut self, r: &Quadro) {
        let respondida = match self.ultimo {
            CMD_STATUS if self.sem_fio => {
                if StatusReceptor::ler(r).is_some_and(|s| s.teclado_ausente()) {
                    self.confirmado = false;
                }
                false
            }
            CMD_BUSCAR_RESPOSTA => std::mem::take(&mut self.perguntou),
            // Pelo receptor, a resposta só vem com `FC`.
            ultimo => !self.sem_fio && ultimo == CMD_IDENTIFICACAO,
        };
        if respondida && r[0] == CMD_IDENTIFICACAO {
            self.confirmado = modelo_certo(r);
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use super::sem_gravar as permitido;
    use crate::originais::Originais;
    use crate::originais::testes::{apagar, caminho_de_teste};
    use crate::protocolo::macros::testes::{crua, toques, uma_vez};
    use crate::protocolo::quadro::{Checksum, montar};
    use crate::simulado::captura;

    fn gravacao(b: &[u8]) -> Quadro {
        montar(b[0], &b[1..], Checksum::Bit8)
    }
    fn identificada(sem_fio: bool, r: &Quadro) -> Guarda {
        let mut g = Guarda::nova(sem_fio);
        assert!(g.liberar(&com_soma(&[0x8F])));
        g.recebido(r);
        g
    }
    const IDENTICA: &[u8] = &[7, 1, 2, 4, 7, 0xFA, 0xFA, 0xFA];

    #[test]
    fn gravacao_so_pelo_cabo_e_com_o_modelo_confirmado() {
        let q = gravacao(IDENTICA);
        assert!(!Guarda::nova(false).liberar(&q), "sem identificação");
        assert!(!identificada(true, &captura("8F")).liberar(&q), "pelo receptor");
        let mut outro = captura("8F");
        outro[1] ^= 1;
        assert!(!identificada(false, &outro).liberar(&q), "outro modelo");
        let mut bootloader = captura("8F");
        bootloader[9] = 1;
        assert!(!identificada(false, &bootloader).liberar(&q), "modo de atualização");
        assert!(!identificada(false, &captura("87")).liberar(&q), "resposta de outro pedido");

        let mut g = identificada(false, &captura("8F"));
        assert!(g.liberar(&com_soma(&[0x87])), "ler no meio não atrapalha");
        g.recebido(&captura("87"));
        assert!(g.liberar(&q));
        assert!(!g.liberar(&q), "cada identificação vale uma gravação");
    }

    #[test]
    fn gravacao_da_principal_confere_cada_campo() {
        for b in [IDENTICA, &[7, 3, 0, 0, 8], &[7, 4, 4, 4, 0x37], &[7, 22, 2, 4, 0x24], &[7, 1, 2, 4, 3]] {
            assert!(gravacao_de_luz(&gravacao(b)), "{b:02X?}");
        }
        for b in [
            &[7, 0, 2, 4, 7][..], // modo
            &[7, 20, 2, 4, 7],
            &[7, 25, 2, 4, 7],
            &[7, 1, 5, 4, 7],    // velocidade
            &[7, 1, 2, 5, 7],    // brilho
            &[7, 1, 2, 4, 0x17], // opção
            &[7, 4, 2, 4, 0x07],
            &[7, 24, 2, 4, 0x27],
            &[7, 1, 2, 4, 9], // cor
            &[7, 3, 2, 4, 7],
            &[7, 13, 2, 4, 7],
            &[7, 22, 2, 4, 7],
        ] {
            assert!(!gravacao_de_luz(&gravacao(b)), "{b:02X?}");
        }
    }

    #[test]
    fn gravacao_da_lateral_confere_cada_campo() {
        let branco = [0xFA, 0xFF, 0xFA];
        let com = |b: [u8; 4], rgb: [u8; 3]| gravacao(&[&[8][..], &b, &rgb].concat());
        for b in [[4, 3, 4, 7], [1, 0, 0, 8], [3, 3, 4, 8], [5, 1, 4, 3]] {
            assert!(gravacao_de_luz(&com(b, [0xFF; 3])), "{b:02X?}");
        }
        assert!(gravacao_de_luz(&com([0, 0, 0, 8], branco)));
        for b in [[6, 3, 4, 7], [4, 4, 4, 7], [4, 3, 5, 7], [4, 3, 4, 0x17], [4, 3, 4, 9], [3, 3, 4, 7], [0, 0, 1, 8], [0, 1, 0, 8], [0, 0, 0, 7]]
        {
            assert!(!gravacao_de_luz(&com(b, branco)), "{b:02X?}");
        }
        assert!(!gravacao_de_luz(&com([0, 0, 0, 8], [0; 3])), "desligar tem um único quadro");
    }

    #[test]
    fn gravacao_com_soma_errada_ou_sobra_nao_passa() {
        let boa = gravacao(IDENTICA);
        for i in 8..64 {
            let mut q = boa;
            q[i] ^= 1;
            assert!(!gravacao_de_luz(&q), "byte {i}");
        }
    }

    #[test]
    fn perfil_so_de_0_a_3_no_cabo_e_com_o_modelo_confirmado() {
        for p in 0..=255u8 {
            let q = com_soma(&[4, p]);
            assert_eq!(gravacao_de_perfil(&q), p < 4, "{p}");
            assert!(!Guarda::nova(false).liberar(&q), "sem identificação");
            assert!(!identificada(true, &captura("8F")).liberar(&q), "pelo receptor");
            let mut g = identificada(false, &captura("8F"));
            assert_eq!(g.liberar(&q), p < 4);
            assert!(!g.liberar(&q), "cada identificação vale uma gravação");
        }
        let mut outro = captura("8F");
        outro[1] ^= 1;
        assert!(!identificada(false, &outro).liberar(&com_soma(&[4, 1])), "outro modelo");
        for i in 2..64 {
            let mut q = com_soma(&[4, 1]);
            q[i] ^= 1;
            assert!(!gravacao_de_perfil(&q), "byte {i}");
        }
        assert!(!gravacao_de_perfil(&com_soma(&[4, 1, 1])), "sobra com a soma certa");
        assert!(!gravacao_de_perfil(&gravacao(&[4, 1])), "checksum na posição das luzes");
    }

    #[test]
    fn tecla_so_uma_por_vez_no_cabo_e_com_o_modelo_confirmado() {
        let boa = com_soma(&[0x0A, 1, 90, 0, 0, 1, 0, 0, 0, 0, 0x29, 0]);
        assert!(gravacao_de_tecla(&boa));
        assert!(!Guarda::nova(false).liberar(&boa), "sem identificação");
        assert!(!identificada(true, &captura("8F")).liberar(&boa), "pelo receptor");
        let mut outro = captura("8F");
        outro[1] ^= 1;
        assert!(!identificada(false, &outro).liberar(&boa), "outro modelo");
        let mut g = identificada(false, &captura("8F"));
        assert!(g.liberar(&boa));
        assert!(!g.liberar(&boa), "cada identificação vale uma gravação");
        for i in 0..64 {
            let mut q = boa;
            q[i] ^= 0x80;
            assert!(!gravacao_de_tecla(&q), "byte {i}");
        }
        for (ruim, motivo) in [
            (&[0x0A, 4, 90, 0, 0, 1, 0, 0, 0, 0, 0x29, 0][..], "perfil"),
            (&[0x0A, 1, 0xFF, 0, 0, 1, 0, 0, 0, 0, 0x29, 0], "perfil inteiro"),
            (&[0x0A, 1, 0xFF, 0, 56, 0, 0, 0, 0, 0, 0x29, 0], "página do perfil inteiro"),
            (&[0x0A, 1, 10, 0, 0, 1, 0, 0, 0, 0, 0x29, 0], "posição sem tecla"),
            (&[0x0A, 1, 77, 0, 0, 1, 0, 0, 0, 0, 0x29, 0], "a Fn"),
            (&[0x0A, 1, 90, 0, 0, 1, 0, 0, 9, 3, 0, 0], "macro de tipo desconhecido"),
            (&[0x0A, 1, 90, 0, 0, 1, 0, 0, 9, 0, 16, 0], "macro depois da última"),
            (&[0x0A, 1, 90, 0, 0, 1, 0, 0, 9, 0, 0, 1], "macro com sobra"),
            (&[0x0A, 1, 77, 0, 0, 1, 0, 0, 9, 0, 0, 0], "macro na Fn"),
            (&[0x0A, 1, 77, 0, 0, 1, 0, 0, 0, 0xE0, 6, 0], "combinação na Fn"),
            (&[0x0A, 1, 90, 0, 0, 1, 0, 0, 0, 0xE0, 0, 6], "combinação com buraco"),
            (&[0x0A, 1, 90, 0, 0, 1, 0, 0, 0, 0xE7, 6, 0], "combinação fora da lista"),
            (&[0x0A, 1, 90, 0, 0, 0, 0, 0, 0, 0, 0x29, 0], "byte 5"),
            (&[0x0A, 1, 90, 0, 0, 1, 0, 0, 0, 0, 0x29, 0, 1], "sobra"),
        ] {
            assert!(!gravacao_de_tecla(&com_soma(ruim)), "{motivo}");
            assert!(!identificada(false, &captura("8F")).liberar(&com_soma(ruim)), "{motivo}");
        }
    }

    #[test]
    fn tecla_com_macro_dos_tres_tipos_e_16_indices() {
        let site = com_soma(&[0x0A, 0, 0x5A, 0, 0, 1, 0, 0, 9, 0, 0, 0]);
        assert_eq!(site[7], 0x9A);
        for (tipo, indice) in [(0, 0), (1, 0), (2, 15)] {
            assert!(gravacao_de_tecla(&com_soma(&[0x0A, 0, 0x5A, 0, 0, 1, 0, 0, 9, tipo, indice, 0])));
        }
    }

    fn longa() -> MacroCrua {
        macros::montar(&uma_vez(toques(30, 10))).unwrap()
    }

    #[test]
    fn macro_so_passa_preparada_em_ordem_e_com_o_modelo_confirmado() {
        let q = longa().quadros(0).unwrap();
        assert_eq!(q.len(), 3);
        assert!(!identificada(false, &captura("8F")).liberar(&q[0]), "sem preparar");
        let mut g = Guarda::nova(false);
        assert!(g.preparar_macro(0, &longa(), None));
        assert!(!g.liberar(&q[0]), "sem identificação");
        assert!(!identificada(true, &captura("8F")).preparar_macro(0, &longa(), None), "pelo receptor");
        let mut outro = captura("8F");
        outro[1] ^= 1;
        let mut g = identificada(false, &outro);
        assert!(g.preparar_macro(0, &longa(), None) && !g.liberar(&q[0]), "outro modelo");

        let mut g = identificada(false, &captura("8F"));
        assert!(g.preparar_macro(0, &longa(), None));
        assert!(!g.liberar(&q[1]), "fora de ordem");
        assert!(g.liberar(&q[0]));
        for (outra, motivo) in [
            (q[0], "repetida"),
            (q[2], "pulou uma"),
            (longa().quadros(1).unwrap()[1], "outro índice"),
            (com_soma(&[0x8F]), "leitura no meio"),
            (com_soma(&[4, 1]), "outra gravação"),
        ] {
            assert!(!g.liberar(&outra), "{motivo}");
        }
        for i in 0..64 {
            let mut ruim = q[1];
            ruim[i] ^= 1;
            assert!(!g.liberar(&ruim), "byte {i}");
        }
        assert!(g.liberar(&q[1]) && g.liberar(&q[2]));
        assert!(!g.liberar(&q[2]), "acabou");
        assert!(g.liberar(&com_soma(&[0x8F])), "volta a ler");
        g.recebido(&captura("8F"));
        assert!(!g.liberar(&q[0]), "cada preparo vale uma macro");
        assert!(g.preparar_macro(0, &longa(), None) && g.liberar(&q[0]));
        g.abandonar_paginas();
        assert!(!g.liberar(&q[1]), "abandonada");
        assert!(g.preparar_macro(0, &longa(), None) && !g.liberar(&q[0]), "a identificação já foi usada");
        assert!(g.liberar(&com_soma(&[0x8F])));
    }

    #[test]
    fn cores_so_passam_preparadas_em_ordem_e_com_o_modelo_confirmado() {
        let c = [9; 384];
        let q = cores::quadros(4, &c).unwrap();
        let status = com_soma(&[CMD_STATUS]);
        assert!(!identificada(false, &captura("8F")).liberar(&q[0]), "sem preparar");
        assert!(!Guarda::nova(false).preparar_cores(5, &c), "padrão que não existe");
        let mut g = Guarda::nova(false);
        assert!(g.preparar_cores(4, &c) && !g.liberar(&q[0]), "sem identificação");

        let mut g = identificada(false, &captura("8F"));
        assert!(g.preparar_cores(4, &c) && !g.liberar(&q[1]) && g.liberar(&q[0]));
        for outra in [q[0], q[2], cores::quadros(3, &c).unwrap()[1], com_soma(&[0x8F]), com_soma(&[4, 1]), status] {
            assert!(!g.liberar(&outra), "{:02X?}", &outra[..8]);
        }
        assert!(q[1..].iter().all(|p| g.liberar(p)) && !g.liberar(&q[6]));

        // Pelo receptor, só os comandos dele passam no meio, e o teclado não pode sumir.
        let mut g = Guarda::nova(true);
        let mut buscar = [0; 64];
        buscar[0] = CMD_BUSCAR_RESPOSTA;
        assert!(g.liberar(&com_soma(&[0x8F])) && g.liberar(&buscar));
        g.recebido(&captura("8F"));
        assert!(g.preparar_cores(4, &c) && g.liberar(&q[0]) && g.liberar(&status) && g.liberar(&buscar));
        assert!(!g.liberar(&com_soma(&[0x8F])) && !g.liberar(&com_soma(&[4, 1])));
        assert!(g.liberar(&q[1]) && g.liberar(&status));
        g.confirmado = false;
        assert!(!g.liberar(&q[2]), "sumiu do rádio");
    }

    #[test]
    fn macro_que_o_app_nao_cria_so_passa_se_for_a_original() {
        let c = caminho_de_teste();
        let movimento = crua(&[1, 0, 0xF9, 5, 1, 1]);
        let mut o = Originais::abrir(c.clone());
        o.macros.guardar_original(ID_SUPORTADO, 0, &movimento).unwrap();
        let salva = o.macros.original(ID_SUPORTADO, 0);
        let mut g = Guarda::nova(false);
        assert!(!g.preparar_macro(0, &movimento, None));
        assert!(!g.preparar_macro(1, &movimento, salva.as_ref()), "de outro índice");
        assert!(!g.preparar_macro(0, &crua(&[1, 0, 0xF9, 5, 1, 2]), salva.as_ref()), "outra macro");
        assert!(g.preparar_macro(0, &movimento, salva.as_ref()));
        assert!(!g.preparar_macro(0, &crua(&[7; 256]), None), "sem fim");
        assert!(!g.preparar_macro(16, &longa(), None), "índice");
        assert!(g.preparar_macro(0, &MacroCrua::vazia(), None), "limpar é barrado no monitor");
        apagar(&c);
    }

    #[test]
    fn sono_so_no_cabo_e_com_tempos_dentro_da_faixa() {
        let boa = com_soma(&[0x11, 0, 0, 0, 0, 0, 0, 0, 0x78, 0, 0x78, 0, 0x84, 3, 0x58, 2]);
        assert!(!Guarda::nova(false).liberar(&boa), "sem identificação");
        assert!(!identificada(true, &captura("8F")).liberar(&boa), "pelo receptor");
        let mut g = identificada(false, &captura("8F"));
        assert!(g.liberar(&boa));
        assert!(!g.liberar(&boa), "cada identificação vale uma gravação");
        for i in (0..8).chain(16..64) {
            let mut q = boa;
            q[i] ^= 0x40;
            assert!(!gravacao_de_sono(&q), "byte {i}");
        }
        for (ruim, motivo) in [
            (&[0x11][..], "só zeros"),
            (&[0x11, 0, 0, 0, 0, 0, 0, 0, 0x78, 0, 0x78, 0, 9, 0, 0x58, 2], "Bluetooth profundo curto demais"),
            (&[0x11, 0, 0, 0, 0, 0, 0, 0, 0x78, 0, 0x78, 0, 0x84, 3, 0, 0], "2,4G profundo zerado"),
            (&[0x11, 0, 0, 0, 0, 0, 0, 0, 0xFF, 0xFF, 0x78, 0, 0x84, 3, 0x58, 2], "leve longo demais"),
            (&[0x11, 1, 0, 0, 0, 0, 0, 0, 0x78, 0, 0x78, 0, 0x84, 3, 0x58, 2], "byte 1"),
        ] {
            assert!(!identificada(false, &captura("8F")).liberar(&com_soma(ruim)), "{motivo}");
        }
    }

    #[test]
    fn debounce_so_com_o_quadro_exato() {
        let boa = com_soma(&[6, 3]);
        for sem_fio in [false, true] {
            assert!(!Guarda::nova(sem_fio).liberar(&boa), "sem identificação");
        }
        let mut g = identificada(false, &captura("8F"));
        assert!(g.liberar(&boa));
        assert!(!g.liberar(&boa), "cada identificação vale uma gravação");
        for i in 0..64 {
            let mut q = boa;
            q[i] ^= 0x40;
            assert!(!gravacao_de_debounce(&q), "byte {i}");
        }
        for v in [0, 11, 255] {
            assert!(!identificada(false, &captura("8F")).liberar(&com_soma(&[6, v])), "{v}");
        }
    }

    #[test]
    fn nenhuma_outra_gravacao_passa_mesmo_com_o_modelo_confirmado() {
        for c in (0..0x80u8).chain([0xBA, 0xC5, 0xF8, 0xFE]) {
            for q in [com_soma(&[c]), gravacao(&[c]), cru(&[c])] {
                if gravacao_de_perfil(&q) {
                    continue; // 04 00: o perfil 1, conferido em outro teste
                }
                assert!(!identificada(false, &captura("8F")).liberar(&q), "{c:02X}");
            }
        }
    }

    #[test]
    fn pelo_receptor_so_depois_da_resposta_buscada_e_sem_macros() {
        let luz = gravacao(IDENTICA);
        let tecla = com_soma(&[0x0A, 1, 90, 0, 0, 1, 0, 0, 0, 0, 0x29, 0]);
        let presente = cru(&[1, 50, 0, 0, 1, 1, 1]);
        let mut g = Guarda::nova(true);
        // Uma resposta que já estava lá, buscada antes do pedido, não vale.
        assert!(g.liberar(&cru(&[0xFC])));
        g.recebido(&captura("8F"));
        assert!(!g.liberar(&luz));
        assert!(g.liberar(&com_soma(&[0x8F])));
        g.recebido(&captura("8F"));
        assert!(!g.liberar(&luz), "lida sem buscar");
        let confirmar = |g: &mut Guarda| {
            for (q, r) in [(com_soma(&[0x8F]), presente), (cru(&[0xF7]), presente), (cru(&[0xFC]), captura("8F"))] {
                assert!(g.liberar(&q));
                g.recebido(&r);
            }
        };
        confirmar(&mut g);
        assert!(g.liberar(&luz) && g.liberar(&com_soma(&[4, 1])) && g.liberar(&tecla), "vale para as seguintes");
        assert!(!g.liberar(&com_soma(&[0x0A, 1, 90, 0, 0, 1, 0, 0, 9, 0, 0, 0])), "tecla de macro");
        assert!(!g.preparar_macro(0, &longa(), None));
        for ausente in [cru(&[0, 50, 0, 1, 1, 1, 1]), cru(&[0, 0, 0, 0, 0, 1, 0])] {
            confirmar(&mut g);
            assert!(g.liberar(&cru(&[0xF7])));
            g.recebido(&ausente);
            assert!(!g.liberar(&luz), "sumiu do rádio");
        }
        let mut outro = captura("8F");
        outro[1] ^= 1;
        assert!(g.liberar(&com_soma(&[0x8F])) && g.liberar(&cru(&[0xFC])));
        g.recebido(&outro);
        assert!(!g.liberar(&luz), "outro modelo");
    }

    fn cru(b: &[u8]) -> Quadro {
        let mut q = [0u8; 64];
        q[..b.len()].copy_from_slice(b);
        q
    }
    fn com_soma(b: &[u8]) -> Quadro {
        montar(b[0], &b[1..], Checksum::Bit7)
    }

    #[test]
    fn so_passam_os_comandos_listados() {
        // 8B só com zeros é a leitura da macro 0, página 0.
        let leituras = [0x80, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8B, 0x8F, 0x91, 0x97];
        for c in 0..=255u8 {
            let q = com_soma(&[c]);
            assert_eq!(permitido(&q, false), leituras.contains(&c), "cabo {c:02X}");
            assert_eq!(permitido(&q, true), leituras.contains(&c) || c == 0xF7, "receptor {c:02X}");
            assert!(!permitido(&cru(&[c]), false), "sem soma {c:02X}");
            assert_eq!(permitido(&cru(&[c]), true), c == 0xF7 || c == 0xFC, "receptor sem soma {c:02X}");
        }
    }

    #[test]
    fn receptor_so_seleciona_o_teclado() {
        assert!(permitido(&cru(&[0xF6, 0x0A]), true));
        assert!(!permitido(&cru(&[0xF6, 0x05]), true));
        assert!(!permitido(&cru(&[0xF6, 0x0A, 1]), true));
        assert!(!permitido(&cru(&[0xF6, 0x0A]), false));
    }

    #[test]
    fn leituras_paginadas_respeitam_os_limites() {
        for q in [&[0x8A, 3, 0xFF, 7][..], &[0x8B, 15, 3], &[0x8C, 4, 0xFF, 5], &[0x90, 1, 1, 0xFF, 7]] {
            assert!(permitido(&com_soma(q), false), "{q:02X?}");
        }
        for q in [
            &[0x8A, 4, 0xFF, 0][..],
            &[0x8A, 0, 0xFF, 8],
            &[0x8A, 0, 3, 0],
            &[0x8B, 16, 0],
            &[0x8B, 0, 4],
            &[0x8B, 0, 0xFF, 0],
            &[0x8B, 0, 0, 1],
            &[0x8C, 5, 0xFF, 0],
            &[0x8C, 0, 0xFF, 6],
            &[0x90, 2, 0, 0xFF, 0],
            &[0x90, 0, 2, 0xFF, 0],
            &[0x90, 0, 0, 0xFF, 8],
        ] {
            assert!(!permitido(&com_soma(q), false), "{q:02X?}");
        }
    }

    #[test]
    fn dados_inesperados_e_soma_errada_nao_passam() {
        assert!(!permitido(&com_soma(&[0x87, 1]), false));
        assert!(!permitido(&com_soma(&[0x8F, 0, 0, 0, 0, 0, 0, 0, 1]), false));
        let mut q = com_soma(&[0x8F]);
        q[7] ^= 1;
        assert!(!permitido(&q, false));
    }
}
