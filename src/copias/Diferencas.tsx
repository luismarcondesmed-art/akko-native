import type { Comparacao, ItemComparado } from "../teclado/tipos";
import { Linha } from "./Linha";
import { TECLAS, nomeTecla, textoFuncao } from "../teclas/funcoes";
import { comPonto, nomeItem, quantos, textoValor } from "./textos";

const hora = new Intl.DateTimeFormat("pt-BR", { timeStyle: "medium" });
/** Acima disso, o desenho conta melhor que a lista. */
const MAXIMO = 24;

interface Props {
  em: number;
  resultado: Comparacao;
  noDesenho: string | null;
  mostrarNoDesenho(item: string): void;
}

function Posicoes({ item, posicoes }: ItemComparado) {
  const valor = (v: string) => (item.startsWith("cores")
    ? <span className="amostra" style={{ background: v }} role="img" aria-label={v} />
    : textoFuncao(v));
  return (
    <ul className="posicoes">
      {posicoes.slice(0, MAXIMO).map((p) => (
        <li key={p.indice}>
          <b>{nomeTecla(p.indice)}</b> {valor(p.atual)} <span className="era">era {valor(p.copia)}</span>
        </li>
      ))}
      {posicoes.length > MAXIMO && <li>e mais {posicoes.length - MAXIMO}</li>}
    </ul>
  );
}

/** A matriz tem posições sem tecla neste teclado. */
function contarTeclas({ posicoes }: ItemComparado): string {
  const fora = posicoes.filter((p) => !TECLAS.has(p.indice)).length;
  const teclas = posicoes.length - fora;
  return [
    teclas > 0 && quantos(teclas, "tecla", "teclas"),
    fora > 0 && quantos(fora, "posição sem tecla", "posições sem tecla"),
  ].filter(Boolean).join(" e ");
}

/** As luzes e os ajustes lidos são os do perfil ativo. */
function avisoDePerfil({ copia, atual }: Comparacao): string | null {
  if (!copia.perfil || !atual.perfil) return "Falta saber o perfil ativo de um dos lados: as luzes e os ajustes podem ser de perfis diferentes.";
  if (copia.perfil.numero === atual.perfil.numero) return null;
  return `As luzes e os ajustes da cópia são do perfil ${copia.perfil.numero}; os do teclado, do perfil ${atual.perfil.numero}.`;
}

function Valor({ item, copia, atual }: { item: string; copia: string | null; atual: string | null }) {
  // Nem todo byte comparado tem nome: dois textos iguais não explicam nada.
  if (!copia || copia === atual) return `Mudou${copia ? ` (${copia})` : ""}. O app ainda não sabe mostrar ${item.startsWith("macro") ? "o que tem dentro" : "o quê"}.`;
  return <>{atual} <span className="era longa">era {copia}</span></>;
}

/** Primeiro o que está no teclado agora; o que a cópia guarda vem como "era". */
export function Diferencas({ em, resultado: r, noDesenho, mostrarNoDesenho }: Props) {
  const diferentes = r.itens.filter((i) => i.resultado === "diferente");
  const fora = r.itens.filter((i) => i.resultado === "naoComparado");
  const perfis = avisoDePerfil(r);
  return (
    <>
      <p>
        {r.igual && "Tudo igual. "}
        {!r.igual && !diferentes.length && "Nenhuma diferença no que deu para comparar. "}
        {r.outroFirmware && "O firmware do teclado mudou desde a cópia. "}
        Comparado às {hora.format(em)}; o que mudou depois não aparece aqui.
      </p>
      {perfis && <p><b>{perfis}</b></p>}
      {diferentes.length > 0 && (
        <section>
          <h3>Diferente da cópia</h3>
          <dl>
            {diferentes.map((i) => (
              <Linha key={i.item} nome={nomeItem(i.item)}>
                {i.posicoes.length > 0 ? (
                  <>
                    {contarTeclas(i)}{" "}
                    {i.posicoes.some((p) => TECLAS.has(p.indice)) && (
                      <button type="button" className="texto" aria-pressed={noDesenho === i.item} onClick={() => mostrarNoDesenho(i.item)}>
                        {noDesenho === i.item ? "No desenho" : "Ver no desenho"}
                      </button>
                    )}
                    <Posicoes {...i} />
                  </>
                ) : <Valor item={i.item} copia={textoValor(i.item, r.copia)} atual={textoValor(i.item, r.atual)} />}
              </Linha>
            ))}
          </dl>
        </section>
      )}
      {fora.length > 0 && (
        <section>
          <h3>Não deu para comparar</h3>
          <dl>{fora.map((i) => <Linha key={i.item} nome={nomeItem(i.item)}>{i.motivo && comPonto(i.motivo)}</Linha>)}</dl>
        </section>
      )}
    </>
  );
}
