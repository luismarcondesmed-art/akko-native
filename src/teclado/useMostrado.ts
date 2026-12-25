import { useEffect, useState } from "react";
import type { Estado } from "./tipos";

/** Fica verdadeiro só se a condição durar: uma leitura curta não pisca na tela. */
export function useDepoisDe(ms: number, condicao: boolean, /** Recomeça a conta quando muda. */ vez: unknown = null) {
  const [passou, setPassou] = useState(false);
  useEffect(() => {
    if (!condicao) return;
    const t = setTimeout(() => setPassou(true), ms);
    return () => {
      clearTimeout(t);
      setPassou(false);
    };
  }, [ms, condicao, vez]);
  return condicao && passou;
}

/** O estado a desenhar: "identificando" só aparece depois de 300 ms; até lá fica o anterior. */
export function useMostrado(estado: Estado): Estado {
  const identificando = estado.conexao.tipo === "identificando";
  const demorou = useDepoisDe(300, identificando);
  const [anterior, setAnterior] = useState(estado);
  if (!identificando && anterior !== estado) setAnterior(estado);
  return identificando && !demorou ? anterior : estado;
}
