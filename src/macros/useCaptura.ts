import { useCallback, useEffect, useRef, useState } from "react";
import type { Evento } from "../teclado/tipos";
import { textoFuncao } from "../teclas/funcoes";
import { origens, valoresDoSinal, type Leitura } from "../teste/sinais";
import { JUNTO, MODIFICADORES, engolir, idDe, segurar, type Toque } from "../teste/useTestador";
import { BYTES, bytesDe, cabeEmMacro, comTempos, fechar, type Sinal } from "./macro";

export type FimDaCaptura = "botao" | "foco" | "cheia";

/**
 * Captura de macro, só nesta janela. Nenhuma tecla chega ao resto do app, nem Enter, Espaço,
 * Tab ou Esc: elas entram na macro. Cliques não entram, então parar pelo botão não deixa rastro.
 */
export function useCaptura(ativa: boolean, leitura: Leitura, usados: number, aoParar: (novos: Evento[], fim: FimDaCaptura) => void) {
  const sinais = useRef<Sinal[]>([]);
  const [vivos, setVivos] = useState<Evento[]>([]);
  const [acesas, setAcesas] = useState<Toque[]>([]);
  /** A última que não cabe em macro, como o volume. */
  const [recusada, setRecusada] = useState<string | null>(null);
  const agora = useRef({ leitura, usados, aoParar });
  useEffect(() => {
    agora.current = { leitura, usados, aoParar };
  });

  const terminar = useCallback((fim: FimDaCaptura) => {
    const novos = fechar(sinais.current);
    sinais.current = [];
    agora.current.aoParar(novos, fim);
  }, []);

  useEffect(() => {
    if (!ativa) return;
    sinais.current = [];
    setVivos([]);
    setAcesas([]);
    setRecusada(null);
    let parou = false;
    /** Tecla física → código na macro. */
    const presas = new Map<string, number>();
    /** As que desceram, mesmo sem entrar na macro. */
    const embaixo = new Set<string>();
    const parar = (fim: FimDaCaptura) => {
      if (parou) return;
      parou = true;
      terminar(fim);
    };
    const anotar = (s: Sinal) => {
      const novos = [...sinais.current, s];
      // Conta já com as que faltam soltar: a macro nunca passa do que cabe.
      const soltar = new Set<number>();
      novos.forEach((x) => (x.aperta ? soltar.add(x.codigo) : soltar.delete(x.codigo)));
      if (agora.current.usados + bytesDe(comTempos(novos)) + 2 * soltar.size > BYTES) return parar("cheia");
      sinais.current = novos;
      setVivos(comTempos(novos));
    };
    const soltar = (id: string, em: number) => {
      const codigo = presas.get(id);
      if (codigo === undefined) return;
      presas.delete(id);
      setAcesas((t) => t.filter((x) => x.id !== id));
      anotar({ codigo, aperta: false, em });
    };
    const apertar = (e: KeyboardEvent, id: string) => {
      const valores = valoresDoSinal(e.code, e.key);
      const codigo = valores[0]?.startsWith("0000") ? parseInt(valores[0].slice(4, 6), 16) : 0;
      if (!cabeEmMacro(codigo)) return setRecusada(valores[0] ? textoFuncao(valores[0]) : "Essa tecla");
      setRecusada(null);
      // Desceu de novo sem a subida ter chegado.
      soltar(id, e.timeStamp);
      if (parou) return;
      // Duas teclas físicas com a mesma função: a segunda não aperta de novo.
      if ([...presas.values()].includes(codigo)) return;
      presas.set(id, codigo);
      setAcesas((t) => [...t, { id, valores, origens: origens(valores, agora.current.leitura), em: e.timeStamp }]);
      anotar({ codigo, aperta: true, em: e.timeStamp });
    };
    /** O Windows não avisa quando soltam uma tecla enquanto ele mostra uma tela própria. */
    const conferir = (e: KeyboardEvent) => {
      if (e.getModifierState("AltGraph")) return;
      for (const [nome, ids] of MODIFICADORES) {
        // Com os dois Shifts embaixo, o Windows só avisa da última subida: a do outro é esta.
        if (!e.getModifierState(nome)) ids.filter((id) => id !== e.code).forEach((id) => soltar(id, e.timeStamp));
      }
    };
    const desce = (e: KeyboardEvent) => {
      // Alt+F4 fecha o app.
      if (e.altKey && e.code === "F4") return;
      segurar(e);
      if (parou) return;
      conferir(e);
      const id = idDe(e);
      if (id === "AltRight" && e.key === "AltGraph") {
        // O Ctrl que o Windows inventa ao apertar AltGr chega junto com ele.
        const ultimo = sinais.current[sinais.current.length - 1];
        if (ultimo?.codigo === 0xe0 && ultimo.aperta && e.timeStamp - ultimo.em <= JUNTO) {
          sinais.current = sinais.current.slice(0, -1);
          presas.delete("ControlLeft");
          setAcesas((t) => t.filter((x) => x.id !== "ControlLeft"));
        }
      }
      // Uma repetição sem começo é do Enter que abriu a captura.
      if (e.repeat) return;
      embaixo.add(id);
      apertar(e, id);
    };
    const sobe = (e: KeyboardEvent) => {
      const id = idDe(e);
      // Uma subida sem descida é da tecla que abriu a captura: o app viu a descida e espera por ela.
      if (embaixo.delete(id) || id === "PrintScreen") segurar(e);
      else e.preventDefault();
      if (parou) return;
      conferir(e);
      // Do Print Screen, o Windows costuma entregar só a subida.
      if (id === "PrintScreen" && !presas.has(id)) apertar(e, id);
      soltar(id, e.timeStamp);
    };
    const sair = () => parar("foco");
    const semMenu = (e: Event) => e.preventDefault();
    window.addEventListener("keydown", desce, true);
    window.addEventListener("keyup", sobe, true);
    window.addEventListener("blur", sair);
    window.addEventListener("contextmenu", semMenu);
    return () => {
      window.removeEventListener("keydown", desce, true);
      window.removeEventListener("keyup", sobe, true);
      window.removeEventListener("blur", sair);
      window.removeEventListener("contextmenu", semMenu);
      engolir(embaixo);
    };
  }, [ativa, terminar]);

  return { vivos, embaixo: acesas, recusada, parar: () => terminar("botao") };
}
