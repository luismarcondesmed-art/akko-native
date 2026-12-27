import type { KeyboardEvent } from "react";
import matriz from "../../docs/dados/matriz-3095.json";
import { LegendaNova } from "./LegendaNova";
import { iguais, nomeFuncao, tituloDaTecla } from "./funcoes";

type Tecla = (typeof matriz.teclas)[number];

const fileira = (t: Tecla) => Math.round(t.y > 1 ? t.y - 0.25 : t.y);
const meio = (t: Tecla) => t.x + t.w / 2;
export const DIRECAO: Record<string, [number, number]> = { ArrowRight: [1, 0], ArrowLeft: [-1, 0], ArrowDown: [0, 1], ArrowUp: [0, -1] };

/** A tecla mais próxima na direção da seta. */
export function vizinha(de: Tecla, [dx, dy]: [number, number]): Tecla | undefined {
  const longe = (t: Tecla) => (dx ? Math.abs(t.x - de.x) : Math.abs(fileira(t) - fileira(de)) * 100 + Math.abs(meio(t) - meio(de)));
  return matriz.teclas
    .filter((t) => (dx ? fileira(t) === fileira(de) && (t.x - de.x) * dx > 0 : (fileira(t) - fileira(de)) * dy > 0))
    .sort((a, b) => longe(a) - longe(b))[0];
}

interface Props {
  /** `null`: ainda não lidas; só dá para escolher a tecla. */
  valores: string[] | null;
  escolhida: number;
  escolher(indice: number): void;
  /** Enter numa tecla: ir para a lista de funções. */
  aoConfirmar(): void;
}

/** As teclas do desenho como escolha única, com a função nova em mel nas que mudaram. */
export function EscolhaTeclas({ valores, escolhida, escolher, aoConfirmar }: Props) {
  const aoTeclar = (e: KeyboardEvent<SVGGElement>) => {
    if (e.ctrlKey || e.altKey) return;
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      if (!e.repeat) aoConfirmar();
      return;
    }
    const direcao = DIRECAO[e.key];
    if (!direcao) return;
    e.preventDefault();
    const nova = vizinha(matriz.teclas.find((t) => t.indice === escolhida)!, direcao);
    if (!nova) return;
    escolher(nova.indice);
    e.currentTarget.querySelector<SVGGElement>(`[data-indice="${nova.indice}"]`)?.focus();
  };
  return (
    <g role="radiogroup" aria-label="Tecla a mudar" onKeyDown={aoTeclar}>
      {matriz.teclas.map((t) => {
        const valor = valores?.[t.indice];
        const mudou = valor !== undefined && !iguais(valor, t.padrao);
        const [x, y, w] = [t.x * 100, t.y * 100, t.w * 100];
        return (
          <g
            key={t.indice} data-indice={t.indice} className="escolha" role="radio" aria-checked={t.indice === escolhida}
            aria-label={tituloDaTecla(t.indice) + (mudou ? `, agora ${nomeFuncao(valor)}` : "")}
            tabIndex={t.indice === escolhida ? 0 : -1} onClick={() => escolher(t.indice)}
          >
            <rect className="alvo" x={x} y={y} width={w} height={100} rx={9} />
            <LegendaNova tecla={t} valor={valor} />
            <rect className="foco" x={x + 1} y={y + 1} width={w - 2} height={98} rx={9} />
          </g>
        );
      })}
    </g>
  );
}
