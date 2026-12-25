// Só para desenvolver no navegador comum: as cópias e as respostas do disco.
import matriz from "../../docs/dados/matriz-3095.json";
import type { Comparacao, Copia, ErroCopia, ItemDaCopia, Resumo, Valores } from "../teclado/tipos";

/** Como o disco e a leitura completa respondem. */
export const COPIAS = ["Três cópias", "Nenhuma", "Pasta sem acesso", "Cabo sai", "Teclado para", "Disco cheio", "Leitura com falhas", "Muitas cópias", "Devagar", "Só fora do desenho"];

export const ITENS = [
  "perfil", "luzPrincipal", "luzLateral", "sono", "opcoes", "debounce", "taxaDeResposta", "sistemaAutomatico",
  ...[1, 2, 3, 4].map((n) => `teclas${n}`), "fnWindows1", "fnWindows2", "fnMac1", "fnMac2",
  ...Array.from({ length: 16 }, (_, i) => `macro${i}`), ...[1, 2, 3, 4, 5].map((n) => `cores${n}`),
];
export const PASTA = "C:\\Users\\Pessoa\\OneDrive\\Documentos\\Akko Native\\Cópias";
const ECO = "A resposta é igual ao pedido: pode ser zero ou nenhum valor";
const MACRO = "Ainda não se sabe se este teclado informa certo as macros depois da primeira";

export function resumo(arquivo: string, criadaEm: number, mais: Partial<Resumo> = {}): Resumo {
  const faltando = mais.faltando ?? [];
  return { arquivo, criadaEm, app: "0.1.0", teclado: { id: 3095, modelo: "5087 V3", firmware: "1.09" }, perfil: 1, completa: !faltando.length, faltando, ...mais };
}
const dia = (d: number, h: number, m: number) => new Date(2026, 11, d, h, m, 9).getTime();
export const GUARDADAS: Resumo[] = [
  resumo("Akko 5087 V3 2026-12-23 14h05m09.json", dia(23, 14, 5)),
  resumo("Antes de mexer nas macros do trabalho.json", dia(22, 21, 40), { perfil: null, faltando: ["perfil", "luzLateral", "macro3", "macro18"] }),
  resumo("Akko 5087 V3 2026-12-20 09h12m09.json", dia(20, 9, 12), { perfil: 3, teclado: { id: 3095, modelo: "5087 V3", firmware: "1.07" } }),
];
export const RECUSADAS = [
  { arquivo: "Akko 5087 V3 2026-12-19 08h00m09.json", motivo: "O arquivo está estragado: a soma de conferência não bate" },
  { arquivo: "lista de compras.json", motivo: "Não é uma cópia do Akko Native" },
];

const PADRAO = matriz.matrizPadraoHex.toUpperCase().match(/.{8}/g)!;
const MOTIVOS: Record<string, string> = {
  macro18: "Uma tecla usa esta macro, mas o app só lê as 16 primeiras",
  perfil: "O teclado repetiu o pedido 84 em vez de responder",
};
const motivoDe = (item: string) => MOTIVOS[item] ?? "O teclado não respondeu a tempo";

export function abrir(r: Resumo, agora: Valores): Copia {
  const falta = (i: string) => r.faltando.includes(i);
  const itens = [...new Set([...ITENS, ...r.faltando])].map((item): ItemDaCopia => {
    if (falta(item)) return { item, situacao: "faltando", motivo: motivoDe(item), ressalva: null };
    const vazio = /^macro[1-9]|^cores[2-5]|^fn.*2$/.test(item);
    const ressalva = ["opcoes", "sistemaAutomatico"].includes(item) ? ECO : /^macro[1-9]/.test(item) ? MACRO
      : item === "taxaDeResposta" ? "Valor duvidoso: o site da Akko não mostra a taxa neste modelo" : null;
    return { item, situacao: vazio ? "vazio" : "lido", motivo: null, ressalva };
  });
  const valores: Valores = {
    ...agora,
    perfil: r.perfil === null ? null : { numero: r.perfil },
    luzPrincipal: { modo: 11, nome: "Caleidoscópio", opcao: { codigo: 0, nome: "para fora" }, brilho: 4, velocidade: 2, velocidadeMax: 4, cor: { tipo: "fixa", hex: "#7700FF" } },
    luzLateral: falta("luzLateral") ? null : agora.luzLateral,
  };
  return { resumo: r, itens, valores, teclas: { teclas1: PADRAO }, cores: {} };
}

/** A de outro firmware é igual ao teclado; a incompleta não tem diferenças; as outras têm de tudo. */
export function comparar(r: Resumo, agora: Valores, soFora = false): Comparacao {
  const outroFirmware = r.teclado.firmware !== "1.09";
  const base = { resumo: r, outroFirmware, atual: agora };
  type Item = Comparacao["itens"][number];
  const com = (item: string, mais: Partial<Item> = {}): Item => ({ item, resultado: "igual", motivo: null, posicoes: [], ...mais });
  if (outroFirmware) return { ...base, igual: true, copia: agora, itens: ITENS.map((i) => com(i)) };
  if (!r.completa) {
    const itens = [...new Set([...ITENS, ...r.faltando])].map((i) => com(i, r.faltando.includes(i)
      ? { resultado: "naoComparado", motivo: `Falta na cópia. ${motivoDe(i)}` } : {}));
    return { ...base, igual: false, copia: { ...agora, perfil: null, luzLateral: null }, itens };
  }
  const tecla = (indice: number, atual: string) => ({ indice, copia: PADRAO[indice], atual });
  const mudadas: Record<string, Item["posicoes"]> = {
    teclas1: soFora ? [tecla(47, "0E000500")] : [tecla(8, "00001A00"), tecla(4, "00000000"), tecla(72, "09000200"), tecla(66, "00E00600"), tecla(47, "0E000500")],
    cores1: soFora ? [] : matriz.teclas.map((t, i) => ({ indice: t.indice, copia: "#000000", atual: i % 2 ? "#00FFFF" : "#FF5500" })),
  };
  const itens = ITENS.map((i) => com(i, mudadas[i]?.length ? { resultado: "diferente", posicoes: mudadas[i] }
    : ["luzPrincipal", "sono", "macro0"].includes(i) ? { resultado: "diferente" } : {}));
  return { ...base, igual: false, itens, copia: { ...abrir(r, agora).valores, sono: { ...agora.sono!, radioLeve: 300 } } };
}

export const FALHAS: Record<string, ErroCopia> = {
  "Cabo sai": { tipo: "interrompida", caboSaiu: true, mensagem: "O teclado saiu do cabo durante a leitura" },
  "Teclado para": { tipo: "interrompida", caboSaiu: false, mensagem: "O teclado parou de responder" },
  "Disco cheio": { tipo: "arquivo", mensagem: `${PASTA}: não há espaço suficiente no disco` },
  "Pasta sem acesso": { tipo: "arquivo", mensagem: `${PASTA}: acesso negado` },
};
