import { useEffect, useRef } from "react";

interface Props {
  /** Cor em uso; o seletor abre nela. */
  hex: string | null;
  /** A cor em uso não é uma das prontas. */
  marcada: boolean;
  desativado: boolean;
  /** `null`: fechou sem escolher. */
  aoEspiar(hex: string | null): void;
  aoEscolher(hex: string): void;
}

/** O seletor de cores do Windows: mostra no desenho enquanto escolhe, grava ao fechar. */
export function OutraCor({ hex, marcada, desativado, aoEspiar, aoEscolher }: Props) {
  const campo = useRef<HTMLInputElement>(null);
  const inicial = hex ?? "#FFFFFF";
  const agora = useRef({ inicial, aoEscolher });
  useEffect(() => {
    agora.current = { inicial, aoEscolher };
  });
  useEffect(() => {
    // O onChange do React é o "input" do navegador; fechar o seletor é o "change".
    const e = campo.current!;
    const aoFechar = () => {
      const escolhida = e.value.toUpperCase();
      e.value = agora.current.inicial;
      agora.current.aoEscolher(escolhida);
    };
    e.addEventListener("change", aoFechar);
    return () => e.removeEventListener("change", aoFechar);
  }, []);
  useEffect(() => {
    campo.current!.value = inicial;
  }, [inicial]);
  return (
    <label className={marcada ? "outra marcada" : "outra"}>
      {marcada && <span className="amostra" style={{ background: inicial }} />}
      Outra
      <input
        ref={campo} type="color" defaultValue={inicial} disabled={desativado}
        aria-label={marcada ? `Outra cor, em uso: ${inicial}` : "Outra cor"}
        onInput={(e) => {
          const v = e.currentTarget.value.toUpperCase();
          aoEspiar(v === inicial ? null : v);
        }}
        onBlur={() => aoEspiar(null)}
      />
    </label>
  );
}
