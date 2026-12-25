import { useEffect, useRef, type KeyboardEvent } from "react";

interface Props {
  controle: {
    /** Sem isto, não há o que comparar no desenho. */
    comparando?: boolean;
    comparar?(sim: boolean): void;
    podeVoltar: boolean;
    voltarAoOriginal(): void;
    podeDesfazer: boolean;
    desfazer(): void;
    ocupado: boolean;
  };
  dicaOriginal?: string;
}

/** Segurar Enter repetiria o clique: desfaria e refaria sem parar. */
const semRepetir = (e: KeyboardEvent) => {
  if (e.repeat) e.preventDefault();
};

/** Comparar, original e desfazer. Cada um só existe quando há o que fazer com ele. */
export function Voltas({ controle: k, dicaOriginal }: Props) {
  const desfazer = useRef<HTMLButtonElement>(null);
  const tinhaFoco = useRef(false);
  const { comparando, comparar } = k;

  // Soltar fora da janela também conta.
  useEffect(() => {
    if (!comparando || !comparar) return;
    const soltar = () => comparar(false);
    const eventos = ["pointerup", "pointercancel", "blur", "keyup"];
    eventos.forEach((n) => window.addEventListener(n, soltar));
    return () => eventos.forEach((n) => window.removeEventListener(n, soltar));
  }, [comparando, comparar]);

  // "Voltar ao original" some depois de usado: o foco passa ao vizinho.
  useEffect(() => {
    if (!k.podeVoltar && tinhaFoco.current && document.activeElement === document.body) desfazer.current?.focus();
    tinhaFoco.current = false;
  }, [k.podeVoltar]);

  return (
    <>
      {k.podeVoltar && (
        <>
          {comparar && <button
            type="button" className="botao" aria-pressed={comparando}
            onPointerDown={(e) => e.button === 0 && comparar(true)}
            onKeyDown={(e) => {
              if (e.key !== " " && e.key !== "Enter") return;
              e.preventDefault();
              comparar(true);
            }}
            onContextMenu={(e) => e.preventDefault()}
          >
            Segure para comparar
          </button>}
          <button
            type="button" className="botao" aria-disabled={k.ocupado} title={dicaOriginal} onKeyDown={semRepetir}
            onClick={() => { tinhaFoco.current = true; k.voltarAoOriginal(); }}
          >
            Voltar ao original
          </button>
        </>
      )}
      {k.podeDesfazer && (
        <button ref={desfazer} type="button" className="botao" title="Ctrl+Z" aria-disabled={k.ocupado} onKeyDown={semRepetir} onClick={k.desfazer}>
          Desfazer
        </button>
      )}
    </>
  );
}
