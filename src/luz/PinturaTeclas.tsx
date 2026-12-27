import { useRef, useState, type KeyboardEvent, type PointerEvent } from "react";
import matriz from "../../docs/dados/matriz-3095.json";
import { DIRECAO, vizinha } from "../teclas/EscolhaTeclas";
import { tituloDaTecla } from "../teclas/funcoes";
import { APAGADA, type ControleCores } from "./useControleCores";

/** Em pixels: menor que qualquer tecla. */
const PASSO = 8;
const teclaEm = (x: number, y: number) => document.elementFromPoint(x, y)?.closest<SVGGElement>(".pintura [data-indice]")?.dataset.indice;

/** As teclas do desenho como tela: clicar ou arrastar pinta com a cor do pincel. */
export function PinturaTeclas({ controle: k }: { controle: ControleCores }) {
  const [atual, setAtual] = useState(matriz.teclas[0].indice);
  const ponto = useRef({ x: 0, y: 0 });
  /** Num arrasto rápido o mouse salta teclas: pinta todas as que estão no caminho. */
  const arrastar = (e: PointerEvent) => {
    const de = ponto.current;
    ponto.current = { x: e.clientX, y: e.clientY };
    if (e.buttons !== 1) return;
    const [dx, dy] = [e.clientX - de.x, e.clientY - de.y];
    const partes = Math.ceil(Math.hypot(dx, dy) / PASSO);
    const no = new Set<number>();
    for (let i = 1; i <= partes; i++) {
      const t = teclaEm(de.x + (dx * i) / partes, de.y + (dy * i) / partes);
      if (t !== undefined) no.add(Number(t));
    }
    if (no.size) k.pintar([...no], false);
  };
  const descer = (e: PointerEvent, indice: number) => {
    if (e.button !== 0) return;
    ponto.current = { x: e.clientX, y: e.clientY };
    // No toque, a primeira tecla ficaria com todo o gesto.
    (e.target as Element).releasePointerCapture(e.pointerId);
    setAtual(indice);
    k.pintar([indice], true);
  };
  const aoTeclar = (e: KeyboardEvent<SVGGElement>) => {
    if (e.ctrlKey || e.altKey) return;
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      if (!e.repeat) k.pintar([atual], true);
      return;
    }
    const nova = DIRECAO[e.key] && vizinha(matriz.teclas.find((t) => t.indice === atual)!, DIRECAO[e.key]);
    if (!DIRECAO[e.key]) return;
    e.preventDefault();
    if (!nova) return;
    setAtual(nova.indice);
    e.currentTarget.querySelector<SVGGElement>(`[data-indice="${nova.indice}"]`)?.focus();
  };
  return (
    <g role="group" aria-label="Teclas a pintar" className="pintura" onKeyDown={aoTeclar} onPointerMove={arrastar}>
      {matriz.teclas.map((t) => {
        const cor = k.valores?.[t.indice];
        return (
          <g
            key={t.indice} data-indice={t.indice} className="escolha" role="button" tabIndex={t.indice === atual ? 0 : -1}
            aria-label={`${tituloDaTecla(t.indice)}, ${cor === APAGADA ? "apagada" : cor ?? "cor não lida"}`}
            onPointerDown={(e) => descer(e, t.indice)}
          >
            <rect className="alvo" x={t.x * 100} y={t.y * 100} width={t.w * 100} height={100} rx={9} />
            <rect className="foco" x={t.x * 100 + 1} y={t.y * 100 + 1} width={t.w * 100 - 2} height={98} rx={9} />
          </g>
        );
      })}
    </g>
  );
}
