// Espelho dos tipos de src-tauri/src/monitor.rs, monitor/{gravacao,copia,teclas}.rs, copia.rs, copia/arquivo.rs e protocolo/{leitura,luz,tecla}.rs.

export type Conexao =
  | { tipo: "procurando" | "semDispositivo" | "identificando" | "cabo" | "receptor" }
  | { tipo: "receptorSemTeclado"; detalhe: string | null }
  /** `null`: outro produto do fabricante, ao qual o app não envia nada. */
  | { tipo: "naoSuportado"; id: number | null }
  /** O receptor cai do USB quando o app fala com ele, e o app parou de tentar. `null`: não se sabe se está em um hub. */
  | { tipo: "portaInstavel"; emHub: boolean | null }
  | { tipo: "erro"; mensagem: string };

export type Cor =
  | { tipo: "arcoIris" }
  | { tipo: "fixa"; hex: string }
  | { tipo: "desconhecida"; codigo: number };

/** As que o app pode gravar. */
export type CorPedida = Exclude<Cor, { tipo: "desconhecida" }>;

export interface Luz {
  modo: number;
  nome: string | null;
  /** Direção ou variante do efeito. Nome `null`: código não reconhecido. */
  opcao: { codigo: number; nome: string | null } | null;
  brilho: number | null;
  velocidade: number | null;
  velocidadeMax: number;
  cor: Cor | null;
}

export type ItemLido =
  | "luzPrincipal"
  | "luzLateral"
  | "sono"
  | "perfil"
  | "opcoes"
  | "debounce"
  | "versaoRadio";

/** Segundos; 0 = nunca. */
export interface Sono {
  bluetoothLeve: number;
  radioLeve: number;
  bluetoothProfundo: number;
  radioProfundo: number;
}
/** O profundo do 2,4 GHz o app não muda. */
export type MudancaSono = Partial<Omit<Sono, "radioProfundo">>;

export interface Configuracao {
  luzPrincipal: Luz | null;
  luzLateral: Luz | null;
  sono: Sono | null;
  perfil: { numero: number } | null;
  opcoes: { sistema: number; camadaFn: number; trocaWasd: boolean; confirmado: boolean } | null;
  /** "Resposta das teclas" na tela, de 1 a 10. Unidade desconhecida. */
  debounce: number | null;
  versaoRadio: number | null;
  falhas: { item: ItemLido; motivo: string }[];
}

export type AlvoLuz = "principal" | "lateral";
/** Os que se desfazem sem dizer mais nada; as teclas têm comandos próprios. */
export type AlvoComVolta = AlvoLuz | "sono" | "debounce";
export type Alvo = AlvoComVolta | "perfil" | "tecla" | "cores" | "macro";

export type MotivoBloqueio = "naoLiberada" | "semTeclado" | "soPeloCabo" | "lendo";

export interface Gravacao {
  /** `null`: pode gravar algo. Para um controle, vale `bloqueioPorAlvo`. */
  bloqueio: MotivoBloqueio | null;
  /** `null`: pode gravar agora, na ligação em uso. */
  bloqueioPorAlvo: Record<Alvo, MotivoBloqueio | null>;
  /** O que o app grava em cada ligação, esteja ela em uso ou não. */
  porConexao: { cabo: Alvo[]; receptor: Alvo[] };
  /** Pelo cabo. Sem `"macro"`: ela se libera por índice, em `macrosLiberadas`. */
  liberadas: Alvo[];
  emAndamento: Alvo[];
  /** F14: o app grava combinações, então desfazer e original valem para elas. */
  combinacoesLiberadas: boolean;
  /** Índices, de 0 a 15. */
  macrosLiberadas: number[];
  limparLiberado: boolean;
  /** F18: 0 toca as vezes gravadas, 1 liga e desliga, 2 repete enquanto a tecla está apertada. */
  tiposDeMacroLiberados: number[];
  podeDesfazer: AlvoComVolta[];
  /** `null`: o app nunca gravou isso. */
  original: Record<AlvoLuz, Luz | null> & { sono: Sono | null; debounce: number | null };
}

