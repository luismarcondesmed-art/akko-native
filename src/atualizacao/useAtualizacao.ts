import { Channel, invoke, isTauri } from "@tauri-apps/api/core";
import { useCallback, useEffect, useRef, useState } from "react";

export type Situacao =
  | { tipo: "parada" | "procurando" | "emDia" | "instalando" }
  | { tipo: "nova"; versao: string }
  /** `parte`: de 0 a 1. */
  | { tipo: "baixando"; versao: string; parte: number | null }
  | { tipo: "pronta"; versao: string }
  | { tipo: "falhou"; texto: string; versao?: string };

/** O app fica aberto por dias. */
const PROCURAR_DE_NOVO = 6 * 60 * 60 * 1000;

/** No navegador comum, `?atualizacao=0.9.0` simula uma versão nova. */
const simulada = import.meta.env.DEV && !isTauri() ? new URLSearchParams(location.search).get("atualizacao") : null;

const procurarVersao = () => (isTauri() ? invoke<string | null>("procurar_atualizacao") : Promise.resolve(simulada));

function baixar(avisar: (parte: number) => void): Promise<void> {
  if (!isTauri()) return new Promise((r) => [0.3, 0.7, 1].forEach((p, i) => setTimeout(() => (avisar(p), p === 1 && r()), 700 * (i + 1))));
  const canal = new Channel<number>();
  canal.onmessage = avisar;
  return invoke("baixar_atualizacao", { progresso: canal });
}

/** `ocupado`: há algo sendo gravado ou lido. O app não fecha no meio disso. */
export function useAtualizacao(ocupado: boolean) {
  const [situacao, setSituacao] = useState<Situacao>({ tipo: "parada" });
  const emCurso = useRef(false);

  /** Já baixada: procurar de novo a descartaria. */
  const baixada = useRef(false);

  /** Calada: sem novidade ou sem internet, não há o que dizer. */
  const procurar = useCallback(async (calada = false) => {
    if (emCurso.current || baixada.current) return;
    emCurso.current = true;
    if (!calada) setSituacao({ tipo: "procurando" });
    try {
      const versao = await procurarVersao();
      if (versao) setSituacao({ tipo: "nova", versao });
      else if (!calada) setSituacao({ tipo: "emDia" });
    } catch {
      if (!calada) setSituacao({ tipo: "falhou", texto: "Não foi possível procurar. Confira a internet e tente de novo." });
    } finally {
      emCurso.current = false;
    }
  }, []);
  useEffect(() => {
    void procurar(true);
    const t = setInterval(() => void procurar(true), PROCURAR_DE_NOVO);
    return () => clearInterval(t);
  }, [procurar]);

  const atualizar = async (versao: string) => {
    if (emCurso.current) return;
    emCurso.current = true;
    baixada.current = false;
    setSituacao({ tipo: "baixando", versao, parte: null });
    try {
      await baixar((parte) => setSituacao({ tipo: "baixando", versao, parte }));
      baixada.current = true;
      setSituacao({ tipo: "pronta", versao });
    } catch {
      setSituacao({ tipo: "falhou", versao, texto: "A atualização não foi baixada. Nada mudou no app." });
    } finally {
      emCurso.current = false;
    }
  };

  useEffect(() => {
    if (situacao.tipo !== "pronta" || ocupado) return;
    setSituacao({ tipo: "instalando" });
    if (isTauri()) {
      invoke("instalar_atualizacao").catch(() => {
        baixada.current = false;
        setSituacao({ tipo: "falhou", versao: situacao.versao, texto: "O instalador não abriu. Feche e abra o app antes de tentar de novo." });
      });
    }
  }, [situacao, ocupado]);

  return { situacao, procurar, atualizar };
}

export type Atualizacao = ReturnType<typeof useAtualizacao>;
