import { Voltas } from "../luz/Voltas";
import { duracao } from "../teclado/textos";
import type { Sono } from "../teclado/tipos";
import { MINIMO, NOME_TEMPO, type CampoSono, type ControleSono } from "./useControleSono";

const LINHAS: { nome: string; leve: CampoSono; profundo: keyof Sono }[] = [
  { nome: "2,4 GHz", leve: "radioLeve", profundo: "radioProfundo" },
  { nome: "Bluetooth", leve: "bluetoothLeve", profundo: "bluetoothProfundo" },
];

/** Os quatro tempos. Três se editam ali mesmo; o quarto o app só mostra. */
export function TabelaSono({ controle: k }: { controle: ControleSono }) {
  const { lido } = k;
  if (!lido) return null;
  const celula = (campo: keyof Sono) => (campo === "radioProfundo" || !k.pode ? <span title={k.pode ? "O app não muda este tempo" : undefined}>{duracao(lido[campo])}</span> : <Tempo controle={k} campo={campo} />);
  return (
    <>
      <table>
        <thead>
          <tr><td /><th scope="col">Leve</th><th scope="col">Profundo</th></tr>
        </thead>
        <tbody>
          {LINHAS.map((l) => <tr key={l.nome}><th scope="row">{l.nome}</th><td>{celula(l.leve)}</td><td>{celula(l.profundo)}</td></tr>)}
        </tbody>
      </table>
      {k.pode && <p id="dica-sono">Em minutos, até 1080. Leve em 0 é nunca.</p>}
      {(k.podeVoltar || k.podeDesfazer) && (
        <div className="acoes-sono">
          <Voltas controle={k} dicaOriginal="Os tempos de antes do app" />
        </div>
      )}
    </>
  );
}

function Tempo({ controle: k, campo }: { controle: ControleSono; campo: CampoSono }) {
  const valor = k.valor(campo);
  const redondo = valor % 60 === 0;
  const texto = k.rascunho[campo] ?? (redondo ? String(valor / 60) : "");
  const era = k.original && k.original[campo] !== valor ? k.original[campo] : null;
  return (
    <>
      <span className="tempo">
        <input
          type="text" inputMode="numeric" autoComplete="off" value={texto}
          aria-label={`${NOME_TEMPO[campo]}, em minutos`} aria-describedby="dica-sono"
          title={duracao(valor)} placeholder={redondo ? undefined : duracao(valor)}
          onFocus={(e) => e.target.select()}
          onChange={(e) => k.escrever(campo, e.target.value)}
          onKeyDown={(e) => {
            // Com Tab, sair para Desfazer é só seguir adiante: grava como em qualquer outro campo.
            if ((e.key === "Enter" && !e.repeat) || e.key === "Tab") k.confirmar(campo);
            if (e.key === "Escape") k.esquecer(campo);
          }}
          onBlur={(e) => {
            // Mudar de janela no meio da digitação não grava, e Desfazer esquece o digitado.
            if (document.hasFocus() && !e.relatedTarget?.closest(".acoes-sono")) k.confirmar(campo);
          }}
        />
        {texto === "0" && MINIMO[campo] === 0 ? "nunca" : redondo || texto ? "min" : ""}
      </span>
      {era !== null && <span className="era">era {duracao(era)}</span>}
    </>
  );
}
