import type { ReactNode } from "react";
import { Grupo, type Item } from "../Grupo";
import { NOME_ALVO } from "../gravacao";
import { CORES, textoCor } from "../teclado/textos";
import type { AlvoLuz, CorPedida, Efeito, Luz } from "../teclado/tipos";
import { AjustesDasCores } from "./AjustesDasCores";
import { Deslizante } from "./Deslizante";
import { OutraCor } from "./OutraCor";
import { ALVOS, desligada, mesmaCor } from "./mudanca";
import { POR_TECLA, type ControleCores } from "./useControleCores";
import type { ControleLuz } from "./useControleLuz";

/** Marca mel: a pessoa mudou isto. */
const Era = ({ children, rotulo }: { children: ReactNode; rotulo?: string }) => (
  <span className="era" role={rotulo ? "img" : undefined} aria-label={rotulo}>era {children}</span>
);

const Linha = ({ nome, children }: { nome: string; children: ReactNode }) => (
  <div className="linha"><span>{nome}</span>{children}</div>
);
const Vazio = ({ nome, children }: { nome: string; children: ReactNode }) => (
  <Linha nome={nome}><p className="larga">{children}</p></Linha>
);

const maiuscula = (t: string) => t[0].toUpperCase() + t.slice(1);
const ARCO = "arco";
const ITENS_COR: Item<CorPedida>[] = [
  { id: ARCO, valor: { tipo: "arcoIris" }, nome: "Arco-íris", mudo: true, classe: "arco" },
  ...Object.entries(CORES).map(([hex, nome]): Item<CorPedida> => ({
    id: hex, valor: { tipo: "fixa", hex }, nome: maiuscula(nome), mudo: true, estilo: { background: hex },
  })),
];
const TRILHO_ARCO = "linear-gradient(90deg, #1b1b1b, #a33, #ca2 35%, #3c5 55%, #2bd 75%, #64f)";

function Ajustes({ controle: k, cores, luz: l, efeito: e }: { controle: ControleLuz; cores: ControleCores; luz: Luz; efeito: Efeito | undefined }) {
  if (desligada(l)) return <p>Escolha um efeito para acender a luz lateral.</p>;
  if (!e) return <p>O app não conhece o efeito que está no teclado (código {l.modo}). Escolha outro para poder ajustar.</p>;
  const o = k.original && !desligada(k.original) ? k.original : null;
  const travado = k.soLeitura !== null;
  const hex = l.cor?.tipo === "fixa" ? l.cor.hex : null;
  const pronta = hex !== null && hex in CORES;
  const ajustar = (campo: "brilho" | "velocidade") => ({
    desativado: travado,
    aoMover: (v: number, porTecla: boolean) => k.rascunhar({ [campo]: v }, porTecla),
    aoSoltar: (v: number) => k.gravar({ [campo]: v }),
    aoLargar: k.concluir,
    aoCancelar: k.descartar,
    marca: o && o[campo] !== null && l[campo] !== null && o[campo] !== l[campo] ? <Era>{o[campo]}</Era> : null,
  });
  const brilho = (
    <Deslizante
      nome="Brilho" valor={l.brilho} max={k.catalogo!.brilhoMax}
      trilho={hex ? `linear-gradient(90deg, #1b1b1b, ${hex})` : TRILHO_ARCO} {...ajustar("brilho")}
    />
  );
  if (k.alvo === "principal" && e.modo === POR_TECLA) return <AjustesDasCores luz={l} efeito={e} controle={k} cores={cores} brilho={brilho} />;
  return (
    <>
      {!e.escolhivel ? <Vazio nome="Cor">O app ainda não ajusta a cor deste efeito.</Vazio>
        : !e.cor ? <Vazio nome="Cor">Este efeito percorre as cores sozinho.</Vazio>
        : (
          <Linha nome="Cor">
            <div className="cores">
              <Grupo
                rotulo="Cor" classe="amostras" itens={ITENS_COR} desativado={travado}
                marcado={l.cor?.tipo === "arcoIris" ? ARCO : pronta ? hex : null}
                aoEscolher={(cor) => k.gravar({ cor })} aoAndar={(cor) => k.rascunhar({ cor }, true)}
              />
              <OutraCor
                hex={hex} marcada={hex !== null && !pronta} desativado={travado}
                aoEspiar={(h) => k.espiar(h ? { cor: { tipo: "fixa", hex: h } } : null)}
                aoEscolher={(h) => k.gravar({ cor: { tipo: "fixa", hex: h } })}
              />
              {l.cor?.tipo === "desconhecida" && <span>{textoCor(l.cor)}</span>}
              {o?.cor && l.cor && !mesmaCor(o.cor, l.cor) && (
                <Era rotulo={`era ${textoCor(o.cor)}`}>
                  <span className={o.cor.tipo === "arcoIris" ? "amostra arco" : "amostra"} style={o.cor.tipo === "fixa" ? { background: o.cor.hex } : undefined} />
                </Era>
              )}
            </div>
          </Linha>
        )}
      {brilho}
      {e.velocidade
        ? <Deslizante nome="Velocidade" valor={l.velocidade} max={l.velocidadeMax} {...ajustar("velocidade")} />
        : <Vazio nome="Velocidade">{e.escolhivel ? "Este efeito não se move." : "O app ainda não ajusta a velocidade deste efeito."}</Vazio>}
      {e.escolhivel && e.opcoes.length > 0 && (
        <Linha nome="Direção">
          <Grupo
            rotulo="Direção" classe="opcoes" desativado={travado} marcado={l.opcao?.codigo ?? null}
            itens={e.opcoes.map((p) => ({ id: p.codigo, valor: p.codigo, nome: maiuscula(p.nome) }))}
            aoEscolher={(opcao) => k.gravar({ opcao })} aoAndar={(opcao) => k.rascunhar({ opcao }, true)}
          />
          {o && o.modo === l.modo && o.opcao && o.opcao.codigo !== l.opcao?.codigo && <Era>{o.opcao.nome ?? o.opcao.codigo}</Era>}
        </Linha>
      )}
    </>
  );
}

