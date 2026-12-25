import { duracao, resumoLuz } from "../teclado/textos";
import type { Nota } from "../gravacao";
import type { ErroCopia, OperacaoCopia, Resumo, Valores } from "../teclado/tipos";

// Contrato em docs/contratos/F24.md.

const data = new Intl.DateTimeFormat("pt-BR", { day: "numeric", month: "short", year: "numeric", hour: "2-digit", minute: "2-digit", second: "2-digit" });
export const textoData = (ms: number) => data.format(ms).replace(/ de /g, " ").replace(".", "");

/** Nomes e textos que vêm de um arquivo: sem caracteres que invertem ou escondem texto, e nunca longos demais. */
export function curto(texto: string, maximo = 160): string {
  const limpo = texto.slice(0, 2 * maximo).replace(/[\p{Cc}\p{Cf}\p{Zl}\p{Zp}]+/gu, " ").trim();
  return limpo.length > maximo || texto.length > 2 * maximo ? `${limpo.slice(0, maximo).trimEnd()}…` : limpo;
}

const semExtensao = (arquivo: string) => arquivo.replace(/\.json$/i, "");
/** O nome que o app dá já é a data; só um nome dado pela pessoa vale a pena mostrar. */
const DO_APP = /^Akko 5087 V3 \d{4}-\d\d-\d\d \d\dh\d\dm\d\d$/;
export const nomeDado = (arquivo: string) => (DO_APP.test(semExtensao(arquivo)) ? null : curto(semExtensao(arquivo), 80));
export const nomeCopia = (r: Resumo) => nomeDado(r.arquivo) ?? textoData(r.criadaEm);

export const quantos = (n: number, um: string, varios: string) => `${n} ${n === 1 ? um : varios}`;

const NOMES: Record<string, string> = {
  luzPrincipal: "Luz das teclas", luzLateral: "Luz lateral", sono: "Tempo até dormir", opcoes: "Opções", debounce: "Resposta das teclas",
  perfil: "Perfil ativo", taxaDeResposta: "Taxa de resposta", sistemaAutomatico: "Sistema automático",
};
const NUMERADOS: Record<string, (n: string) => string> = {
  teclas: (n) => `Teclas do perfil ${n}`,
  fnWindows: (n) => `Fn no Windows, camada ${n}`,
  fnMac: (n) => `Fn no Mac, camada ${n}`,
  // O teclado conta de 0; a tela, de 1.
  macro: (n) => `Macro ${+n + 1}`,
  cores: (n) => `Cores por tecla, padrão ${n}`,
};
export function nomeItem(item: string): string {
  const [, base, n] = /^(\D+)(\d*)$/.exec(item) ?? [];
  return NOMES[item] ?? NUMERADOS[base]?.(n) ?? item;
}

const NUMERO_DA_MACRO = /^macro(\d+)$/;
/** "Opções; Macros 1, 2, 4 a 15": macros seguidas viram uma faixa. */
export function nomesItens(itens: string[]): string {
  const nomes = itens.filter((i) => !NUMERO_DA_MACRO.test(i)).map(nomeItem);
  const faixas: [number, number][] = [];
  for (const i of itens) {
    const n = Number(NUMERO_DA_MACRO.exec(i)?.[1] ?? NaN) + 1;
    if (Number.isNaN(n)) continue;
    const ultima = faixas[faixas.length - 1];
    if (ultima?.[1] === n - 1) ultima[1] = n;
    else faixas.push([n, n]);
  }
  const macros = faixas.map(([de, ate]) => (de === ate ? `${de}` : `${de} a ${ate}`)).join(", ");
  return [...nomes, ...(macros ? [`${/\D/.test(macros) ? "Macros" : "Macro"} ${macros}`] : [])].join("; ");
}

const SISTEMAS = ["Windows", "Mac", "iOS", "Android"];
/** Um ajuste em uma frase. `null`: não há o que mostrar. */
export function textoValor(item: string, v: Valores): string | null {
  switch (item) {
    case "luzPrincipal":
    case "luzLateral":
      return v[item] && resumoLuz(v[item]);
    case "sono":
      return v.sono && [
        `2,4 GHz: leve ${duracao(v.sono.radioLeve)}, profundo ${duracao(v.sono.radioProfundo)}`,
        `Bluetooth: leve ${duracao(v.sono.bluetoothLeve)}, profundo ${duracao(v.sono.bluetoothProfundo)}`,
      ].join(". ");
    case "opcoes":
      return v.opcoes && [
        SISTEMAS[v.opcoes.sistema] ?? `sistema não reconhecido (${v.opcoes.sistema})`,
        `camada Fn ${v.opcoes.camadaFn + 1}`,
        v.opcoes.trocaWasd ? "WASD trocado com as setas" : "WASD normal",
      ].join(", ");
    case "debounce":
      return v.debounce === null ? null : String(v.debounce);
    case "perfil":
      return v.perfil && String(v.perfil.numero);
    default:
      return null;
  }
}

const NOME_OPERACAO: Record<OperacaoCopia, { fazendo: string; cancelada: string; nada: string }> = {
  criar: { fazendo: "Lendo o teclado inteiro para a cópia", cancelada: "Cópia cancelada.", nada: "Nada foi salvo." },
  comparar: { fazendo: "Lendo o teclado inteiro para comparar", cancelada: "Comparação cancelada.", nada: "Nada foi comparado." },
};
export const textoAndamento = (o: OperacaoCopia) => NOME_OPERACAO[o].fazendo;

export const comPonto = (t: string) => `${curto(t, 300).replace(/\.$/, "")}.`;
const ehErroCopia = (e: unknown): e is ErroCopia => typeof e === "object" && e !== null && "tipo" in e;

export function textoErroCopia(e: unknown): string {
  if (!ehErroCopia(e)) return comPonto(e instanceof Error ? e.message : String(e));
  switch (e.tipo) {
    case "bloqueada":
      return e.motivo === "lendo" ? "O app ainda está lendo o teclado. Tente de novo em um instante." : "Ligue o teclado pelo cabo USB e tente de novo.";
    case "emAndamento":
      return "O app já está lendo o teclado para outra cópia. Espere ou cancele.";
    case "interrompida":
      return e.caboSaiu ? "O cabo saiu durante a leitura. Ligue de novo e repita." : comPonto(e.mensagem);
    case "cancelada":
      return "Cancelada.";
    case "arquivo":
      return `O Windows não deixou usar o arquivo ou a pasta. ${comPonto(e.mensagem)}`;
    case "recusada":
      return comPonto(e.motivo);
  }
}

export function notaDaCopia(e: unknown, o: OperacaoCopia): Nota {
  const { cancelada, nada } = NOME_OPERACAO[o];
  if (ehErroCopia(e) && e.tipo === "cancelada") return { texto: `${cancelada} ${nada}` };
  return { texto: `${nada} ${textoErroCopia(e)}`, falha: true };
}
