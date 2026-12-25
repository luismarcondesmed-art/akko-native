import { useEffect, useReducer, useRef, useState, type RefObject } from "react";
import { combinacoes, daParaMarcar, origens, valoresDoSinal, type Leitura } from "./sinais";

/** Um sinal que chegou ao app, enquanto a tecla está embaixo. */
export interface Toque {
  id: string;
  valores: string[];
  /** De onde pode ter vindo. */
  origens: number[][];
  em: number;
  /** Com o mapa de quando desceu, dá para ter certeza da tecla. */
  marca?: boolean;
  /** Alguma tecla envia isto junto com outra coisa. */
  parte?: boolean;
}

/** A tecla, quando só pode ter sido ela. */
export const certa = ({ origens: o }: Toque) => (o.length === 1 && o[0].length === 1 ? o[0][0] : null);

interface Teste {
  embaixo: Toque[];
  /** As últimas apertadas, também depois de soltas. */
  ultimas: Toque[];
  testadas: number[];
}
type Acao =
  | { tipo: "aperta"; toque: Toque; leitura: Leitura }
  | { tipo: "solta" | "perdida"; ids: string[] }
  | { tipo: "altGr"; em: number }
  | { tipo: "soltaTudo" | "limpa" | "recomeca" };

const VAZIO: Teste = { embaixo: [], ultimas: [], testadas: [] };
/** O Ctrl que o Windows inventa ao apertar AltGr chega junto com ele. */
export const JUNTO = 5;

/** `semVer`: a subida não chegou. O resto de uma combinação, como o Tab de Alt+Tab, pode ter ficado com o Windows. */
function soltar(t: Teste, saem: Toque[], semVer: boolean): Teste {
  if (!saem.length) return t;
  // Só marca ao soltar: até lá, ainda pode aparecer o resto de uma combinação.
  const novas = saem.filter((x) => x.marca && !(semVer && x.parte)).map(certa).filter((i) => i !== null && !t.testadas.includes(i)) as number[];
  return { ...t, embaixo: t.embaixo.filter((x) => !saem.includes(x)), testadas: novas.length ? [...t.testadas, ...novas] : t.testadas };
}

function reduzir(antes: Teste, a: Acao): Teste {
  let t = antes;
  switch (a.tipo) {
    case "aperta": {
      // Desceu de novo sem a subida ter chegado.
      t = soltar(t, t.embaixo.filter((x) => x.id === a.toque.id), true);
      let embaixo = [...t.embaixo, a.toque];
      // Uma tecla com Ctrl+C envia o mesmo que Ctrl e C apertadas juntas.
      for (const { indice, partes } of combinacoes(a.leitura)) {
        if (!partes.every((p) => embaixo.some((x) => x.valores.includes(p)))) continue;
        embaixo = embaixo.map((x) =>
          partes.some((p) => x.valores.includes(p)) && !x.origens.some((o) => o.length === 1 && o[0] === indice)
            ? { ...x, origens: [...x.origens, [indice]] } : x);
      }
      return { ...t, embaixo, ultimas: embaixo };
    }
    case "solta":
    case "perdida": return soltar(t, t.embaixo.filter((x) => a.ids.includes(x.id)), a.tipo === "perdida");
    case "soltaTudo": return soltar(t, t.embaixo, true);
    case "altGr": {
      const inventado = t.embaixo.find((x) => x.id === "ControlLeft" && Math.abs(a.em - x.em) <= JUNTO);
      return inventado ? { ...t, embaixo: t.embaixo.filter((x) => x !== inventado), ultimas: t.ultimas.filter((x) => x !== inventado) } : t;
    }
    case "limpa": return { ...t, ultimas: t.embaixo, testadas: [] };
    case "recomeca": return { ...VAZIO, testadas: t.testadas };
  }
}

export const MODIFICADORES = [["Control", ["ControlLeft", "ControlRight"]], ["Shift", ["ShiftLeft", "ShiftRight"]], ["Alt", ["AltLeft", "AltRight"]], ["Meta", ["MetaLeft", "MetaRight"]]] as const;
/** Volume, música e programas continuam fazendo o que fazem. */
const DO_SISTEMA = /^(Audio|Media|Launch|Brightness)/;
export const SEGURAR = 2000;
/** Sem `code`, a letra em `key` pode mudar entre a descida e a subida: "A" com Shift, "a" sem. */
export const idDe = (e: KeyboardEvent) => e.code || (e.key.length > 1 ? e.key : `#${e.keyCode}`);

export function segurar(e: KeyboardEvent) {
  // Alt+F4 fecha o app.
  if (!(e.altKey && e.code === "F4") && !DO_SISTEMA.test(e.code || e.key)) e.preventDefault();
  e.stopImmediatePropagation();
}