export type OperacaoCopia = "criar" | "comparar";
export interface Progresso {
  operacao: OperacaoCopia;
  feitos: number;
  total: number;
}

/** Funções das teclas de um perfil, em 4 bytes hexadecimais: "00002900". */
export interface Teclas {
  perfil: number;
  /** 128, por índice da matriz, inclusive as que o app não conhece. */
  valores: string[];
  /** Índices. Só os que o app consegue mesmo gravar. */
  podeDesfazer: number[];
  podeVoltar: number[];
  /** Antes da primeira mudança pelo app, por índice. */
  originais: Record<string, string>;
}

export interface CatalogoTeclas {
  /** Fixa: a função dela não pode ser trocada. */
  posicoes: { indice: number; fabrica: string; fixa: boolean }[];
  /** `id` nulo: tecla comum. */
  funcoes: { valor: string; grupo: "tecla" | "midia" | "atalhos" | "mouse" | "fn" | "macro" | "desativada"; id: string | null }[];
  /** Códigos HID que podem entrar numa combinação. */
  combinaveis: number[];
}

/** `codigo`: tecla (HID) ou botão do mouse (F0 a F4). `atraso`: ms até o evento seguinte, nunca 0. */
export interface Evento {
  codigo: number;
  aperta: boolean;
  atraso: number;
}
export interface Macro {
  repeticoes: number;
  eventos: Evento[];
}
/** Uma tecla que toca a macro. `onde`: "teclas1", "fnWindows1"… */
export interface UsoDeMacro {
  onde: string;
  indice: number;
  tipo: number;
}
export interface ItemDeMacro {
  situacao: "vazia" | "naoSeSabe" | "editavel" | "preservada" | "intocavel" | "incompleta";
  /** Só em "editavel". */
  macro: Macro | null;
  /** Dos eventos, de 218. */
  bytes: number;
  nome: string | null;
  usos: UsoDeMacro[];
  podeDesfazer: boolean;
  podeVoltar: boolean;
}
export interface Macros {
  /** 16. */
  itens: ItemDeMacro[];
  /** Falso: alguma tecla não foi lida e pode usar qualquer uma delas. */
  usosCompletos: boolean;
  /** Só enquanto as páginas são enviadas. */
  progresso: { indice: number; pagina: number; paginas: number } | null;
}

/** Cor de cada tecla em um dos cinco padrões. */
export interface Cores {
  /** De 1 a 5. */
  padrao: number;
  /** 128, por índice da matriz: "#0A64FF". */
  valores: string[];
  podeDesfazer: boolean;
  podeVoltar: boolean;
}

export type FaltaDaCopia = "nenhuma" | "incompleta" | "antiga";

export interface Estado {
  revisao: number;
  conexao: Conexao;
  lendo: boolean;
  receptorPresente: boolean;
  teclado: { id: number; modelo: string; firmware: string } | null;
  bateria: { percentual: number; atual: boolean } | null;
  configuracao: Configuracao | null;
  lidoEm: number | null;
  gravacao: Gravacao;
  /** Leitura completa em curso, para criar ou comparar uma cópia. */
  copia: Progresso | null;
  /** `null`: ainda não lidas. Some quando o painel é relido. */
  teclas: Teclas | null;
  cores: Cores | null;
  /** Também somem quando o painel é relido. */
  macros: Macros | null;
  /** `feitos` volta a zero quando a leitura recomeça. */
  leituraDasMacros: { feitos: number; total: number } | null;
}

export const ESTADO_INICIAL: Estado = {
  revisao: 0,
  conexao: { tipo: "procurando" },
  lendo: false,
  receptorPresente: false,
  teclado: null,
  bateria: null,
  configuracao: null,
  lidoEm: null,
  gravacao: {
    bloqueio: "semTeclado",
    bloqueioPorAlvo: { principal: "semTeclado", lateral: "semTeclado", perfil: "semTeclado", tecla: "semTeclado", sono: "semTeclado", debounce: "semTeclado", cores: "semTeclado", macro: "semTeclado" },
    porConexao: { cabo: [], receptor: [] },
    liberadas: [],
    emAndamento: [],
    combinacoesLiberadas: false,
    macrosLiberadas: [],
    limparLiberado: false,
    tiposDeMacroLiberados: [],
    podeDesfazer: [],
    original: { principal: null, lateral: null, sono: null, debounce: null },
  },
  copia: null,
  teclas: null,
  cores: null,
  macros: null,
  leituraDasMacros: null,
};

