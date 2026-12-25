import { useEffect, useRef, useState, type Dispatch, type RefObject, type SetStateAction } from "react";
import { motivoSoLeitura, notaDaFalha, semPerderFalha, type Nota } from "../gravacao";
import { usePausaDasSetas } from "../luz/usePausaDasSetas";
import type { Estado, Fonte, ResultadoGravacao } from "../teclado/tipos";

export const NOME = "Resposta das teclas";
export const MINIMO = 1;
export const MAXIMO = 10;
const DESCARTADO = "O perfil ou a conexão mudou antes da gravação. A resposta que esperava não foi gravada.";

/** Resposta das teclas (debounce, F35): prévia, gravação ao soltar, uma por vez, desfazer e original. */
export function useControleResposta(
  estado: Estado, fonte: Fonte | null, setNota: Dispatch<SetStateAction<Nota | null>>, trocandoPerfil: RefObject<boolean>,
) {
  /** Escolhido, mas ainda não enviado: controle sendo arrastado ou setas. */
  const [rascunho, setRascunho] = useState<{ valor: number; porTecla: boolean } | null>(null);
  /** A caminho do teclado. */
  const [pedida, setPedida] = useState<number | null>(null);
  const [ocupada, setOcupada] = useState(false);
  /** O mesmo que `ocupada`, sem esperar a tela. */
  const emVoo = useRef(false);
  const fila = useRef<{ valor: number; perfil: number | null } | null>(null);

  const informado = estado.configuracao?.debounce ?? null;
  /** `null`: não foi lido, ou é um valor que o app não conhece. */
  const lido = informado !== null && informado >= MINIMO && informado <= MAXIMO ? informado : null;
  const perfil = estado.configuracao?.perfil?.numero ?? null;
  const soLeitura = motivoSoLeitura(estado.gravacao, "debounce");
  const pode = lido !== null && !soLeitura;
  const agora = useRef({ pode, perfil });
  useEffect(() => {
    agora.current = { pode, perfil };
  });
  // Escolhido olhando para o valor de outro perfil: não vale para este.
  useEffect(() => setRascunho(null), [perfil]);
  if (!pode && rascunho) setRascunho(null);

  const original = estado.gravacao.original.debounce;
  const podeVoltar = pode && original !== null && original !== lido;
  const podeDesfazer = pode && estado.gravacao.podeDesfazer.includes("debounce");

  const gravacao = (v: number) => ({ pedir: () => fonte!.gravarDebounce(v), texto: `${NOME}: ${v}. Gravado e conferido.` });
  /** Uma por vez. Falhou: o que esperava não segue. */
  const executar = async (pedir: () => Promise<ResultadoGravacao>, texto: string) => {
    emVoo.current = true;
    setOcupada(true);
    let proxima: ReturnType<typeof gravacao> | null = { pedir, texto };
    while (proxima) {
      try {
        if ((await proxima.pedir()).gravou) setNota(semPerderFalha({ texto: proxima.texto }));
      } catch (e) {
        const nota = notaDaFalha(e, "debounce");
        const perdida = nota && fila.current !== null;
        fila.current = null;
        setNota(semPerderFalha(perdida ? { texto: `${nota.texto} A mudança que esperava também não foi gravada.`, falha: true } : nota));
      }
      const espera = fila.current;
      fila.current = null;
      proxima = null;
      if (!espera) break;
      if (agora.current.pode && agora.current.perfil === espera.perfil) proxima = gravacao(espera.valor);
      else setNota(semPerderFalha({ texto: DESCARTADO, falha: true }));
    }
    emVoo.current = false;
    setPedida(null);
    setOcupada(false);
  };

  const gravar = (valor = rascunho?.valor) => {
    if (valor === undefined || trocandoPerfil.current) return;
    setRascunho(null);
    if (!pode || !fonte || valor === (pedida ?? lido)) return;
    setNota(null);
    setPedida(valor);
    if (emVoo.current) fila.current = { valor, perfil };
    else {
      const g = gravacao(valor);
      void executar(g.pedir, g.texto);
    }
  };
  usePausaDasSetas(rascunho, gravar);

  const voltar = (pedir: () => Promise<ResultadoGravacao>, texto: string) => {
    if (emVoo.current || trocandoPerfil.current) return;
    setRascunho(null);
    setNota(null);
    void executar(pedir, texto);
  };

  return {
    valor: rascunho?.valor ?? pedida ?? lido, lido, original, pode, ocupada, ocupado: ocupada,
    /** Por que não dá para mudar, se o rodapé, que fala do perfil, já não diz o mesmo. */
    motivo: soLeitura === motivoSoLeitura(estado.gravacao, "perfil") ? null : soLeitura,
    pendente: rascunho !== null,
    mover: (valor: number, porTecla: boolean) => !trocandoPerfil.current && setRascunho({ valor, porTecla }),
    gravar,
    /** Soltou sem mudar de valor: nada pode ficar pendente. */
    concluir: () => rascunho && !rascunho.porTecla && gravar(),
    descartar: () => setRascunho(null),
    podeVoltar, podeDesfazer,
    desfazer: () => {
      // O que ainda não foi gravado é o último passo: basta esquecê-lo.
      if (rascunho) return setRascunho(null);
      if (podeDesfazer) voltar(() => fonte!.desfazer("debounce"), `${NOME}: desfeito. Gravado e conferido.`);
    },
    voltarAoOriginal: () => podeVoltar && voltar(() => fonte!.voltarAoOriginal("debounce"), `${NOME} de volta ao original. Gravado e conferido.`),
    /** Ao sair do módulo ou trocar de perfil: o que as setas deixaram não se perde. */
    sair: () => gravar(),
  };
}

export type ControleResposta = ReturnType<typeof useControleResposta>;
