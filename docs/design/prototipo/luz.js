// Aproximação visual dos efeitos, só para a prévia. O firmware é quem manda na luz real.
const arco = (h) => {
  const f = (n) => { const k = (n + h * 12) % 12; return Math.round(255 * (0.55 - 0.45 * Math.max(-1, Math.min(k - 3, 9 - k, 1)))); };
  return [f(0), f(8), f(4)];
};
const frac = (n) => n - Math.floor(n);
const acaso = (n) => frac(Math.sin(n * 127.1) * 43758.5453);
const pico = (d, l) => Math.max(0, 1 - Math.abs(d) / l);
let toques = []; // teclas apertadas de verdade, com hora
const CX = 9.1, CY = 3.1;

/** Devolve [matiz, intensidade] de uma tecla. p = tempo já multiplicado pela velocidade. */
function efeito(modo, op, p, x, y, i) {
  const r = Math.hypot(x - CX, (y - CY) * 1.6), h = x / 18.25;
  // Sem ninguém digitando, um toque de exemplo por ciclo.
  const n = Math.floor(p / 2), ex = { x: 1 + acaso(n) * 16, y: acaso(n + 9) * 5.5, d: frac(p / 2) * 2 };
  const lista = toques.length ? toques.map((t) => ({ x: t.x, y: t.y, d: (performance.now() - t.t) / 700 })) : [ex];
  const maior = (f) => Math.max(0, ...lista.map(f));
  switch (modo) {
    case 2: return [h, 0.5 - 0.5 * Math.cos(p * 2)];
    case 3: return [frac(p / 6), 1];
    case 4: { const s = op === 3 ? 1 : -1, f = frac(y / 7 + (s * p) / 4); return [f, 0.15 + 0.85 * (0.5 + 0.5 * Math.cos(f * 6.28))]; }
    case 5: return [frac(r / 9 - p / 4 + 9), 0.2 + 0.8 * (0.5 + 0.5 * Math.cos(r * 1.1 - p * 3))];
    case 6: return [h, maior((t) => pico(Math.hypot(x - t.x, y - t.y) - t.d * 6, 1.3) * (1 - t.d / 2))];
    case 7: { const l = Math.floor(y + 0.3), pos = op === 1 ? Math.atan2(y - CY, x - CX) / 6.28 + r / 9 : (l * 18 + (l % 2 ? 18 - x : x)) / 108; return [h, pico(frac(pos - p / 7) - 0.85, 0.15) + 0.06]; }
    case 8: return [h, maior((t) => (Math.hypot(x - t.x, y - t.y) < 0.8 ? 1 - t.d / 2 : 0))];
    case 9: return [h, pico(frac(Math.abs(x - CX) / 9.2 + p / 3) - 0.5, 0.35)];
    case 10: return [h, pico(y - 2.6 - 2.4 * Math.sin(x / 2.4 + p * 2), 1.7)];
    case 11: return [frac(r / 9 + (op === 1 ? p : -p) / 4), 1];
    case 12: return [h, pico(frac(x / 18.25 - p / 4) - 0.5, 0.22) + 0.08];
    case 14: return [h, maior((t) => (Math.abs(y - t.y) < 0.6 ? pico(Math.abs(x - t.x) - t.d * 9, 3) : 0))];
    case 15: return [frac(Math.atan2(y - CY, x - CX) / 6.283 + (op === 1 ? -p : p) / 4), 1];
    case 16: return [acaso(i), Math.max(0, Math.sin(p * 2 + acaso(i + 3) * 40)) ** 3];
    case 17: return [h, pico(frac(y / 7 - p / 2 + acaso(Math.floor(x))) - 0.8, 0.35)];
    case 18: return [h, pico(frac((x + y * 1.4) / 9 + p / 3) - 0.5, 0.25)];
    case 19: return [h, 1 - maior((t) => (Math.hypot(x - t.x, y - t.y) < 0.8 ? 1 - t.d / 2 : 0))];
    case 23: { const l = Math.floor(y + 0.3); return [h, pico(frac(x / 18.25 + ((l % 2 ? 1 : -1) * p) / 4 + l / 6) - 0.5, 0.2)]; }
    case 24: return [h, maior((t) => pico(Math.hypot((x - t.x) * (op ? -1 : 1) - t.d * 5, y - t.y) - t.d * 1.5, 1) * (1 - t.d / 2))];
    default: return [h, 1];
  }
}
/** Lateral: a posição vertical faz o papel do eixo. */
function efeitoLateral(modo, p, y) {
  switch (modo) {
    case 2: return [y, 0.5 - 0.5 * Math.cos(p * 2)];
    case 3: return [frac(p / 6), 1];
    case 4: return [frac(y - p / 4), 1];
    case 5: return [y, pico(frac(y - p / 3) - 0.5, 0.3)];
    default: return [y, 1];
  }
}
function pintar(luz, [h, k], chao) {
  const rgb = luz.cor?.tipo === "fixa" && luz.modo !== 3 ? [1, 3, 5].map((n) => parseInt(luz.cor.hex.slice(n, n + 2), 16)) : arco(frac(h));
  const a = Math.max(0, Math.min(1, k)) * (luz.brilho ? 0.25 + (0.75 * luz.brilho) / 4 : 0);
  return `rgb(${rgb.map((c, n) => Math.round(chao[n] + (c - chao[n]) * a)).join()})`;
}
const PLACA = [120, 120, 118], BARRA = [58, 58, 57];
const ritmo = (luz, t) => t * (0.35 + 0.35 * (luz.velocidade ?? 2));
