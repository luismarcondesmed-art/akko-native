import { useEffect, useReducer, useRef } from "react";
import { combinacoes, origens, valoresDoSinal, type Leitura } from "./sinais";
import { DO_SISTEMA, JUNTO, MODIFICADORES, idDe, type Toque } from "./toques";

/** Estas o Windows pode consumir, e a subida nem sempre chega. */
const SEM_SUBIDA = 700;

interface Apertadas {
  embaixo: Toque[];
  /** A última que desceu, também depois de solta. */
  ultima: Toque | null;
}
type Acao =
  | { tipo: "aperta"; toque: Toque; leitura: Leitura }
  | { tipo: "solta"; ids: readonly string[] }
  | { tipo: "altGr"; em: number }
  | { tipo: "soltaTudo" };

function reduzir(t: Apertadas, a: Acao): Apertadas {
  switch (a.tipo) {
    case "aperta": {
      let embaixo = [...t.embaixo.filter((x) => x.id !== a.toque.id), a.toque];
      // Uma tecla com Ctrl+C envia o mesmo que Ctrl e C apertadas juntas.
      for (const { indice, partes } of combinacoes(a.leitura)) {
        if (!partes.every((p) => embaixo.some((x) => x.valores.includes(p)))) continue;
        embaixo = embaixo.map((x) =>
          partes.some((p) => x.valores.includes(p)) && !x.origens.some((o) => o.length === 1 && o[0] === indice)
            ? { ...x, origens: [...x.origens, [indice]] } : x);
      }
      return { embaixo, ultima: embaixo[embaixo.length - 1] };
    }
    case "solta": return t.embaixo.some((x) => a.ids.includes(x.id)) ? { ...t, embaixo: t.embaixo.filter((x) => !a.ids.includes(x.id)) } : t;
    case "altGr": return { ...t, embaixo: t.embaixo.filter((x) => x.id !== "ControlLeft" || Math.abs(a.em - x.em) > JUNTO) };
    case "soltaTudo": return t.embaixo.length ? { ...t, embaixo: [] } : t;
  }
}

/** Só observa: nenhuma tecla deixa de chegar ao resto do app. Só vê o que se aperta com o app na frente. */
export function useApertadas(leitura: Leitura) {
  const [apertadas, agir] = useReducer(reduzir, { embaixo: [], ultima: null });
  const atual = useRef(leitura);
  useEffect(() => {
    atual.current = leitura;
  });

  useEffect(() => {
    const prazos = new Map<string, ReturnType<typeof setTimeout>>();
    const soltarEm = (id: string, ms: number) => {
      clearTimeout(prazos.get(id));
      prazos.set(id, setTimeout(() => agir({ tipo: "solta", ids: [id] }), ms));
    };
    const apertar = (e: KeyboardEvent, id: string) => {
      const valores = valoresDoSinal(e.code, e.key);
      agir({ tipo: "aperta", leitura: atual.current, toque: { id, valores, origens: origens(valores, atual.current), em: e.timeStamp } });
    };
    /** O Windows não avisa quando soltam uma tecla enquanto ele mostra uma tela própria. */
    const conferir = (e: KeyboardEvent) => {
      if (e.getModifierState("AltGraph")) return;
      for (const [nome, ids] of MODIFICADORES) {
        // Com os dois Shifts embaixo, o Windows só avisa da última subida: a do outro é esta.
        if (!e.getModifierState(nome)) agir({ tipo: "solta", ids: ids.filter((id) => id !== e.code) });
      }
    };
    const desce = (e: KeyboardEvent) => {
      conferir(e);
      const id = idDe(e);
      if (id === "AltRight" && e.key === "AltGraph") agir({ tipo: "altGr", em: e.timeStamp });
      if (!e.repeat) apertar(e, id);
      if (DO_SISTEMA.test(id)) soltarEm(id, SEM_SUBIDA);
    };
    const sobe = (e: KeyboardEvent) => {
      const id = idDe(e);
      conferir(e);
      // Do Print Screen, o Windows costuma entregar só a subida.
      if (id === "PrintScreen") {
        apertar(e, id);
        soltarEm(id, 250);
      } else agir({ tipo: "solta", ids: [id] });
    };
    const sair = () => agir({ tipo: "soltaTudo" });

    window.addEventListener("keydown", desce, true);
    window.addEventListener("keyup", sobe, true);
    window.addEventListener("blur", sair);
    return () => {
      prazos.forEach((p) => clearTimeout(p));
      window.removeEventListener("keydown", desce, true);
      window.removeEventListener("keyup", sobe, true);
      window.removeEventListener("blur", sair);
    };
  }, []);

  return apertadas;
}
