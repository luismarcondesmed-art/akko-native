import { useEffect, useMemo, useRef, type KeyboardEvent, type RefObject } from "react";
import { Acao } from "../Acao";
import { Grupo, type Item } from "../Grupo";
import { Andamento, AvisoDeSenha } from "../copias/Andamento";
import type { ControleCopias } from "../copias/useCopias";
import type { ControleMacros } from "../macros/useControleMacros";
import { quantos } from "../copias/textos";
import { GRUPOS, NADA, macroDaFuncao, emOrdem, grupoDaFuncao, iguais, nomeDaParte, nomeFuncao, normal, procurar, textoFuncao, tituloDaTecla, type GrupoDeFuncao } from "./funcoes";
import { FALTA_COPIA, FN_FIXA } from "./textos";
import type { ControleTeclas } from "./useControleTeclas";

const nada = () => {};
/** Segurar Enter repetiria o clique no botão que recebe o foco. */
const semRepetir = (e: KeyboardEvent) => e.key === "Enter" && e.repeat && e.preventDefault();
const ABAS: Item<GrupoDeFuncao>[] = GRUPOS.map((g) => ({ ...g, valor: g.id }));

interface Props {
  controle: ControleTeclas;
  busca: RefObject<HTMLInputElement | null>;
  copias: ControleCopias;
  macros: ControleMacros;
}

const nomeNaLista = (valor: string) => textoFuncao(valor).replace(/^m/, "M");
/** Como a macro toca e como para: dito antes de gravar, na própria opção. */
function detalheDaMacro(valor: string, itens: ControleTeclas["itensDeMacro"]): string | undefined {
  const m = macroDaFuncao(valor);
  const item = m && itens?.[m.indice];
  if (!item) return undefined;
  const vezes = item.macro?.repeticoes;
  const como = [vezes ? `Toca ${quantos(vezes, "vez", "vezes")} a cada toque.` : "Toca a cada toque.", "Um toque começa, outro para.", "Repete até você soltar a tecla."][m.tipo];
  return `${item.nome ? `${item.nome}. ` : ""}${como}`;
}

/** Módulo Teclas: a tecla escolhida no desenho à esquerda, o que ela pode fazer à direita. */
export function MesaTeclas({ controle: k, busca, copias, macros }: Props) {
  if (k.soLeitura) return <Sem>Ligue o cabo USB para ver e mudar o que cada tecla faz.</Sem>;
  if (k.perfil === null) return <Sem>O perfil ativo não foi lido, e cada perfil tem as suas teclas. Use “Ler de novo” no módulo Teclado.</Sem>;
  if (k.falhaAoLer) {
    return (
      <div className="sem-teclas">
        <p className="alerta">Não deu para ler as teclas. {k.falhaAoLer}</p>
        <button type="button" className="botao" onClick={k.lerDeNovo}>Tentar de novo</button>
      </div>
    );
  }
  return (
    <div className="teclas">
      <Escolhida controle={k} />
      {k.pergunta ? <Antes controle={k} copias={copias} /> : <Funcoes controle={k} busca={busca} macros={macros} />}
    </div>
  );
}

const Sem = ({ children }: { children: string }) => <div className="sem-teclas"><p>{children}</p></div>;

function Escolhida({ controle: k }: { controle: ControleTeclas }) {
  const { atual, fabrica, original } = k;
  const deFabrica = atual !== null && fabrica !== null && iguais(atual, fabrica);
  const frase = atual === null ? null
    // Ainda não é o que a tecla faz.
    : k.aCaminho ? `Gravando a mudança no perfil ${k.perfil}.`
    : deFabrica ? (k.fixa ? null : "Faz o que está escrito nela.")
      : iguais(atual, NADA) ? `Não faz nada no perfil ${k.perfil}.`
        : `Agora faz ${nomeFuncao(atual)} no perfil ${k.perfil}.`;
  // Só quando os dois caminhos de volta levam a lugares diferentes.
  const doisCaminhos = k.podeVoltar && !deFabrica && original && fabrica && !iguais(original, fabrica);
  return (
    <section className="tecla-atual" aria-label="Tecla escolhida">
      <h2>{tituloDaTecla(k.escolhida)}</h2>
      {k.fixa && <p>{FN_FIXA}</p>}
      {frase && <p>{frase}</p>}
      {k.desconhecida && !k.fixa && !k.pergunta && (
        <p><b>Se você trocar, não tem volta pelo app:</b> ele não sabe gravar essa função, nem ao desfazer.</p>
      )}
      {k.semVolta && <p>Antes era {nomeFuncao(k.semVolta)}, que o app não sabe gravar de volta.</p>}
      {atual !== null && !k.pergunta && (!k.fixa || !deFabrica) && (
        <div className="acoes-tecla">
          <Acao pode={k.livre && !deFabrica} dica={fabrica ? `Função de fábrica: ${nomeFuncao(fabrica)}` : undefined} aoClicar={k.restaurar}>Restaurar tecla</Acao>
          {!k.fixa && <Acao pode={k.livre && !iguais(atual, NADA)} aoClicar={() => k.gravar(NADA)}>Desativar</Acao>}
        </div>
      )}
      {doisCaminhos && (
        <dl>
          <div><dt>Restaurar tecla</dt><dd>{nomeFuncao(fabrica)}, de fábrica</dd></div>
          <div><dt>Voltar ao original</dt><dd>{nomeFuncao(original)}, como era antes do app</dd></div>
        </dl>
      )}
    </section>
  );
}

