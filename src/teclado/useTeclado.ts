import { useCallback, useEffect, useState } from "react";
import { isTauri } from "@tauri-apps/api/core";
import { fonteTauri } from "./fonteTauri";
import { ESTADO_INICIAL, type Catalogo, type Estado, type Fonte } from "./tipos";

async function escolherFonte(): Promise<Fonte> {
  if (isTauri()) return fonteTauri;
  if (import.meta.env.DEV) return (await import("./simulado")).fonteSimulada;
  throw new Error("Esta página só funciona dentro do aplicativo Akko Native.");
}

const texto = (e: unknown) => (e instanceof Error ? e.message : String(e));

export function useTeclado() {
  const [estado, setEstado] = useState<Estado>(ESTADO_INICIAL);
  const [falhaDoApp, setFalhaDoApp] = useState<string | null>(null);
  const [catalogo, setCatalogo] = useState<Catalogo | null>(null);
  const [fonte, setFonte] = useState<Fonte | null>(null);

  useEffect(() => {
    let ativo = true;
    let parar: (() => void) | undefined;
    (async () => {
      try {
        const f = await escolherFonte();
        if (!ativo) return;
        setFonte(f);
        const lista = await f.catalogo();
        if (!ativo) return;
        setCatalogo(lista);
        const p = await f.acompanhar((novo) => {
          if (!ativo) return;
          // Se chegou um estado, o app voltou a ler.
          setFalhaDoApp(null);
          setEstado((antes) => (novo.revisao >= antes.revisao ? novo : antes));
        });
        if (ativo) parar = p;
        else p();
      } catch (e) {
        if (ativo) setFalhaDoApp(texto(e));
      }
    })();
    return () => {
      ativo = false;
      parar?.();
    };
  }, []);

  const reler = useCallback(async () => {
    try {
      await fonte?.reler();
    } catch (e) {
      setFalhaDoApp(texto(e));
    }
  }, [fonte]);

  return { estado, falhaDoApp, reler, catalogo, fonte };
}