/** O teste, ou a captura de macro, fechou com teclas embaixo: as repetições e a subida delas ainda são dele. */
export function engolir(ids: Set<string>) {
  if (!ids.size) return;
  const ouvir = (e: KeyboardEvent) => {
    const id = idDe(e);
    if (!ids.has(id)) return;
    const repete = e.type === "keydown" && e.repeat;
    if (!repete) ids.delete(id);
    if (repete || e.type === "keyup") segurar(e);
    if (!ids.size) parar();
  };
  const parar = () => {
    window.removeEventListener("keydown", ouvir, true);
    window.removeEventListener("keyup", ouvir, true);
    window.removeEventListener("blur", parar);
  };
  window.addEventListener("keydown", ouvir, true);
  window.addEventListener("keyup", ouvir, true);
  window.addEventListener("blur", parar);
}

/** O teste de teclas. Enquanto está aberto, nenhuma tecla chega ao resto do app. Nada sai da memória. */
export function useTestador(aberto: boolean, leitura: Leitura, fechar: () => void, trocandoPerfil: RefObject<boolean>) {
  const [teste, agir] = useReducer(reduzir, VAZIO);
  const [semFoco, setSemFoco] = useState(false);
  const agora = useRef({ leitura, fechar });
  useEffect(() => {
    agora.current = { leitura, fechar };
  });

  useEffect(() => {
    if (!aberto) return;
    agir({ tipo: "recomeca" });
    setSemFoco(!document.hasFocus());
    let saida: ReturnType<typeof setTimeout> | undefined;
    const embaixo = new Set<string>();
    const piscadas = new Set<ReturnType<typeof setTimeout>>();

    const apertar = (e: KeyboardEvent, id: string) => {
      const { leitura: l } = agora.current;
      const valores = valoresDoSinal(e.code, e.key);
      const parte = combinacoes(l).some(({ partes }) => partes.some((p) => valores.includes(p)));
      agir({ tipo: "aperta", leitura: l, toque: { id, valores, origens: origens(valores, l), em: e.timeStamp, marca: daParaMarcar(l) && !trocandoPerfil.current, parte } });
    };
    /** O Windows não avisa quando soltam uma tecla enquanto ele mostra uma tela própria. */
    const conferir = (e: KeyboardEvent) => {
      if (e.getModifierState("AltGraph")) return;
      for (const [nome, ids] of MODIFICADORES) {
        if (e.getModifierState(nome)) continue;
        // Com os dois Shifts embaixo, o Windows só avisa da última subida: a do outro é esta.
        const outras = ids.filter((id) => id !== e.code);
        outras.forEach((id) => embaixo.delete(id));
        agir({ tipo: "perdida", ids: outras });
      }
    };
    const desce = (e: KeyboardEvent) => {
      segurar(e);
      conferir(e);
      const id = idDe(e);
      if (id === "AltRight" && e.key === "AltGraph") {
        embaixo.delete("ControlLeft");
        agir({ tipo: "altGr", em: e.timeStamp });
      }
      // Uma repetição sem começo é da tecla que abriu o teste.
      if (e.repeat) return;
      clearTimeout(saida);
      if (id === "Escape" && !embaixo.size) saida = setTimeout(() => agora.current.fechar(), SEGURAR);
      embaixo.add(id);
      apertar(e, id);
    };
    const sobe = (e: KeyboardEvent) => {
      const id = idDe(e);
      // Uma subida sem descida é da tecla que abriu o teste: o app viu a descida e espera por ela.
      if (embaixo.has(id) || id === "PrintScreen") segurar(e);
      else e.preventDefault();
      conferir(e);
      if (id === "Escape") clearTimeout(saida);
      // Do Print Screen, o Windows costuma entregar só a subida.
      if (id === "PrintScreen" && !embaixo.has(id)) {
        apertar(e, id);
        const t = setTimeout(() => {
          piscadas.delete(t);
          agir({ tipo: "solta", ids: [id] });
        }, 250);
        piscadas.add(t);
        return;
      }
      embaixo.delete(id);
      agir({ tipo: "solta", ids: [id] });
    };
    const sair = () => {
      clearTimeout(saida);
      embaixo.clear();
      agir({ tipo: "soltaTudo" });
      setSemFoco(true);
    };
    const voltar = () => setSemFoco(false);
    const semMenu = (e: Event) => e.preventDefault();

    window.addEventListener("keydown", desce, true);
    window.addEventListener("keyup", sobe, true);
    window.addEventListener("blur", sair);
    window.addEventListener("focus", voltar);
    window.addEventListener("contextmenu", semMenu);
    return () => {
      clearTimeout(saida);
      piscadas.forEach(clearTimeout);
      window.removeEventListener("keydown", desce, true);
      window.removeEventListener("keyup", sobe, true);
      window.removeEventListener("blur", sair);
      window.removeEventListener("focus", voltar);
      window.removeEventListener("contextmenu", semMenu);
      engolir(embaixo);
    };
  }, [aberto, trocandoPerfil]);

  return { ...teste, semFoco, limpar: () => agir({ tipo: "limpa" }) };
}

export type Testador = ReturnType<typeof useTestador>;