/** Funções que são teclas comuns, pelo código HID. */
const uso = (valor: string) => (/^0000..00$/.test(normal(valor)) ? parseInt(normal(valor).slice(4, 6), 16) : -1);
const FALTAM = ["Escolha 2 ou 3 teclas na lista.", "Falta pelo menos mais uma.", "Cabe mais uma.", "Três é o máximo: tire uma para trocar."];

/** A soma que está sendo montada. Só grava no botão: com duas teclas, ainda pode vir a terceira. */
function Combinacao({ controle: k }: { controle: ControleTeclas }) {
  const caixa = useRef<HTMLDivElement>(null);
  const partes = k.combinacao.partes!;
  return (
    <div className="combinacao" ref={caixa}>
      <div className="soma">
        {partes.map((p, i) => (
          <span key={p}>
            {i > 0 && "+ "}
            <button
              type="button" className="botao" onKeyDown={semRepetir} aria-label={`Tirar ${nomeDaParte(p)} da combinação`}
              onClick={(e) => {
                // O segundo clique cairia na parte que tomou o lugar desta.
                if (e.detail > 1) return;
                k.combinacao.mudar(p);
                // O botão some: o foco passa ao primeiro que ficou.
                requestAnimationFrame(() => document.activeElement === document.body && caixa.current?.querySelector("button")?.focus());
              }}
            >
              {nomeDaParte(p)} <span aria-hidden>×</span>
            </button>
          </span>
        ))}
        <Acao pode={k.livre && k.combinacao.pronta} aoClicar={k.combinacao.gravar}>Gravar em {tituloDaTecla(k.escolhida)}</Acao>
      </div>
      <p role="status">{partes.length > 0 && `${partes.map(nomeDaParte).join("+")}. `}{FALTAM[partes.length]}</p>
    </div>
  );
}

