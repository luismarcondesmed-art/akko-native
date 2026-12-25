import type { Bloco } from "./textos";

/** O que a pessoa pode fazer quando não há teclado para mostrar. */
export function Ajuda({ blocos, nota, detalhe }: { blocos: Bloco[]; nota?: string; detalhe: string | null }) {
  const todos = detalhe ? [...blocos, { titulo: "Detalhe da falha", frase: detalhe }] : blocos;
  return (
    <>
      <div className="colunas ajuda">
        {todos.map((b) => (
          <section key={b.titulo}>
            <h2>{b.titulo}</h2>
            <p>{b.frase}</p>
          </section>
        ))}
      </div>
      {nota && <p className="nota">{nota}</p>}
    </>
  );
}