export interface MudancaLuz {
  modo?: number;
  opcao?: number;
  brilho?: number;
  /** Maior é mais rápido. */
  velocidade?: number;
  cor?: CorPedida;
}

export interface Efeito {
  modo: number;
  nome: string;
  velocidade: boolean;
  cor: boolean;
  /** Falso: depende de uma função própria; só aparece se já estiver no teclado. */
  escolhivel: boolean;
  opcoes: { codigo: number; nome: string }[];
}

export interface CatalogoDaLuz {
  efeitos: Efeito[];
  velocidadeMax: number;
  brilhoMax: number;
}

export type Catalogo = Record<AlvoLuz, CatalogoDaLuz>;

/** `false`: o teclado já estava assim. */
export interface ResultadoGravacao {
  gravou: boolean;
}

/** Com que os comandos de gravação rejeitam. */
export type ErroGravacao =
  // Nada foi gravado:
  | { tipo: "bloqueada"; motivo: NonNullable<Gravacao["bloqueio"]> }
  | { tipo: "recusado"; motivo: string }
  | { tipo: "semResposta" | "originalNaoSalvo"; mensagem: string }
  | { tipo: "semVolta" | "mudouNoTeclado" }
  | { tipo: "semCopia"; motivo: FaltaDaCopia; /** `null`: a cópia que falta é a de uma macro. */ perfil: number | null }
  | { tipo: "macroEmUso"; usos: UsoDeMacro[] }
  | { tipo: "macroPendente"; indice: number }
  | { tipo: "perfilInativo"; ativo: number }
  /** Só pelo receptor. `enviado`: não se sabe se ele recebeu; sem isso, nada saiu. */
  | { tipo: "tecladoDormiu"; enviado: boolean }
  // Foi enviado:
  | { tipo: "naoConferiu"; lido: Luz | Sono | { debounce: number } | { coresDiferentes: number } | { numero: number } | { valor: string; outras: number[]; macroMudou?: boolean } }
  | { tipo: "incerto"; caboSaiu: boolean; /** Só pelo receptor. */ causa: "receptorCaiu" | "caboLigado" | null; mensagem: string };

export interface Resumo {
  /** Só o nome, sem a pasta. */
  arquivo: string;
  criadaEm: number;
  app: string;
  teclado: { id: number; modelo: string; firmware: string };
  /** O ativo na hora. `null`: não foi lido. */
  perfil: number | null;
  completa: boolean;
  faltando: string[];
}

export interface ListaDeCopias {
  pasta: string;
  /** Da mais nova para a mais antiga. */
  copias: Resumo[];
  recusadas: { arquivo: string; motivo: string }[];
}

export type Valores = Pick<Configuracao, "luzPrincipal" | "luzLateral" | "sono" | "opcoes" | "perfil" | "debounce">;

export interface ItemDaCopia {
  item: string;
  situacao: "lido" | "vazio" | "faltando";
  motivo: string | null;
  ressalva: string | null;
}

export interface Copia {
  resumo: Resumo;
  itens: ItemDaCopia[];
  valores: Valores;
  teclas: Record<string, string[]>;
  cores: Record<string, string[]>;
}

export interface ItemComparado {
  item: string;
  resultado: "igual" | "diferente" | "naoComparado";
  motivo: string | null;
  /** Teclas, camadas Fn e cores. O índice é o da matriz. */
  posicoes: { indice: number; copia: string; atual: string }[];
}

export interface Comparacao {
  resumo: Resumo;
  outroFirmware: boolean;
  /** Só se tudo foi comparado e nada difere. */
  igual: boolean;
  copia: Valores;
  atual: Valores;
  itens: ItemComparado[];
}

