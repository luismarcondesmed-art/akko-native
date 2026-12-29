import type { Atualizacao, Situacao } from "./useAtualizacao";

const EM_CURSO: Partial<Record<Situacao["tipo"], string>> = {
  pronta: "Esperando o teclado terminar",
  instalando: "Aceite o pedido do Windows. O app fecha e abre de novo",
};

/** Só aparece quando há o que atualizar. */
export function BotaoAtualizar({ atualizacao: { situacao: s, atualizar } }: { atualizacao: Atualizacao }) {
  if (s.tipo === "baixando") return <span role="status">Baixando{s.parte === null ? "" : ` ${Math.round(s.parte * 100)}%`}</span>;
  if (EM_CURSO[s.tipo]) return <span role="status">{EM_CURSO[s.tipo]}</span>;
  const versao = s.tipo === "nova" || s.tipo === "falhou" ? s.versao : undefined;
  if (!versao) return null;
  return (
    <button type="button" className="botao novidade" title={s.tipo === "falhou" ? s.texto : undefined} onClick={() => void atualizar(versao)}>
      {s.tipo === "falhou" ? "Tentar atualizar de novo" : `Atualizar para ${versao}`}
    </button>
  );
}
