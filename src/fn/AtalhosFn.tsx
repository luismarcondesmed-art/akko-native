import matriz from "../../docs/dados/matriz-3095.json";
import { legendaFuncao } from "../teclas/funcoes";

// O que Fn faz com cada tecla, de fábrica (docs/PROTOCOLO.md, camada Fn). O que não se
// sabe o que faz fica de fora: Fn+Alt direito.

interface Atalho {
  /** Como a mesa chama as teclas. */
  nome: string;
  /** Nome da tecla na matriz → legenda no desenho. */
  teclas: Record<string, string>;
  faz: string;
}
/** As funções comuns já têm nome no módulo Teclas. */
const comuns = (...teclas: string[]) =>
  Object.fromEntries(teclas.map((n) => [n, legendaFuncao(matriz.teclas.find((t) => t.tecla === n)!.fnPadrao.toUpperCase())]));

const GRUPOS: { nome: string; atalhos: Atalho[] }[] = [
  { nome: "Conexão e perfil", atalhos: [
    { nome: "E R T", teclas: { E: "BT 1", R: "BT 2", T: "BT 3" }, faz: "Bluetooth 1, 2 e 3" },
    { nome: "Y", teclas: { Y: "2,4 G" }, faz: "Receptor 2,4 GHz" },
    { nome: "U", teclas: { U: "Cabo" }, faz: "Cabo USB" },
    { nome: "F9 a F12", teclas: { F9: "Perfil 1", F10: "Perfil 2", F11: "Perfil 3", F12: "Perfil 4" }, faz: "Perfis 1 a 4" },
    { nome: "Espaço", teclas: { Space: "Bateria" }, faz: "Mostra a bateria" },
  ] },
  { nome: "Luz das teclas", atalhos: [
    { nome: "L", teclas: { L: "Luz" }, faz: "Liga ou desliga" },
    { nome: "Ins a PgDn", teclas: { Ins: "Efeito", Home: "Efeito", PgUp: "Efeito", Del: "Efeito", End: "Efeito", PgDn: "Efeito" }, faz: "Trocam o efeito" },
    { nome: "\\", teclas: { "\\": "Cor" }, faz: "Troca a cor" },
    { nome: "↑ ↓", teclas: { Up: "Luz +", Down: "Luz −" }, faz: "Brilho" },
    { nome: "− =", teclas: { "-": "Vel. −", "=": "Vel. +" }, faz: "Velocidade" },
    { nome: "← →", teclas: { Left: "Dir. ←", Right: "Dir. →" }, faz: "Direção" },
  ] },
  { nome: "Luz lateral", atalhos: [
    { nome: "Ctrl", teclas: { LCtrl: "Lateral" }, faz: "Troca o efeito" },
    { nome: "Alt", teclas: { LAlt: "Cor lat." }, faz: "Troca a cor" },
    { nome: "Z", teclas: { Z: "Brilho" }, faz: "Brilho" },
    { nome: "X", teclas: { X: "Veloc." }, faz: "Velocidade" },
  ] },
  { nome: "Windows", atalhos: [
    { nome: "F1 a F5, C", teclas: comuns("F1", "F2", "F3", "F4", "F5", "C"), faz: "Abrem programas" },
    { nome: "F6 a F8", teclas: comuns("F6", "F7", "F8"), faz: "Música" },
    { nome: "M , .", teclas: comuns("M", ",", "."), faz: "Volume" },
    { nome: "Win", teclas: { LWin: "Trava" }, faz: "Trava a tecla Win" },
    { nome: "W", teclas: { W: "↔ setas" }, faz: "Troca WASD pelas setas" },
    { nome: "Ctrl direito", teclas: { RCtrl: "Menu" }, faz: "Tecla Menu" },
  ] },
];

const NA_MATRIZ = new Map(matriz.teclas.map((t) => [t.tecla, t]));
const LEGENDAS = GRUPOS.flatMap((g) => g.atalhos.flatMap((a) => Object.entries(a.teclas))).map(([nome, curto]) => ({ tecla: NA_MATRIZ.get(nome)!, curto }));

/** No desenho: em mel, o que cada tecla faz junto com Fn. */
export function LegendasFn() {
  const fn = NA_MATRIZ.get("Fn")!;
  return (
    <g aria-hidden="true">
      <rect className="anel" x={fn.x * 100 + 1} y={fn.y * 100 + 1} width={fn.w * 100 - 2} height={98} rx={9} />
      {LEGENDAS.map(({ tecla: t, curto }) => (
        <g key={t.indice}>
          <rect className="pilula" x={t.x * 100 + 5} y={t.y * 100 + 69} width={t.w * 100 - 10} height={26} rx={5} />
          <text className="legenda-nova" x={(t.x + t.w / 2) * 100} y={t.y * 100 + 89} style={{ fontSize: Math.min(22, (t.w * 100 - 14) / (curto.length * 0.6)) }}>{curto}</text>
        </g>
      ))}
    </g>
  );
}

/** Na mesa: os mesmos atalhos, por assunto (F28). */
export function MesaFn() {
  return (
    <div className="atalhos">
      {GRUPOS.map((g) => (
        <section key={g.nome}>
          <h2>{g.nome}</h2>
          <dl>
            {g.atalhos.map((a) => <div key={a.nome}><dt>{a.nome}</dt><dd>{a.faz}</dd></div>)}
          </dl>
        </section>
      ))}
    </div>
  );
}
