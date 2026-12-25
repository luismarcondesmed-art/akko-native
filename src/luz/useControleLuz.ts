import { useEffect, useRef, useState, type Dispatch, type RefObject, type SetStateAction } from "react";
import { NOME_ALVO, motivoSoLeitura, notaDaFalha, semPerderFalha, textoGravado, type Nota } from "../gravacao";
import type { AlvoLuz, Catalogo, Estado, Fonte, Luz, MudancaLuz, ResultadoGravacao } from "../teclado/tipos";
import { CAMPO, MEMORIA_INICIAL, aplicar, iguais, juntar, observar, type Memoria } from "./mudanca";
import { usePausaDasSetas } from "./usePausaDasSetas";

type PorAlvo<T> = Record<AlvoLuz, T>;
const cada = <T,>(v: T): PorAlvo<T> => ({ principal: v, lateral: v });

/** Lembra o que o teclado mostrou, enquanto o app está aberto. */
function useMemoria(lida: Luz | null): Memoria {
  const [visto, setVisto] = useState<{ luz: Luz | null; memoria: Memoria }>({ luz: null, memoria: MEMORIA_INICIAL });
  if (lida && lida !== visto.luz) {
    const novo = { luz: lida, memoria: observar(visto.memoria, lida) };
    setVisto(novo);
    return novo.memoria;
  }
  return visto.memoria;
}

interface Rascunho {
  mudanca: MudancaLuz;
  porTecla: boolean;
  /** Efeito e perfil sobre os quais foi feito. */
  modo: number;
  perfil: number | null;
}

