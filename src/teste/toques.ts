/** Um sinal que chegou ao app, enquanto a tecla está embaixo. */
export interface Toque {
  id: string;
  valores: string[];
  /** De onde pode ter vindo. */
  origens: number[][];
  em: number;
}

/** A tecla, quando só pode ter sido ela. */
export const certa = ({ origens: o }: Toque) => (o.length === 1 && o[0].length === 1 ? o[0][0] : null);

/** O Ctrl que o Windows inventa ao apertar AltGr chega junto com ele. */
export const JUNTO = 5;

export const MODIFICADORES = [["Control", ["ControlLeft", "ControlRight"]], ["Shift", ["ShiftLeft", "ShiftRight"]], ["Alt", ["AltLeft", "AltRight"]], ["Meta", ["MetaLeft", "MetaRight"]]] as const;
/** Volume, música e programas continuam fazendo o que fazem. */
export const DO_SISTEMA = /^(Audio|Media|Launch|Brightness)/;
/** Sem `code`, a letra em `key` pode mudar entre a descida e a subida: "A" com Shift, "a" sem. */
export const idDe = (e: KeyboardEvent) => e.code || (e.key.length > 1 ? e.key : `#${e.keyCode}`);

export function segurar(e: KeyboardEvent) {
  // Alt+F4 fecha o app.
  if (!(e.altKey && e.code === "F4") && !DO_SISTEMA.test(e.code || e.key)) e.preventDefault();
  e.stopImmediatePropagation();
}

/** A captura de macro fechou com teclas embaixo: as repetições e a subida delas ainda são dela. */
export function engolir(ids: Set<string>) {
  if (!ids.size) return;
  const ouvir = (e: KeyboardEvent) => {
    const id = idDe(e);
    if (!ids.has(id)) return;
    const repete = e.type === "keydown" && e.repeat;
    if (!repete) ids.delete(id);
    if (repete || e.type === "keyup") segurar(e);
    if (!ids.size) parar();
  };
  const parar = () => {
    window.removeEventListener("keydown", ouvir, true);
    window.removeEventListener("keyup", ouvir, true);
    window.removeEventListener("blur", parar);
  };
  window.addEventListener("keydown", ouvir, true);
  window.addEventListener("keyup", ouvir, true);
  window.addEventListener("blur", parar);
}

