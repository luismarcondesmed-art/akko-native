import { useEffect, useRef, useState } from "react";
import { Acao } from "../Acao";
import { Grupo, type Item } from "../Grupo";
import type { Copia, Resumo } from "../teclado/tipos";
import { Andamento, AvisoDeSenha } from "./Andamento";
import { Diferencas } from "./Diferencas";
import { Linha } from "./Linha";
import { comPonto, curto, nomeCopia, nomeDado, nomeItem, nomesItens, quantos, textoData, textoValor } from "./textos";
import type { ControleCopias } from "./useCopias";

const NOVA = "";
type Vista = "conteudo" | "comparacao";

const detalhe = (r: Resumo) => [
  nomeDado(r.arquivo) && textoData(r.criadaEm),
  r.perfil === null ? "perfil não lido" : `perfil ${r.perfil}`,
  !r.completa && (r.faltando.length === 1 ? "falta 1 item" : `faltam ${r.faltando.length} itens`),
].filter(Boolean).join(", ");

interface Props {
  controle: ControleCopias;
  /** Só pelo cabo dá para ler o teclado inteiro. */
  peloCabo: boolean;
  /** Item da comparação contornado no desenho. */
  noDesenho: string | null;
  mostrarNoDesenho(item: string): void;
}

/** As cópias guardadas no computador. Só ver e comparar: restaurar não existe. */
export function MesaCopias({ controle: k, ...resto }: Props) {
  const lista = useRef<HTMLDivElement>(null);
  // Ao abrir, e quando o botão que tinha o foco some: a cópia ficou pronta, a leitura parou.
  useEffect(() => {
    if (document.activeElement && document.activeElement !== document.body) return;
    lista.current?.querySelector<HTMLElement>('[aria-checked="true"]')?.focus();
  }, [k.escolhida, k.operacao]);
  // A pessoa pode ter mexido na pasta pelo Explorador.
  const { listar } = k;
  useEffect(() => {
    const aoVoltar = () => void listar();
    window.addEventListener("focus", aoVoltar);
    return () => window.removeEventListener("focus", aoVoltar);
  }, [listar]);

  const itens: Item<string | null>[] = [
    { id: NOVA, valor: null, nome: "Nova cópia" },
    ...(k.lista?.copias ?? []).map((r) => ({ id: r.arquivo, valor: r.arquivo, nome: nomeCopia(r), detalhe: detalhe(r) })),
  ];
  return (
    <div className="copias">
      <div className="guardadas" ref={lista}>
        <Grupo rotulo="Cópias de segurança" classe="pilha" itens={itens} marcado={k.escolhida ?? NOVA} aoEscolher={k.escolher} />
        {k.falhaDaLista && <p className="alerta">{k.falhaDaLista}</p>}
        {k.lista && k.lista.recusadas.length > 0 && (
          <section className="recusadas">
            <h3>Não dá para abrir</h3>
            {k.lista.recusadas.map((r) => <p key={r.arquivo}><b>{curto(r.arquivo, 80)}</b> {comPonto(r.motivo)}</p>)}
          </section>
        )}
      </div>
      {/* Rola sozinha: precisa receber foco para rolar pelo teclado. */}
      <div className="copia" key={k.escolhida} role="region" aria-label="Cópia escolhida" tabIndex={0}>
        <Andamento controle={k} />
        {k.escolhida === null ? <Nova controle={k} peloCabo={resto.peloCabo} />
          : k.falhaAoAbrir ? <p className="alerta">{k.falhaAoAbrir}</p>
            : k.aberta && <Aberta controle={k} copia={k.aberta} {...resto} />}
      </div>
    </div>
  );
}

function Nova({ controle: k, peloCabo }: Pick<Props, "controle" | "peloCabo">) {
  const pasta = k.lista?.pasta;
  return (
    <>
      <div className="topo-copia">
        <div>
          <h2>Guardar o que está no teclado</h2>
          <p>Teclas dos 4 perfis, camadas Fn, macros, cores por tecla, luzes e ajustes. As animações ficam de fora: o teclado não deixa lê-las.</p>
        </div>
        <Acao pode={peloCabo && !k.operacao} aoClicar={k.criar}>Fazer cópia</Acao>
      </div>
      <p>{peloCabo ? "Leva uns 12 segundos. Nada muda no teclado." : <b>Para fazer uma cópia, ligue o cabo USB.</b>}</p>
      <h3>Se alguma macro digita uma senha, ela vai junto</h3>
      <p>
        <AvisoDeSenha pasta={pasta} />
      </p>
      {pasta && <><h3>Onde ficam</h3><p>{pasta}</p></>}
    </>
  );
}