export type ErroCopia =
  | { tipo: "bloqueada"; motivo: NonNullable<Gravacao["bloqueio"]> }
  | { tipo: "emAndamento" | "cancelada" }
  | { tipo: "interrompida"; caboSaiu: boolean; mensagem: string }
  | { tipo: "arquivo"; mensagem: string }
  | { tipo: "recusada"; motivo: string };

/** De onde a interface recebe o estado: o app ou o simulador de desenvolvimento. */
export interface Fonte {
  acompanhar(aoMudar: (e: Estado) => void): Promise<() => void>;
  reler(): Promise<void>;
  /** Não acessa o teclado. */
  catalogo(): Promise<Catalogo>;
  /** Só os campos mudados. Rejeita com `ErroGravacao`. */
  gravarLuz(alvo: AlvoLuz, mudanca: MudancaLuz): Promise<ResultadoGravacao>;
  /** De 1 a 4. Responde depois de reler o teclado. */
  gravarPerfil(numero: number): Promise<ResultadoGravacao>;
  /** Em segundos, múltiplos de 60. */
  gravarSono(mudanca: MudancaSono): Promise<ResultadoGravacao>;
  /** De 1, a mais rápida, a 10. */
  gravarDebounce(valor: number): Promise<ResultadoGravacao>;
  desfazer(alvo: AlvoComVolta): Promise<ResultadoGravacao>;
  voltarAoOriginal(alvo: AlvoComVolta): Promise<ResultadoGravacao>;
  /** Não acessa o teclado. */
  catalogoTeclas(): Promise<CatalogoTeclas>;
  /** As teclas chegam pelo estado. Em todos, `perfil` vai de 1 a 4. */
  lerTeclas(perfil: number): Promise<void>;
  /** Só no perfil ativo. `restaurar`: de fábrica; `voltar`: antes da primeira mudança pelo app. */
  gravarTecla(perfil: number, indice: number, valor: string): Promise<ResultadoGravacao>;
  desfazerTecla(perfil: number, indice: number): Promise<ResultadoGravacao>;
  restaurarTecla(perfil: number, indice: number): Promise<ResultadoGravacao>;
  voltarTeclaAoOriginal(perfil: number, indice: number): Promise<ResultadoGravacao>;
  /** As cores chegam pelo estado. Em todos, `padrao` vai de 1 a 5. */
  lerCores(padrao: number): Promise<void>;
  /** Só as teclas que mudam, por índice. */
  gravarCores(padrao: number, cores: Record<string, string>): Promise<ResultadoGravacao>;
  desfazerCores(padrao: number): Promise<ResultadoGravacao>;
  voltarCoresAoOriginal(padrao: number): Promise<ResultadoGravacao>;
  /** Responde quando a leitura termina; as macros chegam pelo estado. Em todos, `indice` vai de 0 a 15. */
  lerMacros(): Promise<void>;
  gravarMacro(indice: number, macro: Macro, cienteDoRisco: boolean): Promise<ResultadoGravacao>;
  /** Só em "incompleta"; ali, desfazer volta à anterior. */
  gravarMacroDeNovo(indice: number): Promise<ResultadoGravacao>;
  desfazerMacro(indice: number): Promise<ResultadoGravacao>;
  voltarMacroAoOriginal(indice: number): Promise<ResultadoGravacao>;
  limparMacro(indice: number): Promise<ResultadoGravacao>;
  /** Não acessa o teclado. Vazio apaga. */
  nomearMacro(indice: number, nome: string): Promise<void>;
  /** As de cópia rejeitam com `ErroCopia`. Listar e abrir não precisam do teclado. */
  criarCopia(): Promise<Resumo>;
  compararCopia(arquivo: string): Promise<Comparacao>;
  /** Quem criou ou comparou recebe "cancelada". */
  cancelarCopia(): Promise<void>;
  listarCopias(): Promise<ListaDeCopias>;
  abrirCopia(arquivo: string): Promise<Copia>;
}
