import { memo, useEffect, useRef, type ReactNode, type RefObject } from "react";
import matriz from "../../docs/dados/matriz-3095.json";
import { LuzDoCaps } from "./LuzDoCaps";
import { LEGENDA } from "./legenda";
import { animada, corDaBarra, corDaTecla, corPintada } from "./luz";
import { resumoLuz } from "./textos";
import type { AlvoLuz, Luz } from "./tipos";

// Tudo em centésimos da largura de uma tecla.
const MARGEM = 62;
const LARGURA = 1825 + 2 * MARGEM;
const ALTURA = 625 + 2 * MARGEM;
const SEGMENTOS = 12;

// O degradê do teclado real, da fileira F à do espaço: topo e frente de cada tecla.
const TOPO = ["#d8d8d8", "#c5c6c1", "#b3b3b1", "#979692", "#808080", "#5f5f5d"];
const FRENTE = ["#565758", "#4c4d4a", "#424241", "#383837", "#282828", "#1a1a1a"];
const fileira = (y: number) => Math.round(y > 1 ? y - 0.25 : y);

/** Recortes da carcaça: x, y, largura, altura. */
const BLOCOS = [
  [0, 0, 1, 1], [1.25, 0, 4, 1], [5.5, 0, 4, 1], [9.75, 0, 4, 1], [14, 0, 1, 1], [15.25, 0, 3, 1],
  [0, 1.25, 15, 5], [15.25, 1.25, 3, 2], [16.25, 4.25, 1, 1], [15.25, 5.25, 3, 1],
];

function Tecla({ nome, x: tx, y: ty, w: tw, chama }: { nome: string; x: number; y: number; w: number; chama: boolean }) {
  const [x, y, w, f] = [tx * 100, ty * 100, tw * 100, fileira(ty)];
  const corpo = { x: x + 2, y: y + 2, width: w - 4, height: 96, rx: 7 };
  const topo = { x: x + 14, y: y + 6, width: w - 32, height: 61, rx: 9 };
  return (
    <g className={chama ? "tecla chama" : "tecla"}>
      <rect {...corpo} fill={FRENTE[f]} />
      <rect {...corpo} className="reflexo" />
      <rect {...corpo} fill="url(#sombra-frente)" />
      <g className="topo">
        <rect {...topo} fill={TOPO[f]} />
        <rect {...topo} fill="url(#curva-topo)" />
      </g>
      <text x={x + w / 2} y={y + 88}>{LEGENDA[nome] ?? nome}</text>
      {chama && <rect className="anel" x={x + 1} y={y + 1} width={w - 2} height={98} rx={9} />}
    </g>
  );
}

const SEM_DESTAQUE: string[] = [];

/** Só muda com o destaque; a luz é pintada por cima, sem passar pelo React. */
const Corpo = memo(function Corpo({ destaque }: { destaque: string[] }) {
  return (
    <>
      <defs>
        <linearGradient id="curva-topo" x2="1" y2=".25">
          <stop stopColor="#000" stopOpacity=".1" />
          <stop offset=".25" stopColor="#fff" stopOpacity="0" />
          <stop offset="1" stopColor="#fff" stopOpacity=".15" />
        </linearGradient>
        <linearGradient id="sombra-frente" x2="1">
          <stop stopColor="#fff" stopOpacity=".12" />
          <stop offset=".5" stopOpacity="0" />
          <stop offset="1" stopOpacity=".4" />
        </linearGradient>
        <linearGradient id="carcaca" x2="0" y2="1">
          <stop stopColor="#343434" />
          <stop offset=".04" stopColor="#282828" />
          <stop offset="1" stopColor="#232323" />
        </linearGradient>
      </defs>
      <rect className="carcaca" x={9} y={2} width={LARGURA - 18} height={ALTURA - 4} rx={22} />
      {[2, LARGURA - 13].map((x) => Array.from({ length: SEGMENTOS }, (_, i) => (
        <rect key={`${x} ${i}`} className="segmento" x={x} y={78 + i * 49.5} width={11} height={50} />
      )))}
      {[0, LARGURA - 45].map((x) => <rect key={x} className="faixa" x={x} y={70} width={45} height={610} />)}
      <g transform={`translate(${MARGEM} ${MARGEM})`}>
        {BLOCOS.map(([x, y, w, h]) => (
          <rect key={`${x} ${y}`} className="recorte" x={x * 100 - 7} y={y * 100 - 7} width={w * 100 + 14} height={h * 100 + 14} rx={9} />
        ))}
        {[1577, 1677, 1777].map((x) => <circle key={x} className="indicador" cx={x} cy={113} r={3} />)}
        {matriz.teclas.map((t) => (
          <rect key={t.indice} className="fresta" x={t.x * 100 - 2} y={t.y * 100 - 2} width={t.w * 100 + 4} height={104} />
        ))}
        {matriz.teclas.map((t) => (
          <Tecla key={t.indice} nome={t.tecla} x={t.x} y={t.y} w={t.w} chama={destaque.includes(t.tecla)} />
        ))}
      </g>
    </>
  );
});

