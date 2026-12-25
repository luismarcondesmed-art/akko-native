import { memo } from "react";
import matriz from "../../docs/dados/matriz-3095.json";
import { LegendaNova } from "../teclas/LegendaNova";
import type { Mapa } from "./sinais";
import { certa, type Toque } from "./toques";

/** No desenho: acesa enquanto está embaixo, tracejada se só pode ser ela. Com `mapa`, mostra o que cada tecla mudada faz. */
export const TeclasApertadas = memo(function TeclasApertadas({ embaixo, mapa }: { embaixo: Toque[]; mapa?: Mapa }) {
  const acesas = embaixo.map(certa);
  const talvez = embaixo.filter((t) => certa(t) === null).flatMap((t) => t.origens.flat());
  return (
    <g className="apertadas" aria-hidden="true">
      {matriz.teclas.map((t) => {
        const [x, y, w] = [t.x * 100, t.y * 100, t.w * 100];
        return (
          <g key={t.indice} data-indice={t.indice} className={acesas.includes(t.indice) ? "acesa" : talvez.includes(t.indice) ? "talvez" : undefined}>
            {mapa && <LegendaNova tecla={t} valor={mapa(t.indice)} />}
            <rect className="clarao" x={x + 14} y={y + 6} width={w - 32} height={61} rx={9} />
            <rect className="borda" x={x + 1} y={y + 1} width={w - 2} height={98} rx={9} />
          </g>
        );
      })}
    </g>
  );
});
