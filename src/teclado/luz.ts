import type { Luz } from "./tipos";

// Aproximação visual dos efeitos. O firmware é quem manda na luz real.

type Rgb = [number, number, number];
/** Matiz (uma volta = 1) e intensidade de 0 a 1. */
type Ponto = [number, number];

const frac = (n: number) => n - Math.floor(n);
const acaso = (n: number) => frac(Math.sin(n * 127.1) * 43758.5453);
const pico = (d: number, l: number) => Math.max(0, 1 - Math.abs(d) / l);
const onda = (n: number) => 0.5 + 0.5 * Math.cos(n);

function arco(matiz: number): Rgb {
  const canal = (n: number) => {
    const k = (n + matiz * 12) % 12;
    return 255 * (0.55 - 0.45 * Math.max(-1, Math.min(k - 3, 9 - k, 1)));
  };
  return [canal(0), canal(8), canal(4)];
}

const CX = 9.1;
const CY = 3.1;

/** Efeitos da luz das teclas. `x` e `y` em larguras de tecla; `p` é o tempo no ritmo do efeito. */
function dasTeclas(modo: number, opcao: number, p: number, x: number, y: number): Ponto {
  const raio = Math.hypot(x - CX, (y - CY) * 1.6);
  const angulo = Math.atan2(y - CY, x - CX) / (2 * Math.PI);
  const linha = Math.floor(y + 0.3);
  const h = x / 18.25;
  // Os efeitos de toque mostram um toque de exemplo por ciclo; `d` vai de 0 a 2.
  const n = Math.floor(p / 2);
  const t = { x: 1 + acaso(n) * 16, y: acaso(n + 9) * 5.5, d: frac(p / 2) * 2 };
  const distancia = Math.hypot(x - t.x, y - t.y);
  const resto = 1 - t.d / 2;
  switch (modo) {
    case 2: return [h, 1 - onda(p * 2)];
    case 3: return [p / 6, 1];
    case 4: {
      const f = frac(y / 7 + ((opcao === 3 ? 1 : -1) * p) / 4);
      return [f, 0.15 + 0.85 * onda(f * 2 * Math.PI)];
    }
    case 5: return [raio / 9 - p / 4, 0.2 + 0.8 * onda(raio * 1.1 - p * 3)];
    case 6: return [h, pico(distancia - t.d * 6, 1.3) * resto];
    case 7: {
      const trilha = opcao === 1 ? angulo + raio / 9 : (linha * 18 + (linha % 2 ? 18 - x : x)) / 108;
      return [h, 0.06 + pico(frac(trilha - p / 7) - 0.85, 0.15)];
    }
    case 8: return [h, distancia < 0.8 ? resto : 0];
    case 9: return [h, pico(frac(Math.abs(x - CX) / 9.2 + p / 3) - 0.5, 0.35)];
    case 10: return [h, pico(y - 2.6 - 2.4 * Math.sin(x / 2.4 + p * 2), 1.7)];
    case 11: return [raio / 9 + (opcao === 1 ? p : -p) / 4, 1];
    case 12: return [h, 0.08 + pico(frac(h - p / 4) - 0.5, 0.22)];
    case 14: return [h, Math.abs(y - t.y) < 0.6 ? pico(Math.abs(x - t.x) - t.d * 9, 3) : 0];
    case 15: return [angulo + (opcao === 1 ? -p : p) / 4, 1];
    case 16: return [acaso(x * 7 + y), Math.max(0, Math.sin(p * 2 + acaso(x + y * 31) * 40)) ** 3];
    case 17: return [h, pico(frac(y / 7 - p / 2 + acaso(Math.floor(x))) - 0.8, 0.35)];
    case 18: return [h, pico(frac((x + y * 1.4) / 9 + p / 3) - 0.5, 0.25)];
    case 19: return [h, distancia < 0.8 ? 1 - resto : 1];
    case 23: return [h, pico(frac(h + ((linha % 2 ? 1 : -1) * p) / 4 + linha / 6) - 0.5, 0.2)];
    case 24: return [h, pico(Math.hypot((x - t.x) * (opcao ? -1 : 1) - t.d * 5, y - t.y) - t.d * 1.5, 1) * resto];
    default: return [h, 1];
  }
}

/** Efeitos da luz lateral; `y` vai de 0 (alto) a 1 (baixo). */
function daLateral(modo: number, p: number, y: number): Ponto {
  switch (modo) {
    case 2: return [y, 1 - onda(p * 2)];
    case 3: return [p / 6, 1];
    case 4: return [y - p / 4, 1];
    case 5: return [y, pico(frac(y - p / 3) - 0.5, 0.3)];
    default: return [y, 1];
  }
}

const FIXA = 1;
const NEON = 3;
/** Placa entre as teclas e barra lateral, sem luz. */
const PLACA: Rgb = [120, 120, 118];
const BARRA: Rgb = [58, 58, 57];

/** Só acende o que foi lido: sem brilho ou cor conhecidos, fica apagada. */
function acesa(luz: Luz | null): luz is Luz {
  return !!luz?.brilho && luz.nome !== "Desligada" && (luz.modo === NEON || (!!luz.cor && luz.cor.tipo !== "desconhecida"));
}
export const animada = (luz: Luz | null) => acesa(luz) && luz.modo !== FIXA;

const ritmo = (luz: Luz, s: number) => s * (0.35 + 0.35 * (luz.velocidade ?? 2));
const css = (cor: Rgb) => `rgb(${cor.map(Math.round).join()})`;

function misturar(luz: Luz, [matiz, forca]: Ponto, chao: Rgb): string {
  const cor = luz.cor?.tipo === "fixa" && luz.modo !== NEON
    ? [1, 3, 5].map((i) => parseInt((luz.cor as { hex: string }).hex.slice(i, i + 2), 16))
    : arco(frac(matiz));
  const a = Math.min(1, Math.max(0, forca)) * (0.25 + (0.75 * (luz.brilho ?? 0)) / 4);
  return css(chao.map((v, i) => v + (cor[i] - v) * a) as Rgb);
}

export const corDaTecla = (luz: Luz | null, s: number, x: number, y: number) =>
  acesa(luz) ? misturar(luz, dasTeclas(luz.modo, luz.opcao?.codigo ?? 0, ritmo(luz, s), x, y), PLACA) : css(PLACA);
/** Cores por tecla: preto é tecla apagada, e o brilho do efeito vale para todas. */
export function corPintada(luz: Luz, hex: string): string {
  const cor = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));
  const forte = Math.max(...cor, 1);
  const a = (forte / 255) * (luz.brilho ? 0.25 + (0.75 * luz.brilho) / 4 : 0);
  return css(PLACA.map((v, i) => v + ((cor[i] * 255) / forte - v) * a) as Rgb);
}
export const corDaBarra = (luz: Luz | null, s: number, y: number) =>
  acesa(luz) ? misturar(luz, daLateral(luz.modo, ritmo(luz, s), y), BARRA) : css(BARRA);