/** Tudo que muda as luzes: prévia, gravação ao soltar, desfazer, original e comparar. */
export function useControleLuz(
  estado: Estado, catalogo: Catalogo | null, fonte: Fonte | null, setNota: Dispatch<SetStateAction<Nota | null>>,
  /** Há uma troca de perfil pedida: uma luz mudada agora poderia ir para o perfil errado. */
  trocandoPerfil: RefObject<boolean>,
) {
  const [alvo, setAlvo] = useState<AlvoLuz>("principal");
  /** Escolhido, mas ainda não enviado: controle sendo arrastado ou setas. */
  const [rascunho, setRascunho] = useState<Rascunho | null>(null);
  /** Efeito sob o mouse: aparece só no desenho. */
  const [espiada, setEspiada] = useState<MudancaLuz | null>(null);
  /** Pedido em voo mais o que espera por ele. */
  const [enviada, setEnviada] = useState<PorAlvo<MudancaLuz | null>>(cada(null));
  const [ocupado, setOcupado] = useState(cada(false));
  const [comparando, setComparando] = useState(false);
  const emVoo = useRef(cada(false));
  const fila = useRef<PorAlvo<{ mudanca: MudancaLuz; perfil: number | null } | null>>(cada(null));

  const c = estado.configuracao;
  const perfil = c?.perfil?.numero ?? null;
  const memorias: PorAlvo<Memoria> = {
    principal: useMemoria(c?.luzPrincipal ?? null),
    lateral: useMemoria(c?.luzLateral ?? null),
  };
  const soLeitura = motivoSoLeitura(estado.gravacao, alvo);
  // Sem teclado, ou se a ligação de agora não grava, o que não foi enviado se perde: vale o que for lido.
  if ((!c || soLeitura) && (rascunho || espiada)) {
    setRascunho(null);
    setEspiada(null);
  }

  const com = (a: AlvoLuz, luz: Luz | null, m: MudancaLuz | null | undefined) =>
    luz && m && catalogo ? aplicar(catalogo[a], luz, m, memorias[a]) : luz;
  const lida = (a: AlvoLuz) => c?.[CAMPO[a]] ?? null;
  const pedida = (a: AlvoLuz) => com(a, lida(a), enviada[a]);
  const original = estado.gravacao.original[alvo];
  const atual = lida(alvo);
  const podeVoltar = !!original && !!atual && !iguais(original, atual);
  // Sem o botão não há como soltar.
  if (comparando && !podeVoltar) setComparando(false);
  const comparar = comparando && podeVoltar;
  const base = pedida(alvo);
  // O efeito ou o perfil mudou por baixo (Fn, ou uma gravação que falhou): era ajuste de outra luz.
  if (rascunho && base && (rascunho.modo !== base.modo || rascunho.perfil !== perfil)) setRascunho(null);
  const nosControles = com(alvo, base, rascunho?.mudanca);
  const noDesenho = (a: AlvoLuz) => {
    if (a !== alvo) return pedida(a);
    if (comparar) return original;
    return espiada ? com(a, base, espiada) : nosControles;
  };

  /** Uma operação em voo por luz. Falhou: o que esperava por ela não segue. */
  const executar = async (a: AlvoLuz, pedir: () => Promise<ResultadoGravacao>, texto: string, m: MudancaLuz | null) => {
    emVoo.current[a] = true;
    setOcupado((o) => ({ ...o, [a]: true }));
    setEnviada((e) => ({ ...e, [a]: m }));
    try {
      if ((await pedir()).gravou) setNota(semPerderFalha({ texto, noPerfil: perfil ?? undefined }));
    } catch (e) {
      fila.current[a] = null;
      setNota(semPerderFalha(notaDaFalha(e, a)));
    }
    emVoo.current[a] = false;
    const proxima = fila.current[a];
    fila.current[a] = null;
    // Se o teclado saiu ou o perfil mudou nesse meio, o que esperava não vale mais.
    if (proxima && enviarRef.current(a, proxima.mudanca, proxima.perfil)) return;
    setOcupado((o) => ({ ...o, [a]: false }));
    setEnviada((e) => ({ ...e, [a]: null }));
  };

  /** Falso se não dá para gravar isto agora. */
  const enviar = (a: AlvoLuz, m: MudancaLuz, paraPerfil: number | null): boolean => {
    const luz = lida(a);
    if (!fonte || !catalogo || !luz || paraPerfil !== perfil || motivoSoLeitura(estado.gravacao, a)) return false;
    if (emVoo.current[a]) {
      const espera = fila.current[a];
      fila.current[a] = { mudanca: espera ? juntar(catalogo[a], espera.mudanca, m) : m, perfil };
      setEnviada((e) => ({ ...e, [a]: juntar(catalogo[a], e[a] ?? {}, m) }));
      return true;
    }
    const nova = aplicar(catalogo[a], luz, m, memorias[a]);
    void executar(a, () => fonte.gravarLuz(a, m), textoGravado(a, m, nova), m);
    return true;
  };
  // A fila segue depois de uma espera: precisa da versão com o estado mais novo.
  const enviarRef = useRef(enviar);

  /** Grava já, junto com o que as setas deixaram pendente. */
  const gravar = (m: MudancaLuz = {}) => {
    if (!catalogo || trocandoPerfil.current) return;
    const tudo = rascunho ? juntar(catalogo[alvo], rascunho.mudanca, m) : m;
    setRascunho(null);
    setEspiada(null);
    const depois = com(alvo, base, tudo);
    if (soLeitura || !base || !depois || iguais(base, depois)) return;
    setNota(null);
    enviar(alvo, tudo, perfil);
  };
  useEffect(() => {
    enviarRef.current = enviar;
  });
  usePausaDasSetas(rascunho, gravar);

  const rascunhar = (m: MudancaLuz, porTecla: boolean) => {
    if (!catalogo || !base || trocandoPerfil.current) return;
    setEspiada(null);
    setRascunho((r) => ({ mudanca: r ? juntar(catalogo[alvo], r.mudanca, m) : m, porTecla, modo: base.modo, perfil }));
  };
  const descartar = () => setRascunho(null);
  const abrirAlvo = (a: AlvoLuz) => {
    if (a === alvo) return;
    gravar();
    setNota(null);
    setEspiada(null);
    setComparando(false);
    setAlvo(a);
  };
  /** Ao sair do módulo: nada pendente se perde e a frase antiga não fica. */
  const sair = () => {
    gravar();
    setNota(null);
    setEspiada(null);
    setComparando(false);
  };

  const podeDesfazer = !soLeitura && estado.gravacao.podeDesfazer.includes(alvo);
  const desfazer = () => {
    // O que ainda não foi gravado é o último passo: basta esquecê-lo.
    if (rascunho) return setRascunho(null);
    if (!fonte || !podeDesfazer || emVoo.current[alvo] || trocandoPerfil.current) return;
    setNota(null);
    void executar(alvo, () => fonte.desfazer(alvo), `${NOME_ALVO[alvo]}: desfeito. Gravado e conferido.`, null);
  };
  const voltarAoOriginal = () => {
    if (!fonte || !podeVoltar || emVoo.current[alvo] || trocandoPerfil.current) return;
    setRascunho(null);
    setNota(null);
    void executar(alvo, () => fonte.voltarAoOriginal(alvo), `${NOME_ALVO[alvo]} de volta ao original. Gravado e conferido.`, null);
  };

  return {
    alvo, abrirAlvo, sair,
    catalogo: catalogo?.[alvo] ?? null,
    luz: nosControles, original,
    desenho: { principal: noDesenho("principal"), lateral: noDesenho("lateral") },
    soLeitura, ocupado: ocupado[alvo], algumaOcupada: ocupado.principal || ocupado.lateral,
    espiar: setEspiada, rascunhar, gravar, concluir: () => rascunho && !rascunho.porTecla && gravar(), descartar,
    podeDesfazer, desfazer,
    podeVoltar: podeVoltar && !soLeitura, voltarAoOriginal,
    comparando: comparar, comparar: setComparando,
  };
}

export type ControleLuz = ReturnType<typeof useControleLuz>;
