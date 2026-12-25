import matriz from "../../docs/dados/matriz-3095.json";
import { LEGENDA } from "../teclado/legenda";

// Nome de cada função que uma tecla pode ter. O que o app aceita gravar vem do
// catálogo do backend (docs/contratos/F12.md); aqui só está como chamar.

export type GrupoDeFuncao = "letras" | "edicao" | "especiais" | "numerico" | "midia" | "programas" | "mouse" | "macros";
export const GRUPOS: { id: GrupoDeFuncao; nome: string }[] = [
  { id: "letras", nome: "Letras e sinais" },
  { id: "edicao", nome: "Edição e setas" },
  { id: "especiais", nome: "Ctrl, Shift e F1 a F12" },
  { id: "numerico", nome: "Numérico" },
  { id: "midia", nome: "Mídia e brilho" },
  { id: "programas", nome: "Programas" },
  { id: "mouse", nome: "Mouse" },
  { id: "macros", nome: "Macros" },
];

interface Nome {
  nome: string;
  /** Cabe na frente da tecla, no desenho. */
  curto: string;
  /** Outras palavras que levam a ela na busca. */
  termos: string;
  grupo: GrupoDeFuncao;
}

const NOMES = new Map<string, Nome>();
const dar = (valor: string, grupo: GrupoDeFuncao, nome: string, curto = nome, termos = "") => NOMES.set(valor, { nome, curto, termos, grupo });
const hex = (n: number) => n.toString(16).toUpperCase().padStart(2, "0");
/** Tecla comum, pelo código HID. */
const tecla = (uso: number, ...resto: [GrupoDeFuncao, string, string?, string?]) => dar(`0000${hex(uso)}00`, ...resto);

for (let i = 0; i < 26; i++) tecla(0x04 + i, "letras", String.fromCharCode(65 + i));
for (let i = 1; i <= 10; i++) tecla(0x1d + i, "letras", String(i % 10));
tecla(0x2d, "letras", "-", "-", "hífen traço menos");
tecla(0x2e, "letras", "=", "=", "igual");
tecla(0x2f, "letras", "[", "[", "colchete");
tecla(0x30, "letras", "]", "]", "colchete");
tecla(0x31, "letras", "\\", "\\", "barra invertida");
tecla(0x33, "letras", ";", ";", "ponto e vírgula");
tecla(0x34, "letras", "'", "'", "aspas apóstrofo");
tecla(0x35, "letras", "`", "`", "crase acento til");
tecla(0x36, "letras", ",", ",", "vírgula");
tecla(0x37, "letras", ".", ".", "ponto");
tecla(0x38, "letras", "/", "/", "barra");

tecla(0x28, "edicao", "Enter", "Enter", "entrar");
tecla(0x29, "edicao", "Esc", "Esc", "escape");
tecla(0x2a, "edicao", "Backspace", "Backsp.", "apagar");
tecla(0x2b, "edicao", "Tab");
tecla(0x2c, "edicao", "Espaço", "Espaço", "space");
tecla(0x49, "edicao", "Insert", "Ins");
tecla(0x4c, "edicao", "Delete", "Del", "apagar excluir");
tecla(0x4a, "edicao", "Home", "Home", "início");
tecla(0x4d, "edicao", "End", "End", "fim");
tecla(0x4b, "edicao", "Page Up", "PgUp", "pgup página acima");
tecla(0x4e, "edicao", "Page Down", "PgDn", "pgdn página abaixo");
tecla(0x52, "edicao", "Seta para cima", "↑", "up");
tecla(0x51, "edicao", "Seta para baixo", "↓", "down");
tecla(0x50, "edicao", "Seta para a esquerda", "←", "left");
tecla(0x4f, "edicao", "Seta para a direita", "→", "right");

for (const [base, lado] of [[0xe0, "esquerdo"], [0xe4, "direito"]] as const) {
  tecla(base, "especiais", `Ctrl ${lado}`, "Ctrl", "control");
  tecla(base + 1, "especiais", `Shift ${lado}`, "Shift");
  tecla(base + 2, "especiais", `Alt ${lado}`, "Alt", base === 0xe4 ? "altgr" : "");
  tecla(base + 3, "especiais", `Win ${lado}`, "Win", "windows");
}
tecla(0x39, "especiais", "Caps Lock", "Caps", "maiúsculas");
tecla(0x46, "especiais", "Print Screen", "Print", "prtsc captura");
tecla(0x47, "especiais", "Scroll Lock", "Scroll");
tecla(0x48, "especiais", "Pause", "Pause", "break");
tecla(0x65, "especiais", "Menu", "Menu", "contexto aplicativo");
for (let i = 1; i <= 12; i++) tecla(0x39 + i, "especiais", `F${i}`);
dar("0A010000", "especiais", "Fn");
dar("00000000", "especiais", "Nada", "Nada", "desativar desativada desligar");

