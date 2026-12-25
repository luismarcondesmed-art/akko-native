import matriz from "../../docs/dados/matriz-3095.json";
import { NADA, iguais, nomeTecla, normal, separar } from "../teclas/funcoes";

// O Windows entrega a função que o teclado enviou, não a tecla que foi apertada.
// Aqui se volta da função às teclas que podem tê-la enviado.

/** Função de cada posição, como em `Teclas.valores`. */
export type Mapa = (indice: number) => string;
const FABRICA = new Map(matriz.teclas.map((t) => [t.indice, t.padrao]));
export const mapaDe = (valores: string[] | null): Mapa => (i) => normal((valores ? valores[i] : FABRICA.get(i)) ?? NADA);

/** A tecla não faz o que está escrito nela. */
export const mudada = (indice: number, mapa: Mapa) => !iguais(mapa(indice), FABRICA.get(indice) ?? NADA);

const VALORES: Record<string, string[]> = {};
const uso = (codigo: string, n: number) => (VALORES[codigo] ??= []).push(`0000${n.toString(16).toUpperCase().padStart(2, "0")}00`);
for (let i = 0; i < 26; i++) uso(`Key${String.fromCharCode(65 + i)}`, 0x04 + i);
for (let i = 1; i <= 10; i++) {
  uso(`Digit${i % 10}`, 0x1d + i);
  uso(`Numpad${i % 10}`, 0x58 + i);
}
for (let i = 1; i <= 12; i++) uso(`F${i}`, 0x39 + i);
// Em sequência, a partir do primeiro código HID.
for (const [primeiro, codigos] of [
  [0x28, "Enter Escape Backspace Tab Space Minus Equal BracketLeft BracketRight Backslash Backslash Semicolon Quote Backquote Comma Period Slash CapsLock"],
  [0x46, "PrintScreen ScrollLock Pause Insert Home PageUp Delete End PageDown ArrowRight ArrowLeft ArrowDown ArrowUp NumLock NumpadDivide NumpadMultiply NumpadSubtract NumpadAdd NumpadEnter"],
  [0x63, "NumpadDecimal IntlBackslash ContextMenu"],
  [0x87, "IntlRo KanaMode IntlYen Convert NonConvert"],
  [0xe0, "ControlLeft ShiftLeft AltLeft MetaLeft ControlRight ShiftRight AltRight MetaRight"],
] as const) codigos.split(" ").forEach((c, i) => uso(c, primeiro + i));
// Estas nem sempre têm `code`: o nome em `key` também serve.
for (const [valor, nomes] of [
  ["0300CD00", "MediaPlayPause"], ["0300B600", "MediaTrackPrevious"], ["0300B500", "MediaTrackNext"], ["0300B700", "MediaStop"],
  ["0300E200", "AudioVolumeMute"], ["0300EA00", "AudioVolumeDown"], ["0300E900", "AudioVolumeUp"], ["03008301", "MediaSelect LaunchMediaPlayer"],
  ["03007000", "BrightnessDown"], ["03006F00", "BrightnessUp"], ["03009201", "LaunchApp2 LaunchApplication2 LaunchCalculator"],
  ["03008A01", "LaunchMail"], ["03009401", "LaunchApp1 LaunchApplication1 LaunchMyComputer"], ["03002102", "BrowserSearch"],
  ["03002302", "BrowserHome"], ["03002702", "BrowserRefresh"],
] as const) for (const nome of nomes.split(" ")) VALORES[nome] = [valor];

/** Vazio: tecla que o app não conhece. Mais de um: o Windows não diz qual das funções foi. */
export const valoresDoSinal = (code: string, key: string): string[] => VALORES[code] ?? VALORES[key] ?? [];

export const FN = 77;
/** Com Fn+W, cada uma pode enviar o que é da outra. */
const PAR = new Map([[14, 94], [9, 89], [15, 95], [21, 101]].flatMap(([a, b]) => [[a, b], [b, a]]));

