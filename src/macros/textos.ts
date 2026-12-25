import { quantos, nomeItem } from "../copias/textos";
import { notaDaFalha, type Nota } from "../gravacao";
import type { ErroGravacao, FaltaDaCopia, ItemDeMacro, Macro, UsoDeMacro } from "../teclado/tipos";
import { nomeTecla } from "../teclas/funcoes";
import { enumerar } from "../teste/sinais";
import { duracaoDe, nomeDoCodigo, toquesDe, type Passo } from "./macro";

// Contratos em docs/contratos/F17.md e F18.md. O teclado conta as macros de 0; a tela, de 1.

export const nomeMacro = (indice: number) => `Macro ${indice + 1}`;
export const SEM_SENHAS = "Não grave senhas. A macro fica legível no teclado e nas cópias de segurança.";
export const NAO_TIRE = "Não tire o cabo.";
export const NAO_SE_SABE = "O app não consegue saber se já existe uma macro aqui. Se existir, ela será perdida.";

const numero = new Intl.NumberFormat("pt-BR", { maximumFractionDigits: 1 });
export function textoTempo(ms: number): string {
  if (ms < 1000) return `${ms} ms`;
  if (ms < 60_000) return `${numero.format(ms / 1000)} s`;
  if (ms < 3_600_000) return `${numero.format(ms / 60_000)} min`;
  return `${numero.format(ms / 3_600_000)} h`;
}
export const resumoDa = (m: Macro) => `${quantos(toquesDe(m.eventos), "toque", "toques")}, ${textoTempo(duracaoDe(m))}`;

export const nomeDoPasso = (p: Passo) => nomeDoCodigo(p.codigo) + { toque: "", aperta: " aperta", solta: " solta" }[p.tipo];
export const dicaDoPasso = (p: Passo) => `${p.tipo === "toque" ? `Segura ${textoTempo(p.segura)} e ` : ""}${p.tipo === "toque" ? "espera" : "Espera"} ${textoTempo(p.espera)}`;

/** "Scroll e End (perfil 1)". */
export function textoUsos(usos: UsoDeMacro[]): string {
  const lugares = [...new Set(usos.map((u) => u.onde))];
  return enumerar(lugares.map((onde) => `${enumerar(usos.filter((u) => u.onde === onde).map((u) => nomeTecla(u.indice)), "e")} (${/^teclas\d$/.test(onde) ? `perfil ${onde.slice(-1)}` : nomeItem(onde)})`), "e");
}

export function situacaoDe(i: ItemDeMacro): string {
  switch (i.situacao) {
    case "vazia": return "Vazia.";
    case "naoSeSabe": return "O app não sabe se já existe uma macro aqui.";
    case "editavel": return "Gravada no teclado.";
    case "preservada": return "Gravada no teclado por outro programa.";
    case "intocavel": return "O app não consegue ler esta macro.";
    case "incompleta": return "A gravação parou no meio.";
  }
}

export const FALTA_COPIA_DA_MACRO: Record<FaltaDaCopia, (nome: string) => string> = {
  nenhuma: () => "Ainda não há nenhuma cópia de segurança neste computador.",
  incompleta: (n) => `Nenhuma cópia de segurança tem a ${n}.`,
  antiga: (n) => `A ${n} mudou fora do app depois da última cópia de segurança.`,
};

const ehErro = (e: unknown): e is ErroGravacao => typeof e === "object" && e !== null && "tipo" in e;

/** O que o rodapé diz quando a gravação de uma macro falha. Nunca o que há dentro dela. */
export function notaDaMacro(e: unknown, indice: number): Nota | null {
  const nome = nomeMacro(indice);
  const falha = (texto: string): Nota => ({ texto, falha: true });
  if (!ehErro(e)) return notaDaFalha(e, "macro");
  switch (e.tipo) {
    case "recusado": return falha(`${e.motivo.replace(/\.$/, "")}. Nada mudou.`);
    case "semResposta": return falha(`Não deu para gravar a ${nome} agora. Nada mudou no teclado. Tente de novo.`);
    case "originalNaoSalvo": return falha("Não consegui guardar a macro atual no computador, então não mudei nada. Veja se há espaço no disco.");
    case "mudouNoTeclado": return falha(`A ${nome} mudou fora do app. Nada foi gravado: confira e grave de novo.`);
    case "semVolta": return falha(`Não há gravação da ${nome} para repetir ou desfazer.`);
    case "incerto": return {
      falha: true, ateReler: Date.now(),
      texto: e.caboSaiu
        ? `O cabo saiu durante a gravação da ${nome}. Ligue de novo: o app vai conferir o que ficou.`
        : `Não deu para conferir a gravação da ${nome}. Não tire o cabo: o app vai ler o teclado de novo.`,
    };
  }
  return notaDaFalha(e, "macro");
}