tecla(0x53, "numerico", "Num Lock", "NumLk");
for (let i = 1; i <= 10; i++) tecla(0x58 + i, "numerico", `Num ${i % 10}`, undefined, "numérico");
for (const [uso, sinal, termos] of [[0x54, "/", "dividir"], [0x55, "*", "vezes"], [0x56, "-", "menos"], [0x57, "+", "mais"], [0x63, ".", "ponto"]] as const) {
  tecla(uso, "numerico", `Num ${sinal}`, undefined, `numérico ${termos}`);
}
tecla(0x58, "numerico", "Num Enter", "NumEnt", "numérico");
// Teclas que este teclado não tem, mas outros têm.
tecla(0x87, "numerico", "/ ? do ABNT2", "/ ?", "barra interrogação internacional");
tecla(0x64, "numerico", "\\ | do ABNT2", "\\ |", "barra invertida internacional");
tecla(0x32, "numerico", "# do ISO", "#", "cerquilha internacional");
tecla(0x88, "numerico", "Kana", "Kana", "japonês internacional");
tecla(0x89, "numerico", "Iene", "¥", "japonês internacional");
tecla(0x8a, "numerico", "Henkan", "Henk.", "japonês internacional");
tecla(0x8b, "numerico", "Muhenkan", "Muhen.", "japonês internacional");

dar("0300CD00", "midia", "Tocar ou pausar", "Tocar", "play música");
dar("0300B600", "midia", "Faixa anterior", "Ant.", "música voltar");
dar("0300B500", "midia", "Próxima faixa", "Próx.", "música avançar");
dar("0300B700", "midia", "Parar", "Parar", "stop música");
dar("0300E200", "midia", "Mudo", "Mudo", "mute som volume");
dar("0300EA00", "midia", "Volume menos", "Vol −", "som diminuir abaixar");
dar("0300E900", "midia", "Volume mais", "Vol +", "som aumentar");
dar("03008301", "midia", "Abrir o player", "Player", "música");
dar("03007000", "midia", "Brilho da tela menos", "Tela −", "monitor diminuir");
dar("03006F00", "midia", "Brilho da tela mais", "Tela +", "monitor aumentar");

dar("03009201", "programas", "Calculadora", "Calc.");
dar("03008A01", "programas", "E-mail", "E-mail", "email correio");
dar("03009401", "programas", "Meu computador", "PC", "este computador arquivos");
dar("03002102", "programas", "Busca", "Busca", "pesquisar procurar");
dar("03002302", "programas", "Página inicial", "Início", "navegador home");
dar("03002702", "programas", "Atualizar página", "Atual.", "navegador recarregar");

dar("0100F000", "mouse", "Botão esquerdo", "M esq.", "clique mouse");
dar("0100F100", "mouse", "Botão direito", "M dir.", "clique mouse");
dar("0100F200", "mouse", "Botão do meio", "M meio", "clique roda mouse");
dar("0100F300", "mouse", "Botão voltar", "M volta", "mouse");
dar("0100F400", "mouse", "Botão avançar", "M avan.", "mouse");

/** O site grava uma tecla sozinha no segundo byte; o app e a fábrica, no terceiro. É a mesma função. */
export const normal = (valor: string) => valor.toUpperCase().replace(/^00([^0].|0[^0])0000$/, "0000$100");
export const iguais = (a: string, b: string) => normal(a) === normal(b);
/** Duas ou três teclas diferentes, sem buraco: "00E00600" é Ctrl+C. */
export function ehCombinacao(valor: string, combinaveis: number[]): boolean {
  const [tipo, ...usos] = (valor.match(/../g) ?? []).map((x) => parseInt(x, 16));
  const teclas = usos[2] === 0 ? usos.slice(0, 2) : usos;
  return tipo === 0 && teclas.every((u, i) => combinaveis.includes(u) && teclas.indexOf(u) === i);
}
export const NADA = "00000000";

/** O que entra numa combinação, cada uma como função: "00E00600" são "0000E000" e "00000600". */
export const separar = (combinacao: string) => (combinacao.match(/../g) ?? []).slice(1).filter((u) => u !== "00").map((u) => `0000${u.toUpperCase()}00`);
export const juntar = (partes: string[]) => `00${partes.map((p) => normal(p).slice(4, 6)).join("").padEnd(6, "0")}`;
const ehModificador = (parte: string) => normal(parte) >= "0000E000";
/** Ctrl, Shift, Alt e Win vêm antes: depois da letra, ela seria digitada sozinha. */
export const comModificadoresAntes = (partes: string[]) => [...partes.filter(ehModificador), ...partes.filter((p) => !ehModificador(p))];

/** O lado só entra no nome quando é o menos comum. */
const nomeJunto = (n: Nome) => (n.nome.endsWith(" direito") ? n.nome : n.curto);
export const nomeDaParte = (valor: string) => {
  const n = NOMES.get(normal(valor));
  return n ? nomeJunto(n) : valor;
};