function Funcoes({ controle: k, busca, macros }: Pick<Props, "controle" | "busca" | "macros">) {
  const { partes } = k.combinacao;
  const combinaveis = partes && k.catalogo?.combinaveis;
  const lista = useRef<HTMLDivElement>(null);
  const procurando = k.busca.trim() !== "";
  const itens = useMemo(() => {
    const todas = emOrdem(k.funcoes ?? []).filter((f) => !combinaveis || combinaveis.includes(uso(f.valor)));
    const vistas = procurando ? procurar(todas, k.busca) : todas.filter((f) => grupoDaFuncao(f.valor) === k.grupo && f.valor !== NADA);
    return vistas.map((f): Item<string> => ({ id: normal(f.valor), valor: f.valor, nome: macroDaFuncao(f.valor) ? nomeNaLista(f.valor) : nomeFuncao(f.valor), detalhe: detalheDaMacro(f.valor, k.itensDeMacro) }));
  }, [k.funcoes, k.busca, k.grupo, procurando, combinaveis, k.itensDeMacro]);
  const marcado = k.atual && normal(k.atual);
  const abas = combinaveis ? ABAS.filter((a) => k.funcoes?.some((f) => grupoDaFuncao(f.valor) === a.id && combinaveis.includes(uso(f.valor)))) : ABAS.filter((a) => a.id !== "macros" || k.comMacros);
  const nasMacros = !procurando && k.grupo === "macros";
  const combinar = useRef<HTMLButtonElement>(null);
  const combinando = partes !== null;
  const antes = useRef(combinando);
  useEffect(() => {
    // Gravou: os botões da soma somem.
    if (antes.current && !combinando && document.activeElement === document.body) combinar.current?.focus();
    antes.current = combinando;
  }, [combinando]);
  const primeira = () => lista.current?.querySelector<HTMLElement>('button[tabindex="0"]')?.focus();
  return (
    <section className="funcoes" aria-label="Função da tecla">
      <div className="busca">
        <input
          ref={busca} type="search" placeholder="Buscar função" aria-label="Buscar função" title="Ctrl+F" spellCheck={false}
          value={k.busca} onChange={(e) => k.procurar(e.target.value)}
          onKeyDown={(e) => {
            if (e.key !== "Enter" && e.key !== "ArrowDown") return;
            e.preventDefault();
            primeira();
          }}
        />
        <Grupo rotulo="Grupo de funções" classe="grupos" itens={abas} marcado={procurando ? null : k.grupo} aoEscolher={k.abrirGrupo} />
        {k.combinacao.pode && (
          <button ref={combinar} type="button" className="texto combinar" aria-pressed={combinando} onKeyDown={semRepetir} onClick={k.combinacao.alternar}>
            {combinando ? "Sair da combinação" : "Combinar teclas"}
          </button>
        )}
        {combinando && <Combinacao controle={k} />}
      </div>
      <div className="lista" ref={lista}>
        {itens.length > 0 ? (
          // As setas só movem o foco: gravar é com Enter, Espaço ou clique.
          <Grupo
            rotulo={combinando ? "Teclas da combinação" : "Funções"} classe={!procurando && k.grupo === "letras" ? "efeitos curtas" : nasMacros ? "efeitos largas" : "efeitos"} quebra itens={itens} marcado={combinando ? null : marcado}
            varios={partes ?? undefined} desativado={k.fixa} aoEscolher={combinando ? (v) => k.combinacao.mudar(normal(v)) : k.gravar} aoAndar={nada}
          />
        ) : nasMacros ? (
          <p role="status">{macros.lendo ? `Lendo as macros. ${macros.andamento ? `${macros.andamento.feitos} de ${macros.andamento.total}.` : ""}`
            : macros.falhou ? <>Não deu para ler as macros. <button type="button" className="texto" onClick={macros.lerDeNovo}>Tentar de novo</button></>
              : macros.pendente >= 0 ? "Uma gravação de macro parou no meio. Resolva no módulo Macros antes de usar uma delas."
                : "Nenhuma macro gravada ainda. Crie uma no módulo Macros."}</p>
        ) : k.funcoes && <p role="status">Nada com “{k.busca.trim()}”. Tente “volume” ou “seta”.</p>}
      </div>
    </section>
  );
}

/** O que a pessoa precisa saber antes de gravar. Ocupa o lugar da lista até ter resposta. */
function Antes({ controle: k, copias }: Pick<Props, "controle" | "copias">) {
  const caixa = useRef<HTMLElement>(null);
  const { motivo, pedido } = k.pergunta!;
  useEffect(() => {
    // No título, não no botão: Enter segurado responderia sozinho.
    const el = caixa.current;
    el?.focus();
    return () => {
      requestAnimationFrame(() => {
        if (document.activeElement === document.body) document.querySelector<HTMLElement>('.lista [tabindex="0"]')?.focus();
      });
    };
  }, [motivo]);
  const { listar } = copias;
  // Só para saber em que pasta a cópia vai ficar.
  useEffect(() => void listar(), [listar]);
  const troca = `${tituloDaTecla(pedido.indice)} para ${pedido.valor === null || iguais(pedido.valor, NADA) ? "nada" : nomeFuncao(pedido.valor)}`;
  const semVolta = motivo === "semVolta";
  return (
    <section className="antes" ref={caixa} tabIndex={-1} aria-labelledby="antes-titulo">
      <h2 id="antes-titulo">{semVolta ? "Esta troca não tem volta pelo app" : "Antes, uma cópia de segurança"}</h2>
      {semVolta ? (
        <p>{tituloDaTecla(pedido.indice)} hoje faz {nomeFuncao(k.atual ?? "")}, e o app não sabe gravar isso. Depois de trocar, não dá para voltar por aqui, nem com Desfazer ou Voltar ao original.</p>
      ) : (
        <>
          <p>{FALTA_COPIA[motivo](pedido.perfil)} O app só troca uma tecla depois de guardar como as outras estão. Leva uns 12 segundos e não muda nada no teclado.</p>
          <p><b>Se alguma macro digita uma senha, ela vai junto.</b> <AvisoDeSenha pasta={copias.lista?.pasta} /></p>
        </>
      )}
      {k.criando ? <Andamento controle={copias} /> : (
        <div className="acoes-tecla">
          <Acao pode={semVolta ? k.livre : !copias.operacao} aoClicar={k.responder}>
            {semVolta ? `Trocar ${troca}` : `Fazer cópia e trocar ${troca}`}
          </Acao>
          <Acao pode aoClicar={k.desistir}>Não trocar</Acao>
        </div>
      )}
    </section>
  );
}
