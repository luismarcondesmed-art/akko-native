import { useEffect, useRef } from "react";
import { nomeFuncao, nomeTecla, textoFuncao, tituloDaTecla } from "../teclas/funcoes";
import { comMacro, daParaMarcar, enumerar, mudada, nomeDaOrigem, nomeNaFrase, semConfirmacao, type Leitura } from "./sinais";
import { certa, type Testador, type Toque } from "./useTestador";

const nomeDoSinal = ({ valores }: Toque) => (valores.length ? textoFuncao(valores[0]) : "Tecla desconhecida");
/** Uma tecla com combinação chega como vários sinais. */
const titulo = (toques: Toque[]) => {
  const nomes = [...new Set(toques.map((t) => {
    const i = certa(t);
    return i === null ? nomeDoSinal(t) : nomeTecla(i);
  }))];
  const i = certa(toques[0]);
  return nomes.length === 1 && i !== null ? tituloDaTecla(i) : nomes.join(" + ");
};

/** Por que o sinal não leva a uma tecla só, ou o que a tecla faz de diferente. */
function explicar(t: Toque, leitura: Leitura, lido: boolean): string | null {
  const i = certa(t);
  if (i !== null) return mudada(i, leitura.mapa) ? `${tituloDaTecla(i)} tem ${nomeFuncao(leitura.mapa(i))}.` : null;
  if (!t.valores.length) return "O Windows avisou de uma tecla que o app não conhece.";
  const nome = nomeDoSinal(t);
  if (!t.origens.length) return `${nome}: nenhuma tecla ${lido ? "deste perfil" : "deste teclado, de fábrica,"} envia isso. Pode ter vindo de uma macro ou de outro teclado.`;
  if (t.origens.length === 1) return `${nome}: de fábrica, isso é ${nomeDaOrigem(t.origens[0])}. O app não vê o Fn para confirmar.`;
  return `${nome}: pode ser ${enumerar(t.origens.map(nomeDaOrigem), "ou")}. O Windows não diz qual.`;
}

interface Props {
  teste: Testador;
  leitura: Leitura;
  /** `null`: vale a posição de fábrica. */
  perfil: number | null;
}

/** Teste de teclas: o que está sendo apertado à esquerda, o que não dá para testar à direita. */
export function MesaTeste({ teste, leitura, perfil }: Props) {
  const { lendo } = leitura;
  const mesa = useRef<HTMLDivElement>(null);
  useEffect(() => mesa.current?.focus(), []);
  const { ultimas, embaixo, testadas, semFoco } = teste;
  const macros = leitura.lido ? comMacro(leitura.mapa) : [];
  const frases = [...new Set(ultimas.map((t) => explicar(t, leitura, perfil !== null)).filter((f) => f !== null))];
  return (
    <div ref={mesa} className="teste" role="application" aria-label="Teste de teclas" tabIndex={-1}>
      <section>
        <div role="status">
          <p>{semFoco ? "O teste parou porque o app saiu da frente" : embaixo.length ? "Apertando agora" : ultimas.length ? "Última" : "O teste está pronto"}</p>
          <h2>{semFoco ? "Clique aqui para continuar" : ultimas.length ? titulo(ultimas) : "Aperte uma tecla"}</h2>
          {!semFoco && frases.map((f) => <p key={f}>{f}</p>)}
        </div>
        <p className="contagem">
          {(daParaMarcar(leitura) || testadas.length > 0) && (testadas.length === 1 ? "1 tecla testada. " : `${testadas.length} teclas testadas. `)}Para sair, use <b>Fechar teste</b> ou segure <b>Esc</b> por 2 segundos.
        </p>
      </section>
      <section>
        <p className={perfil === null && !lendo ? "alerta" : undefined}>
          {perfil !== null ? `Acende a tecla que tem a função recebida, como está gravado no perfil ${perfil}.`
            : lendo ? "Lendo as funções gravadas. Até lá, acende a posição de fábrica."
              : "Sem ler as funções gravadas, acende e marca pela posição de fábrica. Se você mudou uma tecla, pode acender outra."}
        </p>
        {macros.length > 0 && <p>Há macro em {enumerar(macros.map(nomeNaFrase), "e")}. Uma macro pode acender teclas que você não apertou. Por isso, neste perfil, nenhuma ganha o visto.</p>}
        <h3>O que o teste não confirma</h3>
        <p>Não acender aqui não quer dizer defeito. Teclas de outro teclado ligado ao PC também aparecem.</p>
        <dl>
          {semConfirmacao(leitura).map(({ motivo, teclas }) => (
            <div key={motivo}><dt>{motivo}</dt><dd>{enumerar(teclas.map(nomeNaFrase), "e")}</dd></div>
          ))}
        </dl>
      </section>
    </div>
  );
}