function Aberta({ controle: k, copia, ...resto }: Props & { copia: Copia }) {
  const [vista, setVista] = useState<Vista>("comparacao");
  const r = copia.resumo;
  return (
    <>
      <div className="topo-copia">
        <div>
          <h2>{nomeCopia(r)}</h2>
          <p>
            {nomeDado(r.arquivo) && `${textoData(r.criadaEm)}. `}Firmware {curto(r.teclado.firmware, 20)}.{" "}
            {r.perfil === null
              ? "O desenho mostra as luzes da cópia. O perfil ativo não foi lido: não se sabe de qual deles elas são."
              : `O desenho mostra as luzes da cópia, de quando o perfil ${r.perfil} estava ativo.`}
          </p>
        </div>
        <Acao pode={resto.peloCabo && !k.operacao} aoClicar={() => { setVista("comparacao"); void k.comparar(r.arquivo); }}>Comparar com o teclado</Acao>
      </div>
      {!resto.peloCabo && <p><b>Para comparar, ligue o cabo USB.</b></p>}
      {k.comparacao && (
        <Grupo rotulo="O que ver" classe="opcoes" marcado={vista} aoEscolher={setVista} itens={VISTAS} />
      )}
      {k.comparacao && vista === "comparacao" ? <Diferencas {...k.comparacao} {...resto} /> : <Conteudo copia={copia} />}
      <Ressalvas itens={copia.itens} />
    </>
  );
}

const VISTAS: Item<Vista>[] = [
  { id: "comparacao", valor: "comparacao", nome: "Diferenças" },
  { id: "conteudo", valor: "conteudo", nome: "Conteúdo" },
];

const AJUSTES = ["luzPrincipal", "luzLateral", "sono", "opcoes", "debounce"];

function Conteudo({ copia }: { copia: Copia }) {
  const faltando = copia.itens.filter((i) => i.situacao === "faltando");
  const contar = (base: RegExp, um: string, varios: string) => {
    const todos = copia.itens.filter((i) => base.test(i.item));
    const vazios = todos.filter((i) => i.situacao === "vazio").length;
    const lidos = todos.filter((i) => i.situacao !== "faltando").length;
    return `${lidos} de ${quantos(todos.length, um, varios)}${vazios ? `, ${vazios} sem nada` : ""}`;
  };
  return (
    <>
      {faltando.length > 0 && (
        <section>
          <h3>Não foi lido</h3>
          <dl>{faltando.map((i) => <Linha key={i.item} nome={nomeItem(i.item)}>{i.motivo && comPonto(i.motivo)}</Linha>)}</dl>
        </section>
      )}
      <section>
        <h3>O que tem na cópia</h3>
        <dl>
          {AJUSTES.map((i) => {
            const texto = textoValor(i, copia.valores);
            return texto && <Linha key={i} nome={nomeItem(i)}>{texto}</Linha>;
          })}
          <Linha nome="Teclas">{contar(/^teclas/, "perfil", "perfis")}</Linha>
          <Linha nome="Camadas Fn">{contar(/^fn/, "camada", "camadas")}</Linha>
          <Linha nome="Macros">{contar(/^macro/, "macro", "macros")}</Linha>
          <Linha nome="Cores por tecla">{contar(/^cores/, "padrão", "padrões")}</Linha>
        </dl>
      </section>
    </>
  );
}

/** Vale para as duas vistas: um item igual também pode ser duvidoso. */
function Ressalvas({ itens }: Pick<Copia, "itens">) {
  const ressalvas = new Map<string, string[]>();
  for (const { item, ressalva } of itens) {
    if (ressalva) ressalvas.set(ressalva, [...(ressalvas.get(ressalva) ?? []), item]);
  }
  if (!ressalvas.size) return null;
  return (
    <section>
      <h3>Lido, mas com dúvida</h3>
      <dl>{[...ressalvas].map(([texto, nomes]) => <Linha key={texto} nome={nomesItens(nomes)}>{comPonto(texto)}</Linha>)}</dl>
    </section>
  );
}
