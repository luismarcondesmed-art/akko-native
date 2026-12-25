import { notaDaFalha, type Nota } from "../gravacao";
import type { ErroGravacao, FaltaDaCopia } from "../teclado/tipos";
import { nomeFuncao, tituloDaTecla } from "./funcoes";

// Contrato em docs/contratos/F12.md.

export const LIDAS_DE_NOVO = "As teclas foram lidas de novo antes da gravação. A escolha que esperava não foi gravada: confira e escolha outra vez.";
export const FN_FIXA = "Não pode mudar: sem a Fn o teclado perde os atalhos de luz, perfil e conexão.";

/** Por que falta uma cópia antes de trocar. */
export const FALTA_COPIA: Record<FaltaDaCopia, (perfil: number | null) => string> = {
  nenhuma: () => "Ainda não há nenhuma cópia de segurança neste computador.",
  incompleta: (p) => `Nenhuma cópia de segurança tem as teclas do perfil ${p}.`,
  antiga: (p) => `As teclas do perfil ${p} mudaram fora do app depois da última cópia de segurança.`,
};

const ehErro = (e: unknown): e is ErroGravacao => typeof e === "object" && e !== null && "tipo" in e;
const comPonto = (t: string) => `${t.replace(/\.$/, "")}.`;

/** O que o rodapé diz quando a troca de uma tecla falha. */
export function notaDaTecla(e: unknown, indice: number): Nota | null {
  const falha = (texto: string): Nota => ({ texto, falha: true });
  if (!ehErro(e)) return notaDaFalha(e, "tecla");
  switch (e.tipo) {
    case "bloqueada":
      if (e.motivo !== "soPeloCabo") break;
      return falha("Para pôr, trocar ou tirar uma macro, ligue o cabo USB. Nada mudou.");
    case "semCopia":
      return falha(`${FALTA_COPIA[e.motivo](e.perfil)} Ligue o cabo USB uma vez para fazer a cópia. Nada mudou.`);
    case "recusado":
      return falha(`${comPonto(e.motivo)} Nada mudou.`);
    case "semResposta":
      return falha("Não deu para gravar agora. Nada mudou no teclado. Tente de novo.");
    case "originalNaoSalvo":
      return falha("Não consegui guardar a função atual no computador, então não mudei nada. Veja se há espaço no disco.");
    case "mudouNoTeclado":
      return falha("As teclas mudaram fora do app. O desenho mostra como estão agora. Nada foi gravado: confira e escolha de novo.");
    case "perfilInativo":
      return falha(`O perfil ativo no teclado é o ${e.ativo}. Nada mudou.`);
    case "naoConferiu": {
      if (!("outras" in e.lido)) break;
      const { valor, outras, macroMudou } = e.lido;
      if (macroMudou) return falha("A macro mudou enquanto a tecla era gravada. Use Desfazer para tirá-la da tecla e confira em Macros.");
      const nomes = outras.slice(0, 4).map(tituloDaTecla).join(", ") + (outras.length > 4 ? ` e mais ${outras.length - 4}` : "");
      return falha(`${tituloDaTecla(indice)} ficou com ${nomeFuncao(valor)}.${outras.length ? ` Também mudou sem ninguém pedir: ${nomes}.` : ""} O desenho mostra o que o teclado tem agora.`);
    }
  }
  return notaDaFalha(e, "tecla");
}
