import { useEffect, useId, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { Acao } from "../Acao";
import { Grupo, type Item } from "../Grupo";
import { Andamento, AvisoDeSenha } from "../copias/Andamento";
import type { ControleCopias } from "../copias/useCopias";
import { useDepoisDe } from "../teclado/useMostrado";
import { BYTES, INSERIVEIS, MAXIMO, SEGURAVEIS, VAZIA, bytesDe, mesma, nomeDoCodigo, type Passo } from "./macro";
import { FALTA_COPIA_DA_MACRO, NAO_SE_SABE, NAO_TIRE, SEM_SENHAS, dicaDoPasso, nomeDoPasso, nomeMacro, resumoDa, situacaoDe, textoTempo } from "./textos";
import type { ControleMacros } from "./useControleMacros";

/** Bem acima do que uma gravação leva, quase toda em esperas e releituras. */
const DEMORA = 40_000;

interface Props {
  controle: ControleMacros;
  copias: ControleCopias;
}

/** Módulo Macros: qual macro à esquerda, o que ela faz à direita. */
export function MesaMacros({ controle: k, copias }: Props) {
  if (k.soLeitura) return <div className="sem-teclas"><p>As macros só podem ser lidas pelo cabo. Ligue o cabo USB para ver e mudar.</p></div>;
  if (k.falhou && !k.vistas) {
    return (
      <div className="sem-teclas">
        <p className="alerta">Não deu para ler as macros. Nada mudou no teclado.</p>
        <button type="button" className="botao" onClick={k.lerDeNovo}>Tentar de novo</button>
      </div>
    );
  }
  if (!k.item) return <div className="sem-teclas"><Lendo controle={k} /></div>;
  return (
    <div className="macros">
      <Escolhida controle={k} />
      {k.emVoo ? <Gravando controle={k} /> : k.pergunta ? <Antes controle={k} copias={copias} /> : <Conteudo controle={k} />}
    </div>
  );
}

function Lendo({ controle: k }: { controle: ControleMacros }) {
  const { andamento: a } = k;
  return (
    <div className="lendo-macros">
      <p role="status">{k.recomecou ? "Algo mudou no teclado, e a leitura das macros recomeçou." : "Lendo as macros. Leva uns 10 segundos, e o resto do app continua funcionando."}</p>
      <div className="andamento">
        <progress aria-label="Leitura das macros" value={a?.feitos ?? 0} max={a?.total ?? 1} />
        <span>{a ? `${a.feitos} de ${a.total}` : "Começando"}</span>
      </div>
    </div>
  );
}

function Escolhida({ controle: k }: { controle: ControleMacros }) {
  const { indice, visiveis } = k;
  const item = k.item!;
  const itens = visiveis.map((i): Item<number> => {
    const m = k.vistas!.itens[i];
    const cheia = m.situacao !== "vazia" && m.situacao !== "naoSeSabe";
    return { id: i, valor: i, nome: String(i + 1), dica: `${m.nome ?? nomeMacro(i)}. ${situacaoDe(m)}`, classe: cheia ? "cheia" : undefined };
  });
  const naoTestadas = 16 - k.vistas!.itens.filter((_, i) => k.liberada(i)).length;
  const { desfazer, voltar, limpar } = k;
  return (
    <section className="tecla-atual" aria-label="Macro escolhida">
      {/* As setas só movem o foco: abrir outra pode perguntar sobre o rascunho. */}
      {itens.length > 1 && <Grupo rotulo="Macro" classe="opcoes numeros" quebra itens={itens} marcado={indice} aoEscolher={k.escolher} aoAndar={() => {}} />}
      <h2>{nomeMacro(indice)}</h2>
      {/* Em uso já diz que está gravada. */}
      {(k.mudou || !k.emUso) && <p>{k.mudou && k.meu && item.situacao !== "incompleta" ? <b>Ainda não está no teclado.</b> : situacaoDe(item)}</p>}
      {k.impedimento && <p className="impede">{k.impedimento}</p>}
      {k.vaga >= 0 && (k.emUso || item.situacao === "preservada") && k.macro.eventos.length > 0 && k.pendente < 0 && !k.emVoo && !k.pergunta && (
        <div className="acoes-tecla"><Acao pode={!k.capturando} aoClicar={k.levarParaVaga}>Continuar na {nomeMacro(k.vaga)}</Acao></div>
      )}
      {(item.situacao === "editavel" || item.situacao === "preservada") && !k.mudou && <Nome key={`${indice} ${item.nome}`} controle={k} />}
      {item.situacao !== "incompleta" && !k.pergunta && !k.emVoo && !k.capturando && (desfazer.pode || voltar.pode || limpar.pode) && (
        <div className="acoes-tecla">
          {desfazer.pode && <Acao pode aoClicar={desfazer.fazer}>Voltar à anterior</Acao>}
          {voltar.pode && <Acao pode dica="Como era antes do app" aoClicar={voltar.fazer}>Voltar ao original</Acao>}
          {limpar.pode && <Acao pode aoClicar={limpar.fazer}>Esvaziar</Acao>}
        </div>
      )}
      {k.lendo && <Lendo controle={k} />}
      {k.falhou && (
        <>
          <p className="alerta">Não deu para ler as macros de novo.</p>
          <div className="acoes-tecla"><Acao pode aoClicar={k.lerDeNovo}>Tentar de novo</Acao></div>
        </>
      )}
      {naoTestadas > 0 && !k.impedimento && (
        <p className="nota">{naoTestadas === 1 ? "A outra ainda não foi testada" : `As outras ${naoTestadas} ainda não foram testadas`} neste teclado.</p>
      )}
    </section>
  );
}

/** Fica no computador; o teclado não guarda nomes. */
function Nome({ controle: k }: { controle: ControleMacros }) {
  const gravado = k.item!.nome ?? "";
  const [texto, setTexto] = useState(gravado);
  const cancelou = useRef(false);
  return (
    <label className="campo">
      Nome
      <input
        type="text" maxLength={40} autoComplete="off" spellCheck={false} value={texto} placeholder="Só neste computador"
        onChange={(e) => setTexto(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter" && !e.repeat) k.nomear(texto);
          if (e.key !== "Escape") return;
          cancelou.current = true;
          setTexto(gravado);
          e.currentTarget.blur();
        }}
        onBlur={() => {
          if (!cancelou.current && document.hasFocus()) k.nomear(texto);
          cancelou.current = false;
        }}
      />
    </label>
  );
}

/** Um número de 1 a 65535. Um que não serve fica à vista, marcado, até ser corrigido. */
function Numero({ controle: k, rotulo, valor, aoMudar }: { controle: ControleMacros; rotulo: string; valor: number; aoMudar(n: number): void }) {
  const id = useId();
  const [texto, setTexto] = useState(String(valor));
  const [visto, setVisto] = useState(valor);
  if (visto !== valor) {
    setVisto(valor);
    setTexto(String(valor));
  }
  const n = /^\d{1,5}$/.test(texto.trim()) ? Number(texto) : 0;
  const serve = n >= 1 && n <= MAXIMO;
  const { invalidos } = k;
  useEffect(() => {
    const todos = invalidos.current;
    if (!serve) todos.add(id);
    return () => void todos.delete(id);
  }, [serve, id, invalidos]);
  const confirmar = () => serve && n !== valor && aoMudar(n);
  return (
    <input
      type="text" inputMode="numeric" autoComplete="off" className="numero" aria-label={rotulo} title={`De 1 a ${MAXIMO}`}
      aria-invalid={!serve} readOnly={!k.editavel || k.capturando} value={texto}
      onFocus={(e) => e.target.select()} onChange={(e) => setTexto(e.target.value)} onBlur={confirmar}
      onKeyDown={(e) => {
        if (e.key === "Enter" && !e.repeat) confirmar();
        if (e.key === "Escape") setTexto(String(valor));
      }}
    />
  );
}

function Conteudo({ controle: k }: { controle: ControleMacros }) {
  const { situacao } = k.item!;
  if (situacao === "incompleta") return <Interrompida controle={k} />;
  if (k.alheio !== null) {
    return (
      <section className="antes">
        <h2>Há outra macro em andamento</h2>
        <p>A {nomeMacro(k.alheio)} tem mudanças que ainda não estão no teclado. Grave ou descarte antes de mexer nesta.</p>
        <div className="acoes-tecla"><Acao pode aoClicar={() => k.escolher(k.alheio!)}>Abrir a {nomeMacro(k.alheio)}</Acao></div>
      </section>
    );
  }
  if (situacao === "intocavel") {
    return <section className="antes"><p>Existe algo guardado aqui, mas não no formato que o app conhece. Ele não mostra o conteúdo e não mexe nele.</p></section>;
  }
  if (situacao === "preservada" && !k.meu) {
    return (
      <section className="antes">
        <h2>Esta macro não pode ser editada aqui</h2>
        <p>Ela tem algo que o app não cria, como movimento do mouse. {k.podeUsar ? "Você pode usá-la em uma tecla como está" : "Ela continua no teclado como está"}{k.liberada(k.indice) ? " ou montar outra no lugar." : "."}</p>
        {k.liberada(k.indice) && <div className="acoes-tecla"><Acao pode aoClicar={k.comecarOutra}>Montar outra no lugar</Acao></div>}
      </section>
    );
  }
  return <Editor controle={k} />;
}

function Editor({ controle: k }: { controle: ControleMacros }) {
  const { macro, base, marcado, capturando, captura } = k;
  const caixa = useRef<HTMLDivElement>(null);
  const [inserindo, setInserindo] = useState(false);
  const vazia = k.passos.length === 0;
  const vivos = captura.vivos.length;
  /** O resumo acompanha a captura. */
  const mostrada = capturando ? { ...macro, eventos: [...macro.eventos, ...captura.vivos] } : macro;
  useEffect(() => {
    // O que acaba de ser capturado fica à vista.
    if (capturando && caixa.current) caixa.current.scrollTop = caixa.current.scrollHeight;
  }, [capturando, vivos]);
  const itens = k.passos.map((p): Item<Passo> => ({ id: p.em, valor: p, nome: nomeDoPasso(p), dica: dicaDoPasso(p), detalhe: textoTempo(p.segura + p.espera) }));
  const tirar = (p: Passo) => {
    k.tirar(p);
    requestAnimationFrame(() => document.activeElement === document.body && document.querySelector<HTMLElement>('.sequencia [tabindex="0"], .capturar')?.focus());
  };
  return (
    <section className="editor" aria-label="Conteúdo da macro">
      {k.editavel && (
        <div className="topo-macro">
          <button
            type="button" className="botao capturar"
            onKeyDown={(e) => e.key === "Enter" && e.repeat && e.preventDefault()}
            onClick={(e) => {
              // O segundo clique de um clique duplo começaria ou pararia outra vez.
              if (e.detail > 1) return;
              setInserindo(false);
              if (capturando) captura.parar();
              else k.capturar();
            }}
          >
            {capturando ? "Parar" : vazia ? "Capturar" : "Capturar mais"}
          </button>
          <p>{SEM_SENHAS}</p>
        </div>
      )}
      <p role="status" className="capturando">
        {capturando && <><b>Capturando.</b> Esc não encerra: use Parar ou troque de janela.{captura.recusada && ` ${captura.recusada} não entra em macro.`}</>}
      </p>
      <div
        className="sequencia" ref={caixa}
        onKeyDown={(e) => {
          if (e.key === "Escape") k.desmarcar();
          const alvo = e.target as HTMLElement;
          const p = e.key === "Delete" && k.editavel && alvo.closest(".passos") && k.passos[[...alvo.parentElement!.children].indexOf(alvo)];
          if (p && !e.repeat) tirar(p);
        }}
      >
        {!vazia && (
          <Grupo rotulo="Sequência" classe="passos" quebra itens={itens} marcado={marcado?.em ?? null} varios={marcado ? [marcado.em] : []} aoEscolher={(p) => { setInserindo(false); k.marcar(p); }} aoAndar={() => {}} />
        )}
        {capturando && <Vivos controle={k} />}
        {vazia && !capturando && <p>{k.editavel ? "Aperte Capturar e digite, ou insira uma tecla por vez aqui embaixo. Cliques do mouse e as teclas que o Windows toma para si, como Win, entram só assim." : "Nada nesta macro."}</p>}
      </div>
      {k.editavel && !capturando && (marcado && !inserindo ? (
        <div className="passo" role="group" aria-label={`Ajustes de ${nomeDoPasso(marcado)}`}>
          <b>{nomeDoPasso(marcado)}</b>
          {marcado.tipo === "toque" && <span>segura <Numero key={`s${marcado.em}`} controle={k} rotulo="Segura, em milissegundos" valor={marcado.segura} aoMudar={(n) => k.tempos(marcado, n, marcado.espera)} /> ms</span>}
          <span>espera <Numero key={`e${marcado.em}`} controle={k} rotulo="Espera depois, em milissegundos" valor={marcado.espera} aoMudar={(n) => k.tempos(marcado, marcado.segura, n)} /> ms</span>
          <button type="button" className="texto" onClick={() => k.igualar(marcado)}>Igualar todas</button>
          <button type="button" className="texto" onClick={() => setInserindo(true)}>Inserir depois</button>
          <button type="button" className="texto" title="Delete" onClick={() => tirar(marcado)}>Tirar</button>
        </div>
      ) : <Inserir controle={k} depois={marcado} aoSair={() => setInserindo(false)} />)}
      <div className="resumo-macro">
        <span>Tocar <Numero controle={k} rotulo="Quantas vezes tocar" valor={macro.repeticoes} aoMudar={k.repetir} /> {macro.repeticoes === 1 ? "vez" : "vezes"}</span>
        <span>{resumoDa(mostrada)} no total</span>
        <span>{bytesDe(mostrada.eventos)} de {BYTES} bytes</span>
        {k.mudou && base.eventos.length > 0 && !mesma(base, VAZIA) && <span className="era">era {resumoDa(base)}</span>}
      </div>
    </section>
  );
}

/** O que a captura já tem, antes de virar parte da macro. */
function Vivos({ controle: k }: { controle: ControleMacros }) {
  const { vivos } = k.captura;
  return vivos.length === 0 ? <p>Digite o que a macro deve fazer.</p> : (
    <p className="vivos">{vivos.map((e, i) => (e.aperta ? <span key={i}>{nomeDoCodigo(e.codigo)}</span> : null))}</p>
  );
}

function Inserir({ controle: k, depois, aoSair }: { controle: ControleMacros; depois: Passo | null; aoSair(): void }) {
  const [codigo, setCodigo] = useState(0);
  const [seguradas, setSeguradas] = useState<number[]>([]);
  return (
    <div className="passo" role="group" aria-label={depois ? `Inserir depois de ${nomeDoPasso(depois)}` : "Inserir no fim"}>
      <Grupo
        rotulo="Segurar junto" classe="opcoes" marcado={null} varios={seguradas} aoAndar={() => {}}
        itens={SEGURAVEIS.map((s) => ({ id: s.codigo, valor: s.codigo, nome: s.nome, dica: `Segurar ${s.nome} enquanto a tecla toca` }))}
        aoEscolher={(c) => setSeguradas(SEGURAVEIS.map((s) => s.codigo).filter((x) => (x === c) !== seguradas.includes(x)))}
      />
      <select aria-label="Tecla ou botão do mouse" value={codigo} onChange={(e) => setCodigo(Number(e.target.value))}>
        <option value={0}>Escolha a tecla</option>
        {INSERIVEIS.map((g) => (
          <optgroup key={g.id} label={g.nome}>{g.teclas.map((t) => <option key={t.codigo} value={t.codigo}>{t.nome}</option>)}</optgroup>
        ))}
      </select>
      <Acao pode={codigo > 0} aoClicar={() => k.inserir(seguradas, codigo)}>{depois ? `Inserir depois de ${nomeDoPasso(depois)}` : "Inserir"}</Acao>
      {depois && <button type="button" className="texto" onClick={aoSair}>Pronto</button>}
    </div>
  );
}

/** Ocupa o lugar do editor. O foco vai ao título, não ao botão: Enter segurado responderia sozinho. */
function Painel({ titulo, vez, children }: { titulo: string; vez: string; children: ReactNode }) {
  const caixa = useRef<HTMLElement>(null);
  useEffect(() => {
    // Quem gravou pelo rodapé continua lá.
    if (!document.activeElement?.closest("footer") || vez !== "gravando") caixa.current?.focus();
    return () => {
      requestAnimationFrame(() => {
        if (document.activeElement === document.body) document.querySelector<HTMLElement>('.antes, .sequencia [tabindex="0"], .capturar')?.focus();
      });
    };
  }, [vez]);
  return (
    <section className="antes" ref={caixa} tabIndex={-1} aria-labelledby="painel-titulo">
      <h2 id="painel-titulo">{titulo}</h2>
      {children}
    </section>
  );
}

function Gravando({ controle: k }: { controle: ControleMacros }) {
  const { emVoo, progresso: p, enviou } = k;
  const demorando = useDepoisDe(DEMORA, true);
  return (
    <Painel titulo={NAO_TIRE} vez="gravando">
      <p>Gravando a {nomeMacro(emVoo!.indice)}. Leva uns 10 segundos: o app confere antes e depois. Tirar o cabo agora deixaria a macro pela metade.</p>
      <div className="andamento">
        <progress aria-label="Gravação da macro" value={p ? 1 + p.pagina : enviou ? 6 : 0} max={7} />
        <span role="status">{p ? "Enviando ao teclado" : enviou ? "Conferindo o que ficou gravado" : "Conferindo antes de gravar"}</span>
      </div>
      {demorando && <p><b>Está levando mais que o normal.</b> Continue com o cabo ligado: o app avisa quando terminar.</p>}
    </Painel>
  );
}

/** A gravação parou no meio: só as saídas que o backend aceita. */
function Interrompida({ controle: k }: { controle: ControleMacros }) {
  const nome = nomeMacro(k.indice);
  const { deNovo, desfazer, voltar } = k;
  return (
    <section className="antes">
      <h2>A gravação da {nome} parou no meio</h2>
      <p>O cabo saiu, o app fechou ou o teclado não confirmou. A macro pode estar incompleta, por isso o app não deixa pôr esta macro em uma tecla nem gravar outra até isto ser resolvido.</p>
      <p><b>Antes de escolher, desligue o teclado pela chave e ligue de novo.</b> Tirar o cabo não basta, porque ele tem bateria. O app não tem como conferir se você fez isso.</p>
      <div className="acoes-tecla">
        <Acao pode={deNovo.pode} aoClicar={deNovo.fazer}>Gravar de novo</Acao>
        {k.item!.podeDesfazer && <Acao pode={desfazer.pode} aoClicar={desfazer.fazer}>Voltar à anterior</Acao>}
        {k.item!.podeVoltar && <Acao pode={voltar.pode} dica="Como era antes do app" aoClicar={voltar.fazer}>Voltar ao original</Acao>}
      </div>
      {!k.item!.podeDesfazer && <p>Não dá para voltar à anterior: o app ainda não sabe deixar esta macro como era.</p>}
    </section>
  );
}

function Antes({ controle: k, copias }: Props) {
  const p = k.pergunta!;
  const nome = nomeMacro(k.indice);
  const { listar } = copias;
  const copiando = p.motivo === "copia";
  // Só para saber em que pasta a cópia vai ficar.
  useEffect(() => {
    if (copiando) void listar();
  }, [copiando, listar]);
  const outra = p.motivo === "descartar" && p.destino !== null ? p.destino : null;
  const { titulo, sim, nao, texto } = {
    risco: { titulo: `Pode haver algo na ${nome}`, texto: <p>{NAO_SE_SABE}</p>, sim: `Gravar na ${nome} mesmo assim`, nao: "Não gravar" },
    troca: {
      titulo: `Trocar o que está na ${nome}?`, sim: `Trocar a ${nome}`, nao: "Não trocar",
      texto: <p>{k.item!.nome ? `“${k.item!.nome}”` : "A macro que está lá"} foi feita em outro programa e ocupa {k.item!.bytes} de {BYTES} bytes. Ela sai do teclado. O app guarda como ela era neste computador.</p>,
    },
    limpar: { titulo: `Esvaziar a ${nome}?`, texto: <p>O que ela tem hoje sai do teclado: {k.item!.macro ? resumoDa(k.item!.macro) : `${k.item!.bytes} bytes`}.</p>, sim: `Esvaziar a ${nome}`, nao: "Não esvaziar" },
    descartar: {
      titulo: "Descartar o que não foi gravado?", sim: outra === null ? "Descartar" : `Descartar e abrir a ${nomeMacro(outra)}`, nao: `Continuar na ${nome}`,
      texto: <p>A {nome} tem mudanças que ainda não estão no teclado: {resumoDa(k.macro)}. Descartadas, não voltam.</p>,
    },
    copia: {
      titulo: "Antes, uma cópia de segurança", sim: `Fazer cópia e gravar a ${nome}`, nao: "Não gravar",
      texto: (
        <>
          <p>{copiando && FALTA_COPIA_DA_MACRO[p.falta](nome)} O app só mexe em uma macro depois de guardar o que há no teclado. Leva uns 12 segundos e não muda nada nele.</p>
          <p><b>Se alguma macro digita uma senha, ela vai junto.</b> <AvisoDeSenha pasta={copias.lista?.pasta} /></p>
        </>
      ),
    },
  }[p.motivo];
  const pode = p.motivo === "descartar" || (copiando ? !copias.operacao : k.livre);
  return (
    <Painel titulo={titulo} vez={p.motivo}>
      {texto}
      {k.criando ? <Andamento controle={copias} /> : (
        <div className="acoes-tecla">
          <Acao pode={pode} aoClicar={k.responder}>{sim}</Acao>
          <Acao pode aoClicar={k.desistir}>{nao}</Acao>
        </div>
      )}
    </Painel>
  );
}

/** As ações da macro no rodapé. */
export function AcoesDaMacro({ controle: k, usar }: { controle: ControleMacros; usar(): void }) {
  const semRepetir = (e: KeyboardEvent) => e.key === "Enter" && e.repeat && e.preventDefault();
  if (!k.item || k.item.situacao === "incompleta" || k.item.situacao === "intocavel") return null;
  return (
    <>
      {k.mudou && k.meu && !k.emVoo && !k.pergunta && !k.capturando && <button type="button" className="texto" onKeyDown={semRepetir} onClick={k.pedirDescarte}>Descartar</button>}
      {k.podeDesfazerRascunho && k.editavel && !k.capturando && <button type="button" className="botao" title="Ctrl+Z" onKeyDown={semRepetir} onClick={k.desfazerRascunho}>Desfazer</button>}
      {k.podeUsar && <Acao pode aoClicar={usar}>Usar em uma tecla</Acao>}
      <Acao pode={k.podeGravar} dica={k.impedimento ?? undefined} aoClicar={k.gravar}>Gravar no teclado</Acao>
    </>
  );
}
