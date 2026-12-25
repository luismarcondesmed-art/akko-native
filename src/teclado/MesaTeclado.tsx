import type { ReactNode } from "react";
import { RespostaDasTeclas } from "../resposta/RespostaDasTeclas";
import { NOME as NOME_RESPOSTA, type ControleResposta } from "../resposta/useControleResposta";
import { TabelaSono } from "../sono/TabelaSono";
import type { ControleSono } from "../sono/useControleSono";
import { NOME_ITEM, resumoLuz, textoBateria } from "./textos";
import type { AlvoLuz, Configuracao, Estado, ItemLido } from "./tipos";

interface Props {
  estado: Estado;
  configuracao: Configuracao;
  podeMudar: Record<AlvoLuz, boolean>;
  irParaLuz(alvo: AlvoLuz): void;
  sono: ControleSono;
  resposta: ControleResposta;
}

const VISIVEIS: ItemLido[] = ["luzPrincipal", "luzLateral", "sono", "debounce"];

function Leitura({ titulo, falha, children }: { titulo: string; falha?: string; children: ReactNode }) {
  return (
    <section>
      <h2>{titulo}</h2>
      {falha ? <p>Não foi lido. {falha}.</p> : children}
    </section>
  );
}

/** Módulo Teclado: o resumo do que está gravado no aparelho. */
export function MesaTeclado({ estado, configuracao: c, podeMudar, irParaLuz, sono, resposta }: Props) {
  const falha = (item: ItemLido) => c.falhas.find((f) => f.item === item)?.motivo;
  const outras = c.falhas.filter((f) => !VISIVEIS.includes(f.item));
  const bateria = textoBateria(estado);
  return (
    <>
      <div className="colunas">
        <div className="empilhadas">
          <Leitura titulo="Luz das teclas" falha={falha("luzPrincipal")}>
            {c.luzPrincipal && <p>{resumoLuz(c.luzPrincipal)}</p>}
            <button type="button" className="texto" onClick={() => irParaLuz("principal")}>{podeMudar.principal ? "Mudar" : "Ver"} a luz das teclas</button>
          </Leitura>
          <Leitura titulo="Luz lateral" falha={falha("luzLateral")}>
            {c.luzLateral && <p>{resumoLuz(c.luzLateral)}</p>}
            <button type="button" className="texto" onClick={() => irParaLuz("lateral")}>{podeMudar.lateral ? "Mudar" : "Ver"} a luz lateral</button>
          </Leitura>
        </div>
        <Leitura titulo="Tempo até dormir" falha={falha("sono")}>
          <TabelaSono controle={sono} />
        </Leitura>
        <Leitura titulo={NOME_RESPOSTA} falha={falha("debounce")}>
          <RespostaDasTeclas controle={resposta} />
        </Leitura>
        <Leitura titulo="Bateria">
          <p className={bateria.alerta ? "alerta" : undefined}>{bateria.frase}</p>
        </Leitura>
      </div>
      {outras.length > 0 && (
        <p className="outras">Também não foi lido: {outras.map((f) => NOME_ITEM[f.item]).join(", ")}.</p>
      )}
    </>
  );
}
