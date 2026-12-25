import { useEffect, useRef, useState, type Dispatch, type RefObject, type SetStateAction } from "react";
import { motivoSoLeitura, notaDaFalha, semPerderFalha, type Nota } from "../gravacao";
import { duracao } from "../teclado/textos";
import type { Estado, Fonte, MudancaSono, ResultadoGravacao, Sono } from "../teclado/tipos";

export type CampoSono = keyof MudancaSono;

/** Em minutos. Contrato em docs/contratos/F10.md: 0 no profundo não tem efeito conhecido. */
export const MAXIMO = 1080;
export const MINIMO: Record<CampoSono, number> = { radioLeve: 0, bluetoothLeve: 0, bluetoothProfundo: 1 };
export const NOME_TEMPO: Record<CampoSono, string> = {
  radioLeve: "2,4 GHz, sono leve", bluetoothLeve: "Bluetooth, sono leve", bluetoothProfundo: "Bluetooth, sono profundo",
};
const CAMPOS = Object.keys(MINIMO) as CampoSono[];
const DESCARTADO = "O perfil ou a conexão mudou antes da gravação. O tempo que esperava não foi gravado.";
const inteiro = (texto: string) => /^\d*$/.test(texto);
const limite = (c: CampoSono) => `${NOME_TEMPO[c]}: use de ${MINIMO[c]} a ${MAXIMO} minutos. Esse tempo não mudou.`;
const soInteiro = (c: CampoSono) => `${NOME_TEMPO[c]}: use só minutos inteiros, de ${MINIMO[c]} a ${MAXIMO}. Esse tempo não mudou.`;
const avisoDe = (c: CampoSono, texto: string) => (inteiro(texto) ? limite(c) : soInteiro(c));
const diferem = (a: Sono, b: Sono) => (Object.keys(a) as (keyof Sono)[]).some((k) => a[k] !== b[k]);

