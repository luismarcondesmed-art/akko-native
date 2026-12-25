import { GRUPOS, codigosPorGrupo, nomeDaParte, textoFuncao } from "../teclas/funcoes";
import type { Evento, Macro } from "../teclado/tipos";

// O que é uma macro e como mudá-la sem que ela deixe de valer. Regras em docs/contratos/F17.md.

export const BYTES = 218;
/** Vale para as repetições e para cada espera, em ms. */
export const MAXIMO = 65535;
/** Espera de quem é posta à mão. */
export const PADRAO = 50;
export const VAZIA: Macro = { repeticoes: 1, eventos: [] };

const hex = (n: number) => n.toString(16).toUpperCase().padStart(2, "0");
const ehMouse = (codigo: number) => codigo >= 0xf0;
export const nomeDoCodigo = (codigo: number) => (ehMouse(codigo) ? textoFuncao(`0100${hex(codigo)}00`) : nomeDaParte(`0000${hex(codigo)}00`));
export const cabeEmMacro = (c: number) => (c >= 0x04 && c <= 0x65) || (c >= 0x87 && c <= 0x8b) || (c >= 0xe0 && c <= 0xe7) || (c >= 0xf0 && c <= 0xf4);
/** Para pôr à mão, nos mesmos grupos do módulo Teclas. */
export const INSERIVEIS = GRUPOS.map((g) => ({ ...g, teclas: codigosPorGrupo(g.id).filter(({ codigo }) => cabeEmMacro(codigo)) })).filter((g) => g.teclas.length);
export const SEGURAVEIS = [{ codigo: 0xe0, nome: "Ctrl" }, { codigo: 0xe1, nome: "Shift" }, { codigo: 0xe2, nome: "Alt" }, { codigo: 0xe3, nome: "Win" }];

export const bytesDe = (eventos: Evento[]) => eventos.reduce((n, e) => n + (e.atraso <= 127 ? 2 : 4), 0);
export const duracaoDe = ({ repeticoes, eventos }: Macro) => repeticoes * eventos.reduce((n, e) => n + e.atraso, 0);
export const toquesDe = (eventos: Evento[]) => eventos.filter((e) => e.aperta).length;
export const mesma = (a: Macro, b: Macro) =>
  a.repeticoes === b.repeticoes && a.eventos.length === b.eventos.length
  && a.eventos.every((e, i) => e.codigo === b.eventos[i].codigo && e.aperta === b.eventos[i].aperta && e.atraso === b.eventos[i].atraso);

/** O que se vê e se escolhe na sequência: um toque inteiro, ou só um apertar ou soltar. */
export interface Passo {
  /** Posição do primeiro evento. */
  em: number;
  tipo: "toque" | "aperta" | "solta";
  codigo: number;
  /** Quanto fica embaixo; só em "toque". */
  segura: number;
  /** Até o passo seguinte. */
  espera: number;
}

export function passosDe(eventos: Evento[]): Passo[] {
  const passos: Passo[] = [];
  for (let i = 0; i < eventos.length; i++) {
    const { codigo, aperta, atraso } = eventos[i];
    const seguinte = eventos[i + 1];
    if (aperta && seguinte && !seguinte.aperta && seguinte.codigo === codigo) {
      passos.push({ em: i++, tipo: "toque", codigo, segura: atraso, espera: seguinte.atraso });
    } else passos.push({ em: i, tipo: aperta ? "aperta" : "solta", codigo, segura: 0, espera: atraso });
  }
  return passos;
}
export const fimDo = (p: Passo) => p.em + (p.tipo === "toque" ? 2 : 1);

/** Um apertar sai com o seu soltar: nada fica preso. */
export function tirar(eventos: Evento[], p: Passo): Evento[] {
  const par = p.tipo === "toque" ? p.em + 1
    : p.tipo === "aperta" ? eventos.findIndex((e, i) => i > p.em && e.codigo === p.codigo)
      : eventos.reduce((achado, e, i) => (i < p.em && e.codigo === p.codigo ? i : achado), -1);
  return eventos.filter((_, i) => i !== p.em && i !== par);
}

/** Um toque, com outras teclas seguradas em volta. `null`: uma delas já está apertada ali. */
export function inserir(eventos: Evento[], em: number, seguradas: number[], codigo: number): Evento[] | null {
  const codigos = [...seguradas.filter((c) => c !== codigo), codigo];
  const embaixo = new Set<number>();
  eventos.slice(0, em).forEach((e) => (e.aperta ? embaixo.add(e.codigo) : embaixo.delete(e.codigo)));
  if (codigos.some((c) => embaixo.has(c))) return null;
  const novos = [...codigos.map((c) => ({ codigo: c, aperta: true })), ...[...codigos].reverse().map((c) => ({ codigo: c, aperta: false }))];
  return [...eventos.slice(0, em), ...novos.map((e) => ({ ...e, atraso: PADRAO })), ...eventos.slice(em)];
}

export function mudarTempos(eventos: Evento[], p: Passo, segura: number, espera: number): Evento[] {
  return eventos.map((e, i) => (i === fimDo(p) - 1 ? { ...e, atraso: espera } : i === p.em ? { ...e, atraso: segura } : e));
}
/** Os tempos deste passo em todos. Só um toque diz por quanto tempo segurar. */
export function igualarTempos(eventos: Evento[], modelo: Passo): Evento[] {
  return passosDe(eventos).reduce((es, p) => mudarTempos(es, p, modelo.tipo === "toque" ? modelo.segura : p.segura, modelo.espera), eventos);
}

/** Um apertar ou soltar que chegou durante a captura. */
export interface Sinal {
  codigo: number;
  aperta: boolean;
  em: number;
}

export const comTempos = (sinais: Sinal[]): Evento[] =>
  sinais.map(({ codigo, aperta, em }, i) => {
    const seguinte = sinais[i + 1];
    return { codigo, aperta, atraso: seguinte ? Math.min(MAXIMO, Math.max(1, Math.round(seguinte.em - em))) : PADRAO };
  });

/**
 * A captura parou com teclas embaixo. As do fim, sem nada depois, são as que a pararam (o Alt de
 * Alt+Tab) ou não terminaram: saem. As que seguravam outras são soltas no fim.
 */
export function fechar(sinais: Sinal[]): Evento[] {
  const presas = new Set<number>();
  sinais.forEach((s) => (s.aperta ? presas.add(s.codigo) : presas.delete(s.codigo)));
  let fim = sinais.length;
  while (fim > 0 && sinais[fim - 1].aperta) presas.delete(sinais[--fim].codigo);
  return [...comTempos(sinais.slice(0, fim)), ...[...presas].reverse().map((codigo) => ({ codigo, aperta: false, atraso: PADRAO }))];
}
