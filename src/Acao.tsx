import type { ReactNode } from "react";

interface Props {
  pode: boolean;
  dica?: string;
  children: ReactNode;
  aoClicar(): void;
}

/** Plaqueta com aria-disabled em vez de disabled: não perde o foco enquanto o app trabalha. */
export function Acao({ pode, dica, children, aoClicar }: Props) {
  return (
    <button
      type="button" className="botao" aria-disabled={!pode} title={dica}
      // Segurar Enter repetiria o clique.
      onKeyDown={(e) => e.key === "Enter" && e.repeat && e.preventDefault()}
      onClick={() => pode && aoClicar()}
    >
      {children}
    </button>
  );
}
