// O desenho do teclado: superfície comum a todos os módulos.
const M = 62, LARG = 1825 + 2 * M, ALT = 625 + 2 * M;
const TOPO = ["#d8d8d8", "#c5c6c1", "#b3b3b1", "#979692", "#808080", "#5f5f5d"];
const SAIA = ["#565758", "#4c4d4a", "#424241", "#383837", "#282828", "#1a1a1a"];
const LEGENDA = {
  Space: "", Up: "↑", Down: "↓", Left: "←", Right: "→", PrtSc: "Print", ScrLk: "Scroll", CapsLock: "Caps",
  LShift: "Shift", RShift: "Shift", LCtrl: "Ctrl", RCtrl: "Ctrl", LAlt: "Alt", RAlt: "Alt", LWin: "Win", RWin: "Win",
};
const NOMES = {
  Space: "Espaço", Up: "Seta acima", Down: "Seta abaixo", Left: "Seta esquerda", Right: "Seta direita",
  PrtSc: "Print Screen", ScrLk: "Scroll Lock", CapsLock: "Caps Lock", LShift: "Shift esquerdo", RShift: "Shift direito",
  LCtrl: "Ctrl esquerdo", RCtrl: "Ctrl direito", LAlt: "Alt esquerdo", RAlt: "Alt direito", LWin: "Win esquerdo", RWin: "Win direito",
  Cal: "Calculadora", Ins: "Insert", Del: "Delete", PgUp: "Page Up", PgDn: "Page Down",
};
const nomeTecla = (n) => NOMES[n] ?? n;
const fileira = (y) => Math.round(y > 1 ? y - 0.25 : y);
const BLOCOS = [
  [0, 0, 1, 1], [1.25, 0, 4, 1], [5.5, 0, 4, 1], [9.75, 0, 4, 1], [14, 0, 1, 1], [15.25, 0, 3, 1],
  [0, 1.25, 15, 5], [15.25, 1.25, 3, 2], [16.25, 4.25, 1, 1], [15.25, 5.25, 3, 1],
];

function montarTeclado(alvo) {
  const barra = (x) => Array.from({ length: 12 }, (_, i) => `<rect class="seg" data-y="${i}" x="${x}" y="${78 + i * 49.5}" width="11" height="50"/>`).join("");
  alvo.innerHTML = `<svg viewBox="0 0 ${LARG} ${ALT}" role="group" aria-label="Desenho do teclado">
  <defs>
    ${TOPO.map((c, i) => `<linearGradient id="t${i}" x2="1" y2=".25"><stop stop-color="#000" stop-opacity=".1"/><stop offset=".25" stop-color="#fff" stop-opacity="0"/><stop offset="1" stop-color="#fff" stop-opacity="${0.2 - i * 0.02}"/></linearGradient>
    <linearGradient id="s${i}" x2="1"><stop stop-color="#fff" stop-opacity=".12"/><stop offset=".5" stop-opacity="0"/><stop offset="1" stop-opacity=".4"/></linearGradient>`).join("")}
    <linearGradient id="corpo" x2="0" y2="1"><stop stop-color="#343434"/><stop offset=".04" stop-color="#282828"/><stop offset="1" stop-color="#232323"/></linearGradient>
  </defs>
  <g class="sombra"><rect x="9" y="2" width="${LARG - 18}" height="${ALT - 4}" rx="22" fill="url(#corpo)" stroke="#0b0b0b" stroke-width="6"/></g>
  <g class="faixa-lateral">${barra(2)}${barra(LARG - 13)}</g>
  <g transform="translate(${M} ${M})">
    ${BLOCOS.map(([x, y, w, h]) => `<rect x="${x * 100 - 7}" y="${y * 100 - 7}" width="${w * 100 + 14}" height="${h * 100 + 14}" rx="9" fill="#0e0e0e"/>`).join("")}
    ${[1577, 1677, 1777].map((x) => `<circle cx="${x}" cy="113" r="3" fill="#777"/>`).join("")}
    ${TECLAS.map((t) => `<rect class="brilho" data-i="${t.i}" x="${t.x * 100 - 2}" y="${t.y * 100 - 2}" width="${t.w * 100 + 4}" height="104"/>`).join("")}
    ${TECLAS.map((t) => { const f = fileira(t.y), w = t.w * 100, x = t.x * 100, y = t.y * 100;
      const corpo = `x="${x + 2}" y="${y + 2}" width="${w - 4}" height="96" rx="7"`, topo = `x="${x + 14}" y="${y + 6}" width="${w - 32}" height="61" rx="9"`;
      return `<g class="tecla" data-i="${t.i}" role="button" tabindex="-1">
        <rect ${corpo} fill="${SAIA[f]}"/><rect class="reflexo" data-i="${t.i}" ${corpo}/><rect ${corpo} fill="url(#s${f})"/>
        <g class="topo"><rect ${topo} fill="${TOPO[f]}"/><rect ${topo} fill="url(#t${f})"/></g>
        <rect class="placa-mel" x="${x + 9}" y="${y + 67}" width="${w - 18}" height="26" rx="5"/>
        <text x="${x + w / 2}" y="${y + 88}"></text>
        <rect class="anel" x="${x + 1}" y="${y + 1}" width="${w - 2}" height="98" rx="9"/></g>`; }).join("")}
  </g></svg>`;
}
