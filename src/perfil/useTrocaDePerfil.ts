import { useEffect, useRef, useState, type Dispatch, type SetStateAction } from "react";
import { motivoSoLeitura, notaDaFalha, semPerderFalha, type Nota } from "../gravacao";
import type { Estado, Fonte } from "../teclado/tipos";

/** Troca de perfil (F09). Espera a leitura em curso e as luzes que ainda estão gravando. */
export function useTrocaDePerfil(estado: Estado, fonte: Fonte | null, luzOcupada: boolean, setNota: Dispatch<SetStateAction<Nota | null>>) {
  const [pedido, setPedido] = useState<number | null>(null);
  const [emVoo, setEmVoo] = useState<number | null>(null);
  const conectado = estado.configuracao !== null;
  const soLeitura = motivoSoLeitura(estado.gravacao, "perfil");
  const lendo = estado.lendo || estado.gravacao.bloqueioPorAlvo.perfil === "lendo";
  // Sem teclado, ou se a ligação de agora não grava, o pedido que esperava se perde.
  if (pedido !== null && (!conectado || soLeitura)) setPedido(null);

  const pronto = pedido !== null && emVoo === null && !lendo && !luzOcupada;
  /** O mesmo que `emVoo`, sem esperar a tela: um clique duplo chega antes dela. */
  const enviando = useRef<number | null>(null);
  useEffect(() => {
    if (!pronto || !fonte || enviando.current !== null) return;
    enviando.current = pedido;
    setPedido(null);
    setEmVoo(pedido);
    fonte.gravarPerfil(pedido)
      .then(() => setNota((n) => n?.falha
        // A luz pedida antes da troca falhou: isso não pode sumir com o sucesso dela.
        ? { ...n, texto: `${n.texto} Perfil ${pedido} ativo.` }
        : { texto: `Perfil ${pedido} ativo. As teclas podem ter outra função nele.`, noPerfil: pedido }))
      .catch((e) => {
        setPedido(null);
        setNota(semPerderFalha(notaDaFalha(e, "perfil")));
      })
      .finally(() => {
        enviando.current = null;
        setEmVoo(null);
      });
  }, [pronto, pedido, fonte, setNota]);

  const trocar = (numero: number) => {
    if (soLeitura || !conectado) return;
    setNota(null);
    // Pedir o que já está ativo, ou a caminho, cancela o que ainda esperava.
    setPedido(numero === (enviando.current ?? estado.configuracao?.perfil?.numero) ? null : numero);
  };
  return { soLeitura, trocando: emVoo !== null || pedido !== null, trocar };
}
