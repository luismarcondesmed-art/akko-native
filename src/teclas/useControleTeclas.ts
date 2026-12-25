import { useEffect, useRef, useState, type Dispatch, type RefObject, type SetStateAction } from "react";
import type { ControleCopias } from "../copias/useCopias";
import { motivoSoLeitura, notaDaFalha, semPerderFalha, type Nota } from "../gravacao";
import type { CatalogoTeclas, ErroGravacao, Estado, FaltaDaCopia, Fonte, Teclas } from "../teclado/tipos";
import { NADA, macroDaFuncao, valorDaMacro, comModificadoresAntes, ehCombinacao, iguais, juntar, separar, nomeFuncao, tituloDaTecla, type GrupoDeFuncao } from "./funcoes";
import { LIDAS_DE_NOVO, notaDaTecla } from "./textos";

interface Pedido {
  tipo: "gravar" | "restaurar" | "desfazer" | "voltar";
  indice: number;
  perfil: number;
  /** Como a tecla deve ficar. `null`: só o backend sabe. */
  valor: string | null;
  texto: string;
  /** O que a tecla fazia quando a pessoa escolheu. */
  visto: string;
}

/** O que precisa de resposta antes de gravar. */
export interface Pergunta {
  motivo: "semVolta" | FaltaDaCopia;
  pedido: Pedido;
}

const CAPS = 3;
/** Leituras seguidas que respondem sem trazer as teclas. */
const LIMITE_VAZIAS = 3;
/** Tempo do clique duplo no Windows. */
const CLIQUE_DUPLO = 500;

const enviar = (f: Fonte, { tipo, perfil, indice, valor }: Pedido) => {
  switch (tipo) {
    case "gravar": return f.gravarTecla(perfil, indice, valor!);
    case "restaurar": return f.restaurarTecla(perfil, indice);
    case "desfazer": return f.desfazerTecla(perfil, indice);
    case "voltar": return f.voltarTeclaAoOriginal(perfil, indice);
  }
};