const semMovimento = matchMedia("(prefers-reduced-motion: reduce)");
const QUADRO = 33; // ms, cerca de 30 por segundo

function useLuz(svg: RefObject<SVGSVGElement | null>, luz: Luz | null, lateral: Luz | null, cores: string[] | null) {
  useEffect(() => {
    const todos = (classe: string) => [...svg.current!.querySelectorAll<SVGElement>(`.${classe}`)];
    const [frestas, reflexos, segmentos] = [todos("fresta"), todos("reflexo"), todos("segmento")];

    const pintar = (s: number) => {
      matriz.teclas.forEach((t, i) => {
        frestas[i].style.fill = reflexos[i].style.fill =
          luz && cores ? corPintada(luz, cores[t.indice]) : corDaTecla(luz, s, t.x + t.w / 2, t.y);
      });
      segmentos.forEach((e, i) => {
        e.style.fill = corDaBarra(lateral, s, (i % SEGMENTOS) / (SEGMENTOS - 1));
      });
    };

    let pedido = 0;
    let ultimo = 0;
    const quadro = (agora: number) => {
      pedido = requestAnimationFrame(quadro);
      if (agora - ultimo < QUADRO) return;
      ultimo = agora;
      pintar(agora / 1000);
    };
    const comecar = () => {
      cancelAnimationFrame(pedido);
      if (!semMovimento.matches && (animada(luz) || animada(lateral))) pedido = requestAnimationFrame(quadro);
      else pintar(1.3); // um instante qualquer do efeito, parado
    };
    comecar();
    semMovimento.addEventListener("change", comecar);
    return () => {
      cancelAnimationFrame(pedido);
      semMovimento.removeEventListener("change", comecar);
    };
  }, [svg, luz, lateral, cores]);
}

interface Props {
  luz: Luz | null;
  lateral: Luz | null;
  /** Por índice, se a luz é a das cores por tecla. */
  cores?: string[] | null;
  ligado: boolean;
  /** Teclas a mostrar claras quando o desenho está apagado. */
  destaque?: string[];
  /** Índices das teclas a contornar em mel: diferentes da cópia. */
  marcadas?: number[];
  /** Camada por cima das teclas: escolha, pintura ou atalhos. */
  escolha?: ReactNode;
  /** As teclas apertadas agora, por cima de tudo. */
  aoVivo?: ReactNode;
  /** As luzes são de uma cópia guardada, não do teclado. */
  daCopia?: boolean;
  /** Clique nas teclas ou numa das barras laterais. */
  aoClicar?(alvo: AlvoLuz): void;
}

/** O teclado do usuário: a superfície comum a todos os módulos. Nunca desmonta. */
export function DesenhoTeclado({ luz, lateral, cores = null, ligado, destaque = SEM_DESTAQUE, marcadas, escolha, aoVivo, daCopia, aoClicar }: Props) {
  const svg = useRef<SVGSVGElement>(null);
  useLuz(svg, luz, lateral, cores);
  const descrever = (l: Luz | null) => (l ? resumoLuz(l) : "não foi lida");
  const rotulo = escolha ? "Desenho do teclado" : ligado
    ? `${daCopia ? "Desenho com as luzes da cópia" : "Desenho do teclado"}. Luz das teclas: ${descrever(luz)}. Luz lateral: ${descrever(lateral)}.`
    : "Desenho do teclado, apagado.";
  return (
    <svg
      ref={svg} className={["teclado", !ligado && "apagado", aoClicar && "clicavel"].filter(Boolean).join(" ")}
      viewBox={`0 0 ${LARGURA} ${ALTURA}`} role={escolha ? "group" : "img"} aria-label={rotulo}
      // Atalho do mouse; pelo teclado, a mesma escolha está na mesa.
      onClick={(e) => aoClicar?.((e.target as Element).closest(".faixa") ? "lateral" : "principal")}
    >
      <Corpo destaque={destaque} />
      {escolha && <g transform={`translate(${MARGEM} ${MARGEM})`}>{escolha}</g>}
      {marcadas && (
        <g transform={`translate(${MARGEM} ${MARGEM})`}>
          {matriz.teclas.filter((t) => marcadas.includes(t.indice)).map((t) => (
            <rect key={t.indice} className="diferente" x={t.x * 100 + 3} y={t.y * 100 + 3} width={t.w * 100 - 6} height={94} rx={8} />
          ))}
        </g>
      )}
      <g transform={`translate(${MARGEM} ${MARGEM})`}><LuzDoCaps /></g>
      {aoVivo && <g transform={`translate(${MARGEM} ${MARGEM})`}>{aoVivo}</g>}
    </svg>
  );
}
