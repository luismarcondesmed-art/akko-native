import matriz from "../../docs/dados/matriz-3095.json";
import { LegendaNova } from "../teclas/LegendaNova";
import type { Mapa } from "./sinais";
import { certa, type Testador } from "./useTestador";

/** No desenho: acesa enquanto está embaixo, tracejada se só pode ser ela, com um visto depois de testada. */
export function TeclasTestadas({ teste, mapa }: { teste: Pick<Testador, "embaixo" | "testadas">; mapa: Mapa }) {
  const acesas = teste.embaixo.map(certa);
  const talvez = teste.embaixo.filter((t) => certa(t) === null).flatMap((t) => t.origens.flat());
  return (
    <g className="testadas" aria-hidden="true">
      {matriz.teclas.map((t) => {
        const [x, y, w] = [t.x * 100, t.y * 100, t.w * 100];
        const acesa = acesas.includes(t.indice);
        return (
          <g key={t.indice} data-indice={t.indice} className={acesa ? "acesa" : talvez.includes(t.indice) ? "talvez" : undefined}>
            <LegendaNova tecla={t} valor={mapa(t.indice)} />
            {acesa && <rect className="clarao" x={x + 14} y={y + 6} width={w - 32} height={61} rx={9} />}
            {!acesa && teste.testadas.includes(t.indice) && (
              <g className="visto" transform={`translate(${x + w / 2 - 2} ${y + 36})`}>
                <circle r={17} />
                <path d="M-8 0l6 6 10-11" />
              </g>
            )}
            <rect className="borda" x={x + 1} y={y + 1} width={w - 2} height={98} rx={9} />
          </g>
        );
      })}
    </g>
  );
}
