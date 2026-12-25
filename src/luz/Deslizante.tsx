import { useEffect, useId, useRef, type CSSProperties, type ReactNode } from "react";

interface Props {
  nome: string;
  valor: number | null;
  /** Padrão: 0. */
  min?: number;
  max: number;
  desativado: boolean;
  /** Fundo do trilho; sem ele, preenche até o valor. */
  trilho?: string;
  marca: ReactNode;
  /** Arrastando ou por setas: ainda não é para gravar. */
  aoMover(valor: number, porTecla: boolean): void;
  /** Soltou em outro valor. */
  aoSoltar(valor: number): void;
  /** Depois de soltar, tenha mudado ou não: nada pode ficar pendente. */
  aoLargar(): void;
  /** O Windows tomou o ponteiro no meio do gesto. */
  aoCancelar(): void;
}

export function Deslizante({ nome, valor, min = 0, max, desativado, trilho, marca, aoMover, aoSoltar, aoLargar, aoCancelar }: Props) {
  const id = useId();
  const campo = useRef<HTMLInputElement>(null);
  const porTecla = useRef(false);
  const arrastando = useRef(false);
  const agora = useRef({ aoSoltar, aoLargar });
  useEffect(() => {
    agora.current = { aoSoltar, aoLargar };
  });
  useEffect(() => {
    // O onChange do React é o "input" do navegador; soltar é o "change".
    const e = campo.current!;
    const aoMudar = () => !porTecla.current && agora.current.aoSoltar(+e.value);
    e.addEventListener("change", aoMudar);
    return () => e.removeEventListener("change", aoMudar);
  }, []);
  const texto = valor === null ? "não reconhecido" : `${valor} de ${max}`;
  const estilo = { "--trilho": trilho, "--ate": `${(((valor ?? min) - min) / (max - min)) * 100}%` } as CSSProperties;
  return (
    <div className="linha">
      <label htmlFor={id}>{nome}</label>
      <input
        ref={campo} id={id} type="range" min={min} max={max} value={valor ?? min} style={estilo}
        aria-valuetext={texto} disabled={desativado}
        // Uma tecla durante o arrasto não o transforma em ajuste por setas.
        onKeyDown={() => { porTecla.current = !arrastando.current; }}
        onPointerDown={() => { porTecla.current = false; arrastando.current = true; }}
        onPointerUp={() => {
          arrastando.current = false;
          // O "change" vem depois deste evento, e não vem se o valor é o do início.
          setTimeout(() => agora.current.aoLargar());
        }}
        onPointerCancel={() => { arrastando.current = false; aoCancelar(); }}
        onChange={(e) => aoMover(+e.target.value, porTecla.current)}
      />
      <span className="valor">{marca ? valor : valor === null ? "–" : texto} {marca}</span>
    </div>
  );
}
