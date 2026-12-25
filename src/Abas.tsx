import type { KeyboardEvent } from "react";

export type Modulo = "teclado" | "luz" | "teclas" | "macros";
// Módulo novo entra aqui e em App; Ctrl+número segue esta ordem.
export const MODULOS: { id: Modulo; nome: string }[] = [
  { id: "teclado", nome: "Teclado" },
  { id: "luz", nome: "Luz" },
  { id: "teclas", nome: "Teclas" },
  { id: "macros", nome: "Macros" },
];
export const idDaAba = (m: Modulo) => `aba-${m}`;

export function Abas({ modulos, aberto, abrir }: { modulos: typeof MODULOS; aberto: Modulo; abrir: (m: Modulo) => void }) {
  const andar = (e: KeyboardEvent) => {
    const passo = { ArrowRight: 1, ArrowLeft: -1 }[e.key];
    const vizinho = passo && modulos[modulos.findIndex((m) => m.id === aberto) + passo];
    if (!vizinho) return;
    e.preventDefault();
    abrir(vizinho.id);
    document.getElementById(idDaAba(vizinho.id))?.focus();
  };
  return (
    <div className="abas" role="tablist" aria-label="Módulos" onKeyDown={andar}>
      {modulos.map((m, i) => (
        <button
          key={m.id} id={idDaAba(m.id)} type="button" role="tab" title={`Ctrl+${i + 1}`}
          aria-selected={m.id === aberto} aria-controls="mesa" tabIndex={m.id === aberto ? 0 : -1}
          onClick={() => abrir(m.id)}
        >
          {m.nome}
        </button>
      ))}
    </div>
  );
}
