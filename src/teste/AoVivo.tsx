import { useEffect } from "react";
import { textoFuncao } from "../teclas/funcoes";
import { enumerar, nomeDaOrigem, type Leitura } from "./sinais";
import { TeclasApertadas } from "./TeclasApertadas";
import { certa, type Toque } from "./toques";
import { useApertadas } from "./useApertadas";

/** O que o desenho sozinho não explica. */
function explicar(t: Toque): string | null {
  if (certa(t) !== null) return null;
  if (!t.valores.length) return "O Windows avisou de uma tecla que o app não conhece.";
  const nome = textoFuncao(t.valores[0]);
  if (!t.origens.length) return `${nome}: nenhuma tecla deste teclado envia isso. Pode ter vindo de outro teclado.`;
  if (t.origens.length === 1) return `${nome}: de fábrica, é ${nomeDaOrigem(t.origens[0])}.`;
  return `${nome}: pode ser ${enumerar(t.origens.map(nomeDaOrigem), "ou")}. O Windows não diz qual.`;
}

/** O teste de teclas, sempre ligado: acende no desenho o que se aperta. Não guarda nada e não muda o que as teclas fazem no app. */
export function AoVivo({ leitura, avisar }: { leitura: Leitura; avisar(texto: string): void }) {
  const { embaixo, ultima } = useApertadas(leitura);
  useEffect(() => {
    const texto = ultima && explicar(ultima);
    if (texto) avisar(texto);
  }, [ultima, avisar]);
  return <TeclasApertadas embaixo={embaixo} />;
}
