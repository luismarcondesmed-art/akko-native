import { useEffect, useRef, type RefObject } from "react";

/** Pelas setas, grava só depois desta pausa. */
const PAUSA = 400;
/** Com a seta segurada, o Windows leva até 1 s para começar a repetir. */
const RECONFERIR = 100;

/** Verdadeiro enquanto há uma tecla pressionada na janela. */
function useTeclaPressionada(): RefObject<boolean> {
  const pressionada = useRef(false);
  useEffect(() => {
    const desceu = () => { pressionada.current = true; };
    const subiu = () => { pressionada.current = false; };
    window.addEventListener("keydown", desceu);
    window.addEventListener("keyup", subiu);
    window.addEventListener("blur", subiu);
    return () => {
      window.removeEventListener("keydown", desceu);
      window.removeEventListener("keyup", subiu);
      window.removeEventListener("blur", subiu);
    };
  }, []);
  return pressionada;
}

/** Grava depois de uma pausa o que as setas deixaram em `rascunho`. */
export function usePausaDasSetas(rascunho: { porTecla: boolean } | null, gravar: () => void) {
  const teclaPressionada = useTeclaPressionada();
  const gravarRef = useRef(gravar);
  useEffect(() => {
    gravarRef.current = gravar;
  });
  useEffect(() => {
    if (!rascunho?.porTecla) return;
    // Segurar uma seta é um gesto só: espera soltar.
    const tentar = () => {
      if (teclaPressionada.current) t = setTimeout(tentar, RECONFERIR);
      else gravarRef.current();
    };
    let t = setTimeout(tentar, PAUSA);
    return () => clearTimeout(t);
  }, [rascunho, teclaPressionada]);
}