/** Módulo Luz: luz das teclas (F07) e luz lateral (F08). */
export function MesaLuz({ controle: k, cores, falha }: { controle: ControleLuz; cores: ControleCores; falha?: string }) {
  const { luz: l, catalogo: c, original: o } = k;
  const alvos = ALVOS.map((a): Item<AlvoLuz> => ({ id: a, valor: a, nome: NOME_ALVO[a] }));
  // Os que dependem de função própria só aparecem se já estiverem no teclado.
  const efeitos = c && l ? c.efeitos.filter((e) => e.escolhivel || e.modo === l.modo) : [];
  const efeito = efeitos.find((e) => e.modo === l?.modo);
  return (
    <div className="luz">
      <section>
        <div className="topo-luz">
          <Grupo rotulo="Qual luz mudar" classe="alvos" itens={alvos} marcado={k.alvo} aoEscolher={k.abrirAlvo} />
          {o && l && o.modo !== l.modo && <span className="era">efeito era {o.nome ?? o.modo}</span>}
        </div>
        {l ? (
          <Grupo
            rotulo="Efeito" classe="efeitos" linhas={Math.max(3, Math.ceil(efeitos.length / 4))}
            itens={efeitos.map((e) => ({ id: e.modo, valor: e.modo, nome: e.nome }))}
            marcado={l.modo} desativado={k.soLeitura !== null}
            aoEscolher={(modo) => k.gravar({ modo })} aoAndar={(modo) => k.rascunhar({ modo }, true)}
            aoEspiar={(modo) => k.espiar(modo === null || modo === l.modo ? null : { modo })}
          />
        ) : <p>Não foi lido{falha ? `. ${falha}` : ""}.</p>}
      </section>
      {l && c && (
        <section className="ajustes" aria-label={efeito ? `Ajustes do efeito ${efeito.nome}` : "Ajustes"}>
          <Ajustes key={k.alvo} controle={k} cores={cores} luz={l} efeito={efeito} />
        </section>
      )}
    </div>
  );
}