export interface Leitura {
  mapa: Mapa;
  /** O mapa é o do perfil ativo, não o de fábrica. */
  lido: boolean;
  /** O mapa do perfil está a caminho: o de fábrica vale só até lá. */
  lendo: boolean;
  trocaWasd: boolean;
}

export const comMacro = (mapa: Mapa) => matriz.teclas.map((t) => t.indice).filter((i) => mapa(i).startsWith("09"));
/** Uma macro pode enviar qualquer coisa. Sem as funções gravadas, marca pela posição de fábrica, e a mesa avisa. */
export const daParaMarcar = ({ mapa, lendo }: Leitura) => !lendo && !comMacro(mapa).length;

/** Cada jeito de o teclado enviar isso: uma tecla, ou Fn com outra. A camada Fn é a de fábrica; o app não a lê aqui. */
export function origens(valores: string[], { mapa, trocaWasd }: Leitura): number[][] {
  const serve = (v: string) => valores.some((x) => iguais(x, v));
  const envia = (i: number) => serve(mapa(i)) || (trocaWasd && PAR.has(i) && serve(mapa(PAR.get(i)!)));
  return [
    ...matriz.teclas.filter((t) => envia(t.indice)).map((t) => [t.indice]),
    ...matriz.teclas.filter((t) => serve(t.fnPadrao)).map((t) => [FN, t.indice]),
  ];
}

const partesDe = (valor: string) => (valor.startsWith("00") ? separar(valor) : []);
export const combinacoes = ({ mapa }: Leitura) =>
  matriz.teclas.map((t) => ({ indice: t.indice, partes: partesDe(mapa(t.indice)) })).filter((c) => c.partes.length > 1);

/** "A, B e C". */
export const enumerar = (nomes: string[], ligacao: "e" | "ou") =>
  nomes.length < 2 ? nomes.join("") : `${nomes.slice(0, -1).join(", ")} ${ligacao} ${nomes[nomes.length - 1]}`;
const PONTUACAO: Record<string, string> = { ".": "ponto", ",": "vírgula" };
/** Numa frase, "Fn+." e "A, , e B" não se leem. */
export const nomeNaFrase = (indice: number) => PONTUACAO[nomeTecla(indice)] ?? nomeTecla(indice);
export const nomeDaOrigem = (teclas: number[]) => teclas.map(nomeNaFrase).join("+");

/** Win e Print Screen, que o Windows costuma usar antes do app. */
const DO_WINDOWS = ["0000E300", "0000E700", "00004600"];

/** Teclas que o teste não consegue confirmar, com o motivo. */
export function semConfirmacao(leitura: Leitura): { motivo: string; teclas: number[] }[] {
  const motivoDe = (i: number): string | null => {
    const v = leitura.mapa(i);
    const tipo = v.slice(0, 2);
    if (i === FN) return "Não chega ao Windows";
    if (v === NADA) return "Sem função, não envia nada";
    if (tipo === "03" || DO_WINDOWS.includes(v)) return "O Windows pode usar antes do app";
    if (tipo === "01") return "Clica como o mouse";
    if (tipo !== "00") return "Macro ou função que o app não acompanha";
    const partes = partesDe(v);
    const repetida = partes.length > 1 ? partes.every((p) => origens([p], leitura).length > 0) : origens([v], leitura).length > 1;
    return repetida ? "Outra tecla envia o mesmo" : null;
  };
  const grupos = new Map<string, number[]>();
  for (const { indice } of matriz.teclas) {
    const motivo = motivoDe(indice);
    if (motivo) grupos.set(motivo, [...(grupos.get(motivo) ?? []), indice]);
  }
  return [...grupos].map(([motivo, teclas]) => ({ motivo, teclas })).sort((a, b) => Number(b.teclas.includes(FN)) - Number(a.teclas.includes(FN)));
}