/** Teclas e botões do mouse, pelo código que uma macro usa. */
export const codigosPorGrupo = (grupo: GrupoDeFuncao) =>
  [...NOMES].filter(([v, n]) => n.grupo === grupo && /^(0000|0100)..00$/.test(v) && v !== NADA).map(([v, n]) => ({ codigo: parseInt(v.slice(4, 6), 16), nome: n.nome }));

/** Como a tecla toca a macro. O 0 é o comum e não aparece no nome. */
export const TIPOS_DE_MACRO = ["", "liga e desliga", "enquanto aperta"];
export const valorDaMacro = (indice: number, tipo: number) => `090${tipo}${hex(indice)}00`;
/** `null`: a função não é uma macro que o app conhece. */
export function macroDaFuncao(valor: string): { indice: number; tipo: number } | null {
  const [, tipo, indice] = /^090([0-2])(0.)00$/.exec(valor.toUpperCase()) ?? [];
  return tipo ? { tipo: +tipo, indice: parseInt(indice, 16) } : null;
}

/** Letras que cabem na menor tecla. */
const CABE = 8;

function decifrar(valor: string): { nome: string; curto: string; artigo?: string } {
  const v = normal(valor);
  const conhecida = NOMES.get(v);
  if (conhecida) return conhecida;
  const b = v.match(/../g) ?? [];
  if (b[0] === "09") {
    const tipo = TIPOS_DE_MACRO[parseInt(b[1], 16)];
    return { nome: `macro ${parseInt(b[2], 16) + 1}${tipo ? ` (${tipo})` : ""}`, curto: "Macro", artigo: "a " };
  }
  const partes = b.slice(1).filter((x) => x !== "00").map((x) => NOMES.get(`0000${x}00`));
  if (b[0] === "00" && partes.every((p) => p !== undefined)) {
    const curto = partes.map((p) => p.curto).join("+");
    const nome = partes.map(nomeJunto).join("+");
    return { nome, curto: curto.length > CABE ? "Combin." : curto, artigo: "a combinação " };
  }
  return { nome: `função ${v}`, curto: "?" };
}
/** Sozinha, numa lista. */
export const textoFuncao = (valor: string) => decifrar(valor).nome;
/** No meio de uma frase. */
export const nomeFuncao = (valor: string) => {
  const { nome, curto, artigo = "" } = decifrar(valor);
  return curto === "?" ? `algo que o app não conhece (${normal(valor)})` : artigo + nome;
};
export const legendaFuncao = (valor: string) => decifrar(valor).curto;
export const grupoDaFuncao = (valor: string): GrupoDeFuncao => NOMES.get(normal(valor))?.grupo ?? (valor.startsWith("09") ? "macros" : "programas");

const simples = (t: string) => t.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase().trim();
/** A ordem em que as funções aparecem é a desta lista, não a dos códigos. */
const ORDEM = new Map([...NOMES.keys()].map((v, i) => [v, i]));
const posicao = (valor: string) => ORDEM.get(normal(valor)) ?? ORDEM.size;
export const emOrdem = <T extends { valor: string }>(funcoes: T[]) => [...funcoes].sort((a, b) => posicao(a.valor) - posicao(b.valor));

export function procurar<T extends { valor: string }>(funcoes: T[], busca: string): T[] {
  const b = simples(busca);
  const peso = ({ valor }: T) => {
    const n = NOMES.get(normal(valor));
    const nome = simples(n?.nome ?? nomeFuncao(valor));
    if ([nome, simples(n?.curto ?? ""), simples(n?.termos ?? "")].includes(b)) return 0;
    if (nome.startsWith(b)) return 1;
    return ` ${nome} ${simples(n?.termos ?? "")}`.includes(b.length > 1 ? b : ` ${b}`) ? 2 : 3;
  };
  return funcoes.map((f) => ({ f, p: peso(f) })).filter(({ p }) => p < 3).sort((x, y) => x.p - y.p).map(({ f }) => f);
}

const SETAS: Record<string, string> = { Up: "Seta para cima", Down: "Seta para baixo", Left: "Seta para a esquerda", Right: "Seta para a direita", Space: "Espaço" };
/** O nome que está na tecla, com o lado quando há duas iguais. */
const nomeNaTecla = (tecla: string) =>
  (SETAS[tecla] ?? (LEGENDA[tecla] || tecla)) + (/^[LR](Shift|Ctrl|Alt|Win)$/.test(tecla) ? (tecla[0] === "L" ? " esquerdo" : " direito") : "");
/** Só as posições que têm tecla neste teclado. */
export const TECLAS = new Map(matriz.teclas.map((t) => [t.indice, nomeNaTecla(t.tecla)]));
export const nomeTecla = (indice: number) => TECLAS.get(indice) ?? `posição ${indice}`;
/** Fora de uma lista, uma letra sozinha não diz que é uma tecla. */
export const tituloDaTecla = (indice: number) => {
  const nome = nomeTecla(indice);
  return nome.length === 1 ? `Tecla ${nome}` : nome;
};