/** Troca da função das teclas (F12): leitura do perfil ativo, fila de gravações e perguntas. */
export function useControleTeclas(
  estado: Estado, fonte: Fonte | null, aberto: boolean, setNota: Dispatch<SetStateAction<Nota | null>>,
  /** Há uma troca de perfil pedida: uma tecla mudada agora iria para o perfil errado. */
  trocandoPerfil: RefObject<boolean>,
  copias: ControleCopias,
  /** O teste de teclas também precisa delas, sem abrir o módulo. */
  lerJunto: boolean,
) {
  const [catalogo, setCatalogo] = useState<CatalogoTeclas | null>(null);
  const [escolhida, setEscolhida] = useState(CAPS);
  const [grupo, setGrupo] = useState<GrupoDeFuncao>("edicao");
  const [busca, setBusca] = useState("");
  const [comparando, setComparando] = useState(false);
  const [pergunta, setPergunta] = useState<Pergunta | null>(null);
  /** As teclas da combinação que está sendo montada. `null`: fora desse modo. */
  const [combinando, setCombinando] = useState<{ perfil: number | null; partes: string[] } | null>(null);
  const [criando, setCriando] = useState(false);
  /** Escolhidas enquanto outra grava. Uma por tecla. */
  const [fila, setFila] = useState<Pedido[]>([]);
  const [emVoo, setEmVoo] = useState<Pedido | null>(null);
  /** O mesmo que `emVoo`, sem esperar a tela: um clique duplo chega antes dela. */
  const enviando = useRef<Pedido | null>(null);
  /** Teclas a contornar: as que mudaram sem o app pedir. */
  const [surpresa, setSurpresa] = useState<{ perfil: number; antes: string[] } | { perfil: number; indices: number[] } | null>(null);

  const [semCatalogo, setSemCatalogo] = useState(false);
  useEffect(() => {
    if (semCatalogo) return;
    let ativo = true;
    fonte?.catalogoTeclas().then((c) => ativo && setCatalogo(c), () => ativo && setSemCatalogo(true));
    return () => { ativo = false; };
  }, [fonte, semCatalogo]);

  const perfil = estado.configuracao?.perfil?.numero ?? null;
  const soLeitura = motivoSoLeitura(estado.gravacao, "tecla");
  /** As do perfil ativo, lidas e valendo agora. */
  const teclas = !soLeitura && estado.teclas && estado.teclas.perfil === perfil ? estado.teclas : null;

  // Leitura. As teclas somem do estado sempre que o painel é relido.
  const [lendo, setLendo] = useState(false);
  const [falhaAoLer, setFalhaAoLer] = useState<{ texto: string; em: number | null; perfil: number } | null>(null);
  const vazias = useRef(0);
  const falhou = semCatalogo ? "O app não abriu a lista de funções." : falhaAoLer && falhaAoLer.em === estado.lidoEm && falhaAoLer.perfil === perfil ? falhaAoLer.texto : null;
  const precisa = (aberto || lerJunto) && !teclas && perfil !== null && !soLeitura && !estado.lendo && estado.gravacao.bloqueioPorAlvo.tecla === null && !falhou;
  const lidoEm = estado.lidoEm;
  useEffect(() => {
    if (teclas) vazias.current = 0;
  }, [teclas]);
  useEffect(() => {
    if (!precisa || lendo || !fonte) return;
    setLendo(true);
    const falhar = (texto: string) => setFalhaAoLer({ texto, em: lidoEm, perfil });
    fonte.lerTeclas(perfil)
      .then(() => {
        if (++vazias.current >= LIMITE_VAZIAS) falhar("O teclado respondeu, mas as teclas não chegaram ao app.");
      })
      .catch((e: ErroGravacao) => falhar(e?.tipo === "bloqueada" ? "O teclado ainda não estava pronto." : "O teclado não respondeu."))
      .finally(() => setLendo(false));
  }, [precisa, lendo, fonte, perfil, lidoEm]);
  const lerDeNovo = () => {
    vazias.current = 0;
    setSemCatalogo(false);
    setFalhaAoLer(null);
  };

  /** Uma releitura curta não pisca: até ela acabar, ficam as últimas do mesmo perfil. */
  const [ultimas, setUltimas] = useState<Teclas | null>(null);
  if (teclas && teclas !== ultimas) setUltimas(teclas);
  const vistas = teclas ?? (!falhou && !soLeitura && ultimas?.perfil === perfil ? ultimas : null);

  // Perguntas e pedidos valem só para o perfil e a leitura em que foram feitos.
  if (pergunta && !criando && (soLeitura || pergunta.pedido.perfil !== perfil)) setPergunta(null);
  // A pergunta, a lista e a soma ocupam o mesmo lugar: o segundo clique de um clique duplo cairia na outra.
  const somando = combinando !== null;
  const trocouEm = useRef(0);
  useEffect(() => {
    trocouEm.current = Date.now();
  }, [pergunta, criando, somando]);
  const cedo = () => Date.now() - trocouEm.current < CLIQUE_DUPLO;
  /** A última parte posta ou tirada: um clique duplo não faz e desfaz. */
  const mexida = useRef({ parte: "", em: 0 });
  const proximo = fila[0];
  const vale = !proximo || (teclas !== null && proximo.perfil === perfil);
  useEffect(() => {
    if (vale) return;
    setFila([]);
    setNota({ texto: LIDAS_DE_NOVO, falha: true });
  }, [vale, setNota]);

  const esperando = useRef(0);
  /** Para o que termina depois de uma espera. */
  const peloCabo = estado.conexao.tipo === "cabo";
  const agora = useRef({ teclas, aberto, peloCabo });
  useEffect(() => {
    esperando.current = fila.length;
    agora.current = { teclas, aberto, peloCabo };
  });
  useEffect(() => {
    if (!proximo || !teclas || proximo.perfil !== perfil || emVoo || enviando.current || !fonte) return;
    enviando.current = proximo;
    setFila((f) => f.filter((p) => p !== proximo));
    setEmVoo(proximo);
    const antes = teclas.valores;
    enviar(fonte, proximo)
      .then(({ gravou }) => {
        if (gravou) setNota(semPerderFalha({ texto: `${proximo.texto} Gravado e conferido.`, noPerfil: proximo.perfil }));
      })
      .catch((e: ErroGravacao) => {
        // O que esperava foi escolhido olhando para as teclas de antes: não segue.
        const outras = esperando.current > 0 ? " As escolhas que esperavam também não foram gravadas." : "";
        setFila([]);
        // A cópia só se faz pelo cabo: pelo receptor, a pergunta não teria como ser atendida.
        if (e?.tipo === "semCopia" && agora.current.peloCabo) {
          setPergunta({ motivo: e.motivo, pedido: { ...proximo, visto: antes[proximo.indice] } });
          // Em outro módulo a pergunta não aparece.
          const falta = agora.current.aberto ? "" : `${tituloDaTecla(proximo.indice)}: ${notaDaFalha(e, "tecla")!.texto}`;
          if (falta || outras) setNota(semPerderFalha({ texto: (falta + outras).trim(), falha: true }));
          return;
        }
        if (e?.tipo === "mudouNoTeclado") setSurpresa({ perfil: proximo.perfil, antes });
        if (e?.tipo === "naoConferiu" && "outras" in e.lido) setSurpresa({ perfil: proximo.perfil, indices: e.lido.outras });
        const nota = notaDaTecla(e, proximo.indice);
        // Com escolhas perdidas, a frase fica até a próxima ação, mesmo depois de reler.
        if (nota) setNota(semPerderFalha(outras ? { texto: nota.texto + outras, falha: true } : nota));
      })
      .finally(() => {
        enviando.current = null;
        setEmVoo(null);
      });
  }, [proximo, teclas, perfil, emVoo, fonte, setNota]);

  const ocupada = emVoo !== null || fila.length > 0;
  // F18: só macros conferidas, já liberadas, e nenhuma com uma gravação interrompida por resolver.
  const { macrosLiberadas, tiposDeMacroLiberados: tipos } = estado.gravacao;
  const itensDeMacro = estado.macros?.itens;
  const macroServe = (i: number) => {
    const s = itensDeMacro?.[i].situacao;
    return (s === "editavel" || s === "preservada") && !itensDeMacro!.some((m) => m.situacao === "incompleta");
  };
  /** Pelo receptor, as teclas podem ser gravadas e as macros não. */
  const semMacros = estado.gravacao.bloqueioPorAlvo.macro === "soPeloCabo";
  const deMacro = semMacros ? [] : macrosLiberadas.filter(macroServe).flatMap((i) => tipos.map((t) => ({ valor: valorDaMacro(i, t), grupo: "macro" as const, id: null })));
  const funcoes = catalogo && (deMacro.length ? [...catalogo.funcoes, ...deMacro] : catalogo.funcoes);
  const macroGravavel = (v: string) => {
    const m = macroDaFuncao(v);
    // Sem as macros lidas, só o backend sabe se ela ainda é a mesma.
    return m !== null && macrosLiberadas.includes(m.indice) && tipos.includes(m.tipo) && (!itensDeMacro || macroServe(m.indice));
  };
  const gravavel = (v: string) => !catalogo || macroGravavel(v) || catalogo.funcoes.some((f) => iguais(f.valor, v))
    || (estado.gravacao.combinacoesLiberadas && ehCombinacao(v, catalogo.combinaveis));

  const posicao = catalogo?.posicoes.find((p) => p.indice === escolhida) ?? null;
  const lida = vistas?.valores[escolhida] ?? null;
  const original = vistas?.originais[escolhida] ?? null;

  /** Como as teclas ficam com o que está a caminho. */
  const pedidas = vistas && [...(emVoo ? [emVoo] : []), ...fila].reduce(
    (v, p) => (p.valor === null || p.perfil !== vistas.perfil ? v : v.map((x, i) => (i === p.indice ? p.valor! : x))), vistas.valores,
  );
  const atual = pedidas?.[escolhida] ?? null;
  const fixa = posicao?.fixa ?? false;
  // A tecla fixa só aceita a própria função, então nela não há outra a que voltar.
  const podeDesfazer = vistas !== null && !fixa && vistas.podeDesfazer.includes(escolhida);
  const podeVoltar = vistas !== null && !fixa && vistas.podeVoltar.includes(escolhida);
  if (comparando && !podeVoltar) setComparando(false);
  const comparar = comparando && podeVoltar;
  const noDesenho = comparar ? vistas.valores.map((v, i) => vistas.originais[i] ?? v) : pedidas;
  const contornadas = !surpresa || surpresa.perfil !== vistas?.perfil ? undefined
    : "indices" in surpresa ? surpresa.indices : vistas.valores.flatMap((v, i) => (iguais(v, surpresa.antes[i]) ? [] : [i]));

  const podeCombinar = estado.gravacao.combinacoesLiberadas && !!catalogo?.combinaveis.length && !fixa && !soLeitura;
  if (combinando && (!podeCombinar || combinando.perfil !== perfil)) setCombinando(null);

  // Sem o catálogo não dá para saber o que tem volta.
  const livre = teclas !== null && catalogo !== null && !criando;
  const limpar = () => {
    setNota(null);
    setSurpresa(null);
    setPergunta(null);
  };
  const enfileirar = (p: Pedido) => {
    setCombinando(null);
    // Escolher o que já está, ou já vai, só tira da fila o que mudaria isso.
    const antes = enviando.current?.indice === p.indice ? enviando.current.valor : teclas?.valores[p.indice] ?? null;
    const sobra = p.valor !== null && antes !== null && iguais(antes, p.valor);
    setFila((f) => [...f.filter((x) => x.indice !== p.indice), ...(sobra ? [] : [p])]);
  };
  const pedir = (tipo: Pedido["tipo"], valor: string | null, texto: string) => {
    if (!livre || trocandoPerfil.current || !lida || cedo()) return;
    if (tipo === "gravar" && fixa) return;
    // Estes dependem do que ficou gravado.
    if ((tipo === "desfazer" || tipo === "voltar") && (enviando.current || ocupada)) return;
    limpar();
    const pedido: Pedido = { tipo, indice: escolhida, perfil: teclas.perfil, valor, texto: `${tituloDaTecla(escolhida)}: ${texto}.`, visto: lida };
    const jaVai = enviando.current?.indice === escolhida || fila.some((p) => p.indice === escolhida);
    if (!gravavel(lida) && !jaVai && !(valor && iguais(lida, valor))) return setPergunta({ motivo: "semVolta", pedido });
    enfileirar(pedido);
  };

  const gravar = (valor: string) => pedir("gravar", valor, iguais(valor, NADA) ? "desativada" : nomeFuncao(valor));
  const partes = combinando?.partes ?? null;
  const combinacao = {
    pode: podeCombinar,
    /** `null`: fora do modo de combinar. */
    partes,
    /** Cabe no teclado e muda alguma coisa. */
    pronta: partes !== null && partes.length > 1 && !(atual && iguais(atual, juntar(partes))),
    alternar: () => {
      if (cedo()) return;
      if (combinando) return setCombinando(null);
      setNota(null);
      setBusca("");
      setGrupo("especiais");
      // Uma tecla que já tem combinação abre com ela, para trocar só uma parte.
      setCombinando({ perfil, partes: atual && gravavel(atual) && ehCombinacao(atual, catalogo?.combinaveis ?? []) ? separar(atual) : [] });
    },
    mudar: (parte: string) => {
      const em = Date.now();
      if (mexida.current.parte === parte && em - mexida.current.em < CLIQUE_DUPLO) return;
      mexida.current = { parte, em };
      setCombinando((c) => {
        if (!c) return c;
        if (c.partes.includes(parte)) return { ...c, partes: c.partes.filter((p) => p !== parte) };
        return c.partes.length < 3 ? { ...c, partes: comModificadoresAntes([...c.partes, parte]) } : c;
      });
    },
    gravar: () => partes && partes.length > 1 && gravar(juntar(partes)),
  };

  /** Faz a cópia que falta e repete o pedido. */
  const copiarEGravar = async ({ pedido }: Pergunta) => {
    if (criando || copias.operacao) return;
    setCriando(true);
    if (await copias.criar()) {
      setPergunta(null);
      // A leitura leva uns 12 s. Se nesse meio a tecla mudou por fora, a escolha era sobre outra função.
      const hoje = agora.current.teclas?.valores[pedido.indice];
      if (hoje !== undefined && !iguais(hoje, pedido.visto)) setNota({ texto: LIDAS_DE_NOVO, falha: true });
      // Se o perfil mudou, o pedido é descartado antes de sair.
      else {
        setFila([pedido]);
        setCombinando((c) => (c && pedido.valor && iguais(juntar(c.partes), pedido.valor) ? null : c));
      }
    }
    setCriando(false);
  };
  const responder = () => {
    if (!pergunta || trocandoPerfil.current || cedo()) return;
    if (pergunta.motivo !== "semVolta") return void copiarEGravar(pergunta);
    if (!livre) return;
    limpar();
    enfileirar(pergunta.pedido);
  };

  return {
    soLeitura, perfil, catalogo, funcoes, comMacros: !semMacros && macrosLiberadas.length > 0 && tipos.length > 0, itensDeMacro,
    /** O que está gravado, sem o que está a caminho. */
    lidas: vistas,
    escolhida, aCaminho: [emVoo, ...fila].some((p) => p?.indice === escolhida), fixa, fabrica: posicao?.fabrica ?? null, atual, original,
    /** Já saiu do que era antes do app, e o app não sabe gravar o que era. */
    semVolta: original !== null && lida !== null && !iguais(original, lida) && !gravavel(original) ? original : null,
    desconhecida: atual !== null && !gravavel(atual),
    escolher: (indice: number) => {
      if (indice === escolhida) return;
      setNota(null);
      if (!criando) setPergunta(null);
      setComparando(false);
      setCombinando(null);
      setEscolhida(indice);
    },
    grupo, busca, procurar: setBusca,
    abrirGrupo: (g: GrupoDeFuncao) => {
      setGrupo(g);
      setBusca("");
    },
    desenho: noDesenho, contornadas,
    lendo: !vistas && !falhou, falhaAoLer: falhou, lerDeNovo,
    livre, ocupada, emVoo,
    gravar, combinacao,
    restaurar: () => posicao && pedir("restaurar", posicao.fabrica, "de volta à função de fábrica"),
    podeDesfazer,
    desfazer: () => {
      // A combinação que está sendo montada é o último passo: basta sair dela.
      if (combinando && !pergunta) return cedo() ? undefined : setCombinando(null);
      if (podeDesfazer) pedir("desfazer", null, "desfeito");
    },
    podeVoltar, voltarAoOriginal: () => podeVoltar && original && pedir("voltar", original, `de volta ao original, ${nomeFuncao(original)}`),
    ocupado: ocupada || !livre,
    comparando: comparar, comparar: setComparando,
    pergunta, criando, responder, desistir: () => criando || setPergunta(null),
    /** Ao sair do módulo. O que já foi pedido segue. */
    sair: () => {
      setNota(null);
      setSurpresa(null);
      setCombinando(null);
      setComparando(false);
      if (!criando) setPergunta(null);
    },
  };
}

export type ControleTeclas = ReturnType<typeof useControleTeclas>;
