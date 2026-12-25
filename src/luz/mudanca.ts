import type { AlvoLuz, CatalogoDaLuz, Cor, Luz, MudancaLuz } from "../teclado/tipos";

// Prévia do que o backend fará com um pedido (regras em docs/contratos/F07.md). Serve só
// para desenhar: quem monta e valida os bytes é o Rust, e vale o que ele relê.

/** O que o teclado esquece e o backend devolve ao trocar de efeito. */
export interface Memoria {
  cor: Cor;
  velocidade: number | null;
  acesa: Pick<Luz, "brilho" | "velocidade" | "cor">;
}

const ARCO_IRIS: Cor = { tipo: "arcoIris" };
export const MEMORIA_INICIAL: Memoria = {
  cor: ARCO_IRIS,
  velocidade: null,
  acesa: { brilho: 4, velocidade: 1, cor: ARCO_IRIS },
};

export const desligada = (l: Pick<Luz, "nome">) => l.nome === "Desligada";
const conhecida = (c: Cor | null) => (c && c.tipo !== "desconhecida" ? c : null);

export function observar(m: Memoria, l: Luz): Memoria {
  if (desligada(l)) return m;
  const cor = conhecida(l.cor) ?? m.cor;
  const velocidade = l.velocidade ?? m.velocidade;
  return { cor, velocidade, acesa: { brilho: l.brilho, velocidade, cor } };
}

const efeito = (c: CatalogoDaLuz, modo: number) => c.efeitos.find((e) => e.modo === modo);

export function aplicar(c: CatalogoDaLuz, luz: Luz, m: MudancaLuz, memoria: Memoria): Luz {
  const e = efeito(c, m.modo ?? luz.modo);
  if (!e) return luz;
  const comum = { modo: e.modo, nome: e.nome, velocidadeMax: c.velocidadeMax };
  if (desligada(e)) return { ...comum, opcao: null, brilho: 0, velocidade: null, cor: null };
  const base = desligada(luz) ? memoria.acesa : luz;
  const opcao = m.opcao === undefined ? (e.modo === luz.modo ? luz.opcao : e.opcoes[0] ?? null) : e.opcoes.find((o) => o.codigo === m.opcao) ?? null;
  return {
    ...comum,
    opcao,
    brilho: m.brilho ?? base.brilho,
    velocidade: e.velocidade ? m.velocidade ?? base.velocidade ?? memoria.velocidade : null,
    cor: e.cor ? m.cor ?? (e.modo === luz.modo ? luz.cor : conhecida(base.cor) ?? memoria.cor) : null,
  };
}

/** Dois pedidos seguidos viram um; o que o efeito novo não aceita sai. */
export function juntar(c: CatalogoDaLuz, a: MudancaLuz, b: MudancaLuz): MudancaLuz {
  const tudo = { ...a, ...b };
  if (b.modo === undefined) return tudo;
  const e = efeito(c, b.modo);
  if (b.opcao === undefined) delete tudo.opcao;
  if (!e?.velocidade) delete tudo.velocidade;
  if (!e?.cor) delete tudo.cor;
  if (e && desligada(e)) delete tudo.brilho;
  return tudo;
}

export const iguais = (a: Luz, b: Luz) =>
  a.modo === b.modo && a.opcao?.codigo === b.opcao?.codigo && a.brilho === b.brilho && a.velocidade === b.velocidade && mesmaCor(a.cor, b.cor);

export function mesmaCor(a: Cor | null, b: Cor | null): boolean {
  if (!a || !b) return a === b;
  if (a.tipo === "fixa") return b.tipo === "fixa" && a.hex === b.hex;
  if (a.tipo === "desconhecida") return b.tipo === "desconhecida" && a.codigo === b.codigo;
  return a.tipo === b.tipo;
}

export const ALVOS: AlvoLuz[] = ["principal", "lateral"];
export const CAMPO = { principal: "luzPrincipal", lateral: "luzLateral" } as const;