/** Tempos até dormir (F10): o que está sendo digitado, uma gravação por vez, desfazer e original. */
export function useControleSono(
  estado: Estado, fonte: Fonte | null, setNota: Dispatch<SetStateAction<Nota | null>>, trocandoPerfil: RefObject<boolean>,
) {
  /** Digitado e ainda não gravado. */
  const [rascunho, setRascunho] = useState<Partial<Record<CampoSono, string>>>({});
  /** O mesmo que `rascunho`, sem esperar a tela: Ctrl+2 grava e, na mesma hora, tira o foco do campo. */
  const digitado = useRef(rascunho);
  /** A caminho do teclado. */
  const [pedida, setPedida] = useState<MudancaSono>({});
  const [ocupada, setOcupada] = useState(false);
  /** O mesmo que `ocupada`, sem esperar a tela. */
  const emVoo = useRef(false);
  const fila = useRef<{ mudanca: MudancaSono; perfil: number | null } | null>(null);

  const lido = estado.configuracao?.sono ?? null;
  const perfil = estado.configuracao?.perfil?.numero ?? null;
  const soLeitura = motivoSoLeitura(estado.gravacao, "sono");
  const pode = lido !== null && !soLeitura;
  const agora = useRef({ pode, perfil });
  useEffect(() => {
    agora.current = { pode, perfil };
    digitado.current = rascunho;
  });
  // Digitado olhando para os tempos de outro perfil: não vale para este.
  useEffect(() => setRascunho({}), [perfil]);
  if (!pode && Object.keys(rascunho).length) setRascunho({});

  const original = estado.gravacao.original.sono;
  const podeVoltar = pode && !!original && diferem(lido, original);
  const podeDesfazer = pode && estado.gravacao.podeDesfazer.includes("sono");
  const valor = (c: CampoSono) => pedida[c] ?? lido?.[c] ?? 0;

  /** Uma por vez. Falhou: o que esperava não segue. */
  const executar = async (pedir: () => Promise<ResultadoGravacao>, texto: string) => {
    emVoo.current = true;
    setOcupada(true);
    let proxima: { pedir: () => Promise<ResultadoGravacao>; texto: string } | null = { pedir, texto };
    while (proxima) {
      try {
        if ((await proxima.pedir()).gravou) setNota(semPerderFalha({ texto: proxima.texto }));
      } catch (e) {
        const nota = notaDaFalha(e, "sono");
        const perdida = nota && fila.current !== null;
        fila.current = null;
        setNota(semPerderFalha(perdida ? { texto: `${nota.texto} A mudança que esperava também não foi gravada.`, falha: true } : nota));
      }
      const espera = fila.current;
      fila.current = null;
      proxima = null;
      if (!espera) break;
      if (agora.current.pode && agora.current.perfil === espera.perfil) proxima = gravacao(espera.mudanca);
      else setNota(semPerderFalha({ texto: DESCARTADO, falha: true }));
    }
    emVoo.current = false;
    setPedida({});
    setOcupada(false);
  };
  const gravacao = (m: MudancaSono) => ({
    pedir: () => fonte!.gravarSono(m),
    texto: `Tempo até dormir: ${CAMPOS.filter((c) => m[c] !== undefined).map((c) => `${NOME_TEMPO[c]}, ${duracao(m[c]!)}`).join("; ")}. Gravado e conferido.`,
  });

  const rascunhar = (r: typeof rascunho) => {
    digitado.current = r;
    setRascunho(r);
  };
  const naoServe = (c: CampoSono) => {
    const texto = digitado.current[c];
    return !!texto && (!inteiro(texto) || Number(texto) < MINIMO[c] || Number(texto) > MAXIMO);
  };
  const semAviso = (c: CampoSono) => setNota((n) => (n && [limite(c), soInteiro(c)].includes(n.texto) ? null : n));
  const esquecer = (c: CampoSono) => {
    const { [c]: _, ...resto } = digitado.current;
    rascunhar(resto);
    // O aviso era sobre o que estava digitado.
    semAviso(c);
  };
  const confirmar = (c: CampoSono) => {
    const texto = digitado.current[c];
    if (texto === undefined || !pode || !fonte || trocandoPerfil.current) return;
    if (texto === "") return esquecer(c);
    if (naoServe(c)) return setNota({ texto: avisoDe(c, texto), falha: true });
    const minutos = Number(texto);
    esquecer(c);
    if (minutos * 60 === valor(c)) return;
    // Outro campo ainda mostra um tempo que não foi gravado.
    const outro = CAMPOS.find((x) => x !== c && naoServe(x));
    setNota(outro ? { texto: avisoDe(outro, digitado.current[outro]!), falha: true } : null);
    const m = { [c]: minutos * 60 };
    setPedida((p) => ({ ...p, ...m }));
    if (emVoo.current) fila.current = { mudanca: { ...fila.current?.mudanca, ...m }, perfil };
    else {
      const g = gravacao(m);
      void executar(g.pedir, g.texto);
    }
  };
  const voltar = (pedir: () => Promise<ResultadoGravacao>, texto: string) => {
    if (emVoo.current || trocandoPerfil.current) return;
    rascunhar({});
    setNota(null);
    void executar(pedir, texto);
  };

  return {
    lido, soLeitura, pode, valor, rascunho, original, ocupada, ocupado: ocupada,
    /** Fica como a pessoa pôs: tirar a vírgula de "1,5" gravaria 15. */
    escrever: (c: CampoSono, digitou: string) => {
      const texto = digitou.trim();
      rascunhar({ ...digitado.current, [c]: texto });
      if (inteiro(texto)) semAviso(c);
      else setNota({ texto: soInteiro(c), falha: true });
    },
    confirmar, esquecer,
    podeDesfazer, podeVoltar,
    desfazer: () => {
      // O que ainda não foi gravado é o último passo: basta esquecê-lo.
      if (Object.keys(digitado.current).length) return CAMPOS.forEach(esquecer);
      if (podeDesfazer) voltar(() => fonte!.desfazer("sono"), "Tempo até dormir: desfeito. Gravado e conferido.");
    },
    voltarAoOriginal: () => podeVoltar && voltar(() => fonte!.voltarAoOriginal("sono"), "Tempo até dormir de volta ao original. Gravado e conferido."),
    /** Ao sair do módulo ou trocar de perfil: o que foi digitado não se perde. */
    sair: () => {
      CAMPOS.forEach(confirmar);
      rascunhar({});
    },
  };
}

export type ControleSono = ReturnType<typeof useControleSono>;
