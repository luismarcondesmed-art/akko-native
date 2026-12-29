import { useCallback, useEffect, useMemo, useRef, useState, type Dispatch, type RefObject, type SetStateAction } from "react";
import matriz from "../../docs/dados/matriz-3095.json";
import { motivoSoLeitura, notaDaFalha, semPerderFalha, type Nota } from "../gravacao";
import type { Estado, Fonte, Luz, ResultadoGravacao } from "../teclado/tipos";

/** O efeito em que cada tecla tem a própria cor. */
export const POR_TECLA = 13;
export const APAGADA = "#000000";

/** Índice da tecla → cor. */
type Pintura = Record<string, string>;
interface Rascunho {
  pintura: Pintura;
  /** Como estava antes de cada passo. */
  passos: Pintura[];
}
/** Só cores vivas: as claras demais viram branco nas teclas. */
const aoAcaso = () => corDoMatiz(Math.floor(Math.random() * 360));

/** Matiz de 0 a 359, com saturação e brilho no máximo. */
export function corDoMatiz(matiz: number): string {
  const canal = (n: number) => {
    const k = (n + matiz / 60) % 6;
    return Math.round(255 * (1 - Math.max(0, Math.min(k, 4 - k, 1))));
  };
  return `#${[5, 3, 1].map((n) => canal(n).toString(16).padStart(2, "0")).join("")}`.toUpperCase();
}
const LIMPO: Rascunho = { pintura: {}, passos: [] };

/** Cor de cada tecla (F19): lê o padrão aceso, pinta em um rascunho por padrão e grava tudo de uma vez. */
export function useControleCores(
  estado: Estado, luz: Luz | null, fonte: Fonte | null, setNota: Dispatch<SetStateAction<Nota | null>>, trocandoPerfil: RefObject<boolean>,
) {
  const [cor, setCor] = useState("#FF0000");
  /** Por padrão: trocar de padrão, de efeito ou de módulo não perde o que foi pintado. */
  const [rascunhos, setRascunhos] = useState<Record<number, Rascunho>>({});
  const [ocupada, setOcupada] = useState(false);
  const emVoo = useRef(false);

  const codigo = luz?.modo === POR_TECLA ? luz.opcao?.codigo : undefined;
  /** De 1 a 5. `null`: o teclado está em outro efeito. */
  const padrao = codigo !== undefined && codigo < 5 ? codigo + 1 : null;
  const bloqueio = estado.gravacao.bloqueioPorAlvo.cores;
  const soLeitura = motivoSoLeitura(estado.gravacao, "cores");
  const lidas = padrao !== null && estado.cores?.padrao === padrao ? estado.cores : null;

  // As cores somem do estado sempre que o painel é relido. Uma falha espera a próxima leitura dele, ou um pedido.
  const [falhou, setFalhou] = useState<string | null>(null);
  const vez = `${padrao} ${estado.lidoEm}`;
  const lendo = useRef(false);
  const [voltas, setVoltas] = useState(0);
  useEffect(() => {
    if (!fonte || padrao === null || lidas || bloqueio || estado.lendo || ocupada || falhou === vez || lendo.current) return;
    lendo.current = true;
    fonte.lerCores(padrao).catch(() => setFalhou(vez)).finally(() => {
      lendo.current = false;
      // O padrão pode ter mudado durante a leitura.
      setVoltas((n) => n + 1);
    });
  }, [fonte, padrao, lidas, bloqueio, estado.lendo, ocupada, falhou, vez, voltas]);

  const rascunho = (padrao !== null && rascunhos[padrao]) || LIMPO;
  const valores = useMemo(
    () => lidas && lidas.valores.map((v, i) => rascunho.pintura[i] ?? v),
    [lidas, rascunho],
  );
  const mudancas = useMemo(
    () => Object.fromEntries(Object.entries(rascunho.pintura).filter(([i, c]) => lidas && lidas.valores[Number(i)] !== c)),
    [lidas, rascunho],
  );
  const quantas = Object.keys(mudancas).length;
  const pode = !!fonte && !!lidas && !soLeitura && !ocupada;

  const mudar = useCallback((f: (r: Rascunho) => Rascunho) => {
    if (padrao !== null) setRascunhos((t) => ({ ...t, [padrao]: f(t[padrao] ?? LIMPO) }));
  }, [padrao]);
  /** Um gesto, mesmo que passe por várias teclas, é um passo só. */
  const pintar = useCallback((indices: number[], novoPasso: boolean, corDe: () => string = () => cor) => {
    if (!pode) return;
    if (novoPasso) setNota(null);
    const cores = indices.map((i) => [i, corDe()]);
    mudar((r) => ({
      pintura: { ...r.pintura, ...Object.fromEntries(cores) },
      passos: novoPasso ? [...r.passos, r.pintura] : r.passos,
    }));
  }, [pode, cor, mudar, setNota]);

  const executar = async (pedir: () => Promise<ResultadoGravacao>, texto: string, limpar: boolean) => {
    if (emVoo.current || trocandoPerfil.current) return;
    emVoo.current = true;
    setOcupada(true);
    setNota(null);
    try {
      const { gravou } = await pedir();
      if (limpar) mudar(() => LIMPO);
      if (gravou) setNota(semPerderFalha({ texto }));
    } catch (e) {
      // O que foi pintado fica, para tentar de novo.
      setNota(semPerderFalha(notaDaFalha(e, "cores")));
    }
    emVoo.current = false;
    setOcupada(false);
  };

  const podeDesfazer = pode && (rascunho.passos.length > 0 || (!quantas && lidas.podeDesfazer));
  return {
    padrao, valores, cor, setCor, pode, soLeitura, ocupada, quantas,
    apagado: !!valores && matriz.teclas.every((t) => valores[t.indice] === APAGADA),
    falhaAoLer: falhou === vez && !lidas,
    lerDeNovo: () => setFalhou(null),
    pintar,
    pintarTudo: () => pintar(matriz.teclas.map((t) => t.indice), true),
    sortear: () => pintar(matriz.teclas.map((t) => t.indice), true, aoAcaso),
    gravar: () => {
      if (!pode || !quantas) return;
      void executar(() => fonte.gravarCores(padrao!, mudancas), `Cores do padrão ${padrao} gravadas e conferidas.`, true);
    },
    descartar: () => pode && mudar(() => LIMPO),
    temPassos: rascunho.passos.length > 0,
    podeDesfazer,
    desfazer: () => {
      if (!podeDesfazer) return;
      if (rascunho.passos.length) return mudar((r) => ({ pintura: r.passos[r.passos.length - 1], passos: r.passos.slice(0, -1) }));
      void executar(() => fonte.desfazerCores(padrao!), `Cores do padrão ${padrao}: desfeito. Gravado e conferido.`, true);
    },
    podeVoltar: pode && lidas.podeVoltar,
    voltarAoOriginal: () => {
      if (pode && lidas.podeVoltar) void executar(() => fonte.voltarCoresAoOriginal(padrao!), `Padrão ${padrao} de volta às cores de antes do app. Gravado e conferido.`, true);
    },
    /** Ao sair da Luz. */
    sair: () => {
      if (quantas) setNota({ texto: `As cores pintadas no padrão ${padrao} ainda não foram gravadas. Elas esperam por você em Luz.` });
    },
  };
}

export type ControleCores = ReturnType<typeof useControleCores>;
