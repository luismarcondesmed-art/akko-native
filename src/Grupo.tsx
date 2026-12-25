import type { CSSProperties, KeyboardEvent } from "react";

export interface Item<T> {
  id: string | number;
  valor: T;
  nome: string;
  /** Para itens sem texto: vira rótulo e dica. */
  mudo?: boolean;
  dica?: string;
  /** Segunda linha, menor. */
  detalhe?: string;
  estilo?: CSSProperties;
  classe?: string;
}

interface Props<T> {
  rotulo: string;
  classe: string;
  itens: Item<T>[];
  marcado: string | number | null;
  desativado?: boolean;
  /** Itens por coluna, quando o grupo se lê de cima para baixo. */
  linhas?: number;
  /** Os itens se lêem da esquerda para a direita e quebram a linha onde couber. */
  quebra?: boolean;
  /** Escolha de mais de um: os marcados. Escolher de novo tira. */
  varios?: (string | number)[];
  aoEscolher(valor: T): void;
  /** Pelas setas. Sem isto, andar já escolhe. */
  aoAndar?(valor: T): void;
  /** Mouse sobre um item, ou fora de todos. */
  aoEspiar?(valor: T | null): void;
}

/** Escolha única: um Tab por grupo, setas dentro dele. */
export function Grupo<T>({ rotulo, classe, itens, marcado, desativado, linhas = 1, quebra, varios, aoEscolher, aoAndar = aoEscolher, aoEspiar }: Props<T>) {
  const ativo = Math.max(0, itens.findIndex((i) => i.id === marcado));
  const andar = (e: KeyboardEvent<HTMLDivElement>) => {
    // Segurar Enter repetiria o clique.
    if (e.key === "Enter" && e.repeat) e.preventDefault();
    const filhos = [...e.currentTarget.children] as HTMLElement[];
    const [v, h] = quebra ? [filhos.filter((b) => b.offsetTop === filhos[0].offsetTop).length, 1] : [1, linhas];
    const passo = { ArrowDown: v, ArrowUp: -v, ArrowRight: h, ArrowLeft: -h }[e.key];
    if (!passo || e.ctrlKey || e.altKey) return;
    e.preventDefault();
    const i = filhos.indexOf(e.target as HTMLElement) + passo;
    if (!itens[i]) return;
    filhos[i].focus();
    aoAndar(itens[i].valor);
  };
  return (
    <div
      role={varios ? "group" : "radiogroup"} aria-label={rotulo} className={classe} onKeyDown={andar}
      style={linhas > 1 ? { gridTemplateRows: `repeat(${linhas}, auto)` } : undefined}
      onPointerLeave={() => aoEspiar?.(null)}
    >
      {itens.map((i, n) => (
        <button
          key={i.id} type="button" tabIndex={n === ativo ? 0 : -1}
          {...(varios ? { "aria-pressed": varios.includes(i.id) } : { role: "radio", "aria-checked": i.id === marcado })}
          disabled={desativado} className={i.classe} style={i.estilo}
          aria-label={i.mudo ? i.nome : undefined} title={i.mudo ? i.nome : i.dica}
          onClick={() => aoEscolher(i.valor)}
          onPointerEnter={(e) => e.pointerType === "mouse" && aoEspiar?.(i.valor)}
        >
          {i.mudo ? null : i.nome}
          {i.detalhe && <small>{i.detalhe}</small>}
        </button>
      ))}
    </div>
  );
}
