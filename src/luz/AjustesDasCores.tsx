import type { ReactNode } from "react";
import { Grupo, type Item } from "../Grupo";
import { CORES } from "../teclado/textos";
import type { Efeito, Luz } from "../teclado/tipos";
import { OutraCor } from "./OutraCor";
import { APAGADA, type ControleCores } from "./useControleCores";
import type { ControleLuz } from "./useControleLuz";

const PINCEIS: Item<string>[] = [
  ...Object.entries(CORES).map(([hex, nome]): Item<string> => ({
    id: hex, valor: hex, nome: nome[0].toUpperCase() + nome.slice(1), mudo: true, estilo: { background: hex },
  })),
  { id: APAGADA, valor: APAGADA, nome: "Apagar a tecla", mudo: true, classe: "apagador" },
];

const contar = (n: number) => (n === 1 ? "1 tecla por gravar" : `${n} teclas por gravar`);

/** Os ajustes do efeito "Cores por tecla" (F19). `brilho` é o controle comum aos efeitos. */
export function AjustesDasCores({ luz: l, efeito: e, controle: k, cores: c, brilho }: {
  luz: Luz; efeito: Efeito; controle: ControleLuz; cores: ControleCores; brilho: ReactNode;
}) {
  const pronta = PINCEIS.some((p) => p.id === c.cor);
  return (
    <>
      <div className="linha">
        <span>Padrão</span>
        <Grupo
          rotulo="Padrão de cores" classe="opcoes" desativado={k.soLeitura !== null || c.ocupada} marcado={l.opcao?.codigo ?? null}
          itens={e.opcoes.map((p) => ({ id: p.codigo, valor: p.codigo, nome: String(p.codigo + 1) }))}
          aoEscolher={(opcao) => k.gravar({ opcao })} aoAndar={(opcao) => k.rascunhar({ opcao }, true)}
        />
      </div>
      <div className="linha">
        <span>Pincel</span>
        <div className="cores">
          <Grupo rotulo="Cor do pincel" classe="amostras" itens={PINCEIS} desativado={!c.pode} marcado={pronta ? c.cor : null} aoEscolher={c.setCor} />
          <OutraCor hex={c.cor} marcada={!pronta} desativado={!c.pode} aoEspiar={() => {}} aoEscolher={c.setCor} />
        </div>
      </div>
      <div className="linha">
        <span>Tudo</span>
        <span className="todas">
          <button type="button" className="texto" disabled={!c.pode} onClick={c.pintarTudo}>Cor do pincel</button>
          <button type="button" className="texto" disabled={!c.pode} onClick={c.sortear}>Ao acaso</button>
          {c.podeVoltar && <button type="button" className="texto" disabled={c.quantas > 0} title="As cores que o teclado tinha antes do app" onClick={c.voltarAoOriginal}>As de antes</button>}
        </span>
      </div>
      {brilho}
      <div className="gravar-cores">
        {c.falhaAoLer ? (
          <>
            <p>As cores deste padrão não foram lidas.</p>
            <button type="button" className="botao" onClick={c.lerDeNovo}>Tentar de novo</button>
          </>
        ) : !c.valores ? <p>{c.soLeitura ?? "Lendo as cores do teclado."}</p> : (
          <>
            <button type="button" className="botao" aria-disabled={!c.pode || !c.quantas} onClick={c.gravar}>Gravar cores</button>
            {c.quantas > 0 && <button type="button" className="texto" disabled={!c.pode} onClick={c.descartar}>Descartar</button>}
            <p>{c.quantas ? contar(c.quantas) : c.apagado ? "Tudo apagado. Clique nas teclas para pintar." : "Clique nas teclas para pintar."}</p>
          </>
        )}
      </div>
    </>
  );
}
