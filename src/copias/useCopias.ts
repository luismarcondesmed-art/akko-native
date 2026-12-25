import { useCallback, useEffect, useRef, useState, type Dispatch, type SetStateAction } from "react";
import type { Nota } from "../gravacao";
import type { Comparacao, Copia, Fonte, ListaDeCopias, OperacaoCopia, Progresso } from "../teclado/tipos";
import { nomeCopia, notaDaCopia, quantos, textoErroCopia } from "./textos";

/** Tempo do clique duplo no Windows. */
const CLIQUE_DUPLO = 500;

/** Cópias de segurança (F24). Vive no App: a leitura segue mesmo com outro módulo aberto. */
export function useCopias(fonte: Fonte | null, progresso: Progresso | null, setNota: Dispatch<SetStateAction<Nota | null>>) {
  const [lista, setLista] = useState<ListaDeCopias | null>(null);
  const [falhaDaLista, setFalhaDaLista] = useState<string | null>(null);
  /** `null`: "Nova cópia". */
  const [escolhida, setEscolhida] = useState<string | null>(null);
  const [aberta, setAberta] = useState<Copia | null>(null);
  const [falhaAoAbrir, setFalhaAoAbrir] = useState<string | null>(null);
  const [comparacao, setComparacao] = useState<{ arquivo: string; em: number; resultado: Comparacao } | null>(null);
  const [pedida, setPedida] = useState<OperacaoCopia | null>(null);
  /** O progresso some antes da resposta: sem isto, o fim da leitura pareceria o começo. */
  const [leu, setLeu] = useState(false);
  if (pedida && progresso && !leu) setLeu(true);
  const [cancelando, setCancelando] = useState(false);
  /** O mesmo que `escolhida` e `pedida`, sem esperar a tela. */
  const alvo = useRef<string | null>(null);
  const ocupado = useRef(false);
  const cancelou = useRef(false);
  const comecouEm = useRef(0);
  const ultimaLista = useRef(0);

  const abrir = useCallback((arquivo: string | null) => {
    alvo.current = arquivo;
    setEscolhida(arquivo);
    setAberta(null);
    setFalhaAoAbrir(null);
    if (!arquivo || !fonte) return;
    fonte.abrirCopia(arquivo).then(
      (c) => alvo.current === arquivo && setAberta(c),
      (e) => alvo.current === arquivo && setFalhaAoAbrir(textoErroCopia(e)),
    );
  }, [fonte]);

  const escolher = (arquivo: string | null) => {
    // O resultado no rodapé é da cópia que estava aberta.
    setNota(null);
    abrir(arquivo);
  };

  const listar = useCallback(async () => {
    if (!fonte) return;
    // Uma resposta atrasada não conhece a cópia recém-criada.
    const vez = ++ultimaLista.current;
    try {
      const l = await fonte.listarCopias();
      if (vez !== ultimaLista.current) return;
      setLista(l);
      setFalhaDaLista(null);
      // A cópia aberta pode ter sido renomeada ou apagada no Explorador.
      if (alvo.current && !l.copias.some((c) => c.arquivo === alvo.current)) abrir(null);
    } catch (e) {
      if (vez === ultimaLista.current) setFalhaDaLista(textoErroCopia(e));
    }
  }, [fonte, abrir]);

  const lendo = progresso !== null;
  // Um cancelamento que chega antes do começo da leitura é ignorado: repete quando ela começa.
  useEffect(() => {
    if (cancelando && lendo) fonte?.cancelarCopia().catch(() => setCancelando(false));
  }, [fonte, cancelando, lendo]);
  const cancelar = () => {
    // "Cancelar" surge onde estava o botão que começou: um clique duplo cairia nele.
    if (Date.now() - comecouEm.current < CLIQUE_DUPLO) return;
    cancelou.current = true;
    setCancelando(true);
  };

  const executar = async (operacao: OperacaoCopia, fazer: (f: Fonte) => Promise<Nota>): Promise<boolean> => {
    if (!fonte || ocupado.current) return false;
    ocupado.current = true;
    comecouEm.current = Date.now();
    cancelou.current = false;
    setCancelando(false);
    setLeu(false);
    setPedida(operacao);
    setNota(null);
    let certo = false;
    try {
      setNota(await fazer(fonte));
      // Quem pediu para cancelar não quer o que viria depois.
      certo = !cancelou.current;
    } catch (e) {
      setNota(notaDaCopia(e, operacao));
    }
    ocupado.current = false;
    setPedida(null);
    setCancelando(false);
    return certo;
  };

  /** Verdadeiro se terminou sem falha nem cancelamento. */
  const criar = () => executar("criar", async (f) => {
    const r = await f.criarCopia();
    await listar();
    // Quem foi ver outra cópia enquanto esperava continua nela.
    if (alvo.current === null) abrir(r.arquivo);
    const texto = r.completa ? "Cópia salva e conferida." : `Cópia salva, mas incompleta: ${quantos(r.faltando.length, "item não foi lido", "itens não foram lidos")}.`;
    return { texto: cancelou.current ? `A leitura terminou antes do cancelamento. ${texto}` : texto };
  });

  const comparar = (arquivo: string) => executar("comparar", async (f) => {
    const resultado = await f.compararCopia(arquivo);
    setComparacao({ arquivo, em: Date.now(), resultado });
    // Quem já abriu outra cópia precisa saber de qual é o resultado.
    const copia = alvo.current === arquivo ? "cópia" : `cópia “${nomeCopia(resultado.resumo)}”`;
    const contar = (qual: "diferente" | "naoComparado") => resultado.itens.filter((i) => i.resultado === qual).length;
    const [n, fora] = [contar("diferente"), contar("naoComparado")];
    const partes = [
      resultado.igual ? `O teclado está igual à ${copia}.` : n ? `${quantos(n, "item diferente", "itens diferentes")} da ${copia}.` : `Nenhuma diferença da ${copia} no que deu para comparar.`,
      fora > 0 && `${quantos(fora, "item não pôde", "itens não puderam")} ser ${fora === 1 ? "comparado" : "comparados"}.`,
    ];
    return { texto: partes.filter(Boolean).join(" ") };
  });

  return {
    lista, falhaDaLista, listar,
    escolhida, escolher, aberta, falhaAoAbrir,
    comparacao: comparacao?.arquivo === escolhida ? comparacao : null,
    operacao: pedida ?? progresso?.operacao ?? null, progresso,
    /** Tudo lido: falta salvar ou comparar, e não dá mais para cancelar. */
    terminando: pedida !== null && leu && !lendo,
    cancelando, criar, comparar, cancelar,
  };
}

export type ControleCopias = ReturnType<typeof useCopias>;
