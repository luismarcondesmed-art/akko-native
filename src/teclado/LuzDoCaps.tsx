import { useEffect, useState } from "react";
import matriz from "../../docs/dados/matriz-3095.json";

const CAPS = matriz.teclas.find((t) => t.tecla === "CapsLock")!;
const SINAIS = ["keydown", "keyup", "pointermove", "pointerdown"] as const;

/** Acesa com as maiúsculas ligadas. O Windows só conta isso junto de uma tecla ou do mouse. */
export function LuzDoCaps() {
  const [ligado, setLigado] = useState(false);
  useEffect(() => {
    const ver = (e: KeyboardEvent | PointerEvent) => setLigado(e.getModifierState("CapsLock"));
    SINAIS.forEach((s) => window.addEventListener(s, ver, true));
    return () => SINAIS.forEach((s) => window.removeEventListener(s, ver, true));
  }, []);
  return ligado ? <circle className="luz-do-caps" cx={(CAPS.x + CAPS.w) * 100 - 32} cy={CAPS.y * 100 + 22} r={6} /> : null;
}
