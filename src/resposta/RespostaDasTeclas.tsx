import { Deslizante } from "../luz/Deslizante";
import { Voltas } from "../luz/Voltas";
import { MAXIMO, MINIMO, NOME, type ControleResposta } from "./useControleResposta";

/** De 1 a 10. A unidade é desconhecida: a tela não fala em milissegundos. */
export function RespostaDasTeclas({ controle: k }: { controle: ControleResposta }) {
  if (k.lido === null) return <p>O teclado informou um valor que o app não conhece.</p>;
  const era = k.original !== null && k.original !== k.valor ? k.original : null;
  // O "era" fica fora da linha: ali, o trilho mudaria de largura no meio do arrasto.
  return (
    <div className="resposta">
      <Deslizante
        nome={NOME} valor={k.valor} min={MINIMO} max={MAXIMO} desativado={!k.pode}
        marca={null}
        aoMover={k.mover} aoSoltar={k.gravar} aoLargar={k.concluir} aoCancelar={k.descartar}
      />
      <div className="extremos"><span>Mais rápida</span>{era !== null && <span className="era">era {era}</span>}<span>Mais estável</span></div>
      <p>{k.motivo ?? "Mais rápida diminui a espera para confirmar cada toque. Se uma letra sair dobrada, aumente."}</p>
      {(k.podeVoltar || k.podeDesfazer) && (
        <div className="acoes-sono">
          <Voltas controle={k} dicaOriginal={`Como era antes do app: ${k.original}`} />
        </div>
      )}
    </div>
  );
}
