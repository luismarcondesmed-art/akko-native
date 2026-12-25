import type { ReactNode } from "react";

/** Um par nome e valor, dentro de `dl`. */
export function Linha({ nome, children }: { nome: string; children: ReactNode }) {
  return <div><dt>{nome}</dt><dd>{children}</dd></div>;
}
