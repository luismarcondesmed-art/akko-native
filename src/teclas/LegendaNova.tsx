import { iguais, legendaFuncao } from "./funcoes";

/** A legenda encolhe para caber na frente da tecla. */
const corpoDaLetra = (texto: string, largura: number) => Math.max(14, Math.min(22, (largura - 18) / (texto.length * 0.62)));

/** Em mel, na frente da tecla que não faz o que está escrito nela. */
export function LegendaNova({ tecla: t, valor }: { tecla: { x: number; y: number; w: number; padrao: string }; valor: string | undefined }) {
  if (valor === undefined || iguais(valor, t.padrao)) return null;
  const [x, y, w] = [t.x * 100, t.y * 100, t.w * 100];
  const legenda = legendaFuncao(valor);
  return (
    <>
      <rect className="pilula" x={x + 5} y={y + 69} width={w - 10} height={26} rx={5} />
      <text className="legenda-nova" x={x + w / 2} y={y + 89} style={{ fontSize: corpoDaLetra(legenda, w) }}>{legenda}</text>
    </>
  );
}
