import { textoCor } from "./teclado/textos";
import type { Alvo, AlvoLuz, ErroGravacao, Gravacao, Luz, MudancaLuz } from "./teclado/tipos";

// O que o rodapé diz sobre as gravações. Textos combinados em docs/contratos/F07.md e F09.md.

export const NOME_ALVO: Record<AlvoLuz, string> = { principal: "Luz das teclas", lateral: "Luz lateral" };
export const COMPARANDO = "Assim estava antes de o app mudar. O teclado não foi alterado.";
export const GRAVANDO = "Gravando no teclado";
export const TROCANDO = "Trocando de perfil";
export const DEMORANDO = "O teclado ainda não respondeu. Se continuar assim, tire o cabo e ligue de novo.";
export const DEMORANDO_PELO_RECEPTOR = "O teclado ainda não respondeu pelo receptor. Aperte uma tecla nele e veja se está ligado e por perto.";

export interface Nota {
  texto: string;
  falha?: boolean;
  /** Vale só até o app reler o teclado depois deste instante. */
  ateReler?: number;
  /** Vale só enquanto este for o perfil do teclado. */
  noPerfil?: number;
}

/** Um resultado novo não apaga uma falha que acabou de aparecer: ficam as duas frases. */
export const semPerderFalha = (nova: Nota | null) => (n: Nota | null): Nota | null => {
  if (!n?.falha) return nova;
  if (!nova || n.texto.includes(nova.texto)) return n;
  // Duas falhas só somem na releitura se as duas somem.
  return { ...n, texto: `${n.texto} ${nova.texto}`, ateReler: nova.falha && !nova.ateReler ? undefined : n.ateReler };
};

/** "Luz das teclas: Respiração, brilho 2. Gravado e conferido." */
export function textoGravado(alvo: AlvoLuz, m: MudancaLuz, nova: Luz): string {
  const partes = [
    m.modo !== undefined && nova.nome,
    m.opcao !== undefined && nova.opcao?.nome,
    m.cor && textoCor(m.cor),
    m.brilho !== undefined && `brilho ${m.brilho}`,
    m.velocidade !== undefined && `velocidade ${m.velocidade}`,
  ].filter(Boolean);
  return `${NOME_ALVO[alvo]}: ${partes.join(", ")}. Gravado e conferido.`;
}

const BLOQUEIO: Record<NonNullable<Gravacao["bloqueio"]>, string | null> = {
  naoLiberada: "Esta mudança ainda não foi testada neste teclado.",
  semTeclado: null, // a tela da conexão já diz o que fazer
  soPeloCabo: "Para mudar o teclado, ligue o cabo USB.",
  lendo: "Lendo o teclado. Tente de novo em um instante.",
};

/** Por que os controles estão só para leitura. "Lendo" passa sozinho e não os trava. */
export function motivoSoLeitura(g: Gravacao, alvo: Alvo): string | null {
  const bloqueio = g.bloqueioPorAlvo[alvo];
  if (bloqueio === "soPeloCabo") {
    const so = (a: Alvo) => g.bloqueioPorAlvo[a] === "soPeloCabo" && g.porConexao.cabo.includes(a);
    const luz = so("principal") && so("lateral") ? "a luz" : so("principal") ? "a luz das teclas" : so("lateral") && "a luz lateral";
    const partes = [luz, so("tecla") && "as teclas", so("macro") && "as macros", so("sono") && "o sono", so("debounce") && "a resposta das teclas", so("perfil") && "o perfil"].filter(Boolean);
    const ultima = partes.pop();
    if (!ultima) return BLOQUEIO.soPeloCabo;
    return `Para mudar ${partes.length ? `${partes.join(", ")} ou ${ultima}` : ultima}, ligue o cabo USB.`;
  }
  return bloqueio && bloqueio !== "lendo" ? BLOQUEIO[bloqueio] : null;
}

function ehErroGravacao(e: unknown): e is ErroGravacao {
  return typeof e === "object" && e !== null && "tipo" in e;
}

export function notaDaFalha(e: unknown, alvo: Alvo): Nota | null {
  const perfil = alvo === "perfil";
  /** O que muda entre os dois ajustes do módulo Teclado e as cores; `null` nos outros alvos. */
  const ajuste = alvo === "sono"
    ? { atual: "os tempos atuais", mudou: "Os tempos mudaram", onde: "A tabela" }
    : alvo === "debounce" ? { atual: "a resposta atual das teclas", mudou: "A resposta das teclas mudou", onde: "O controle" }
      : alvo === "cores" ? { atual: "as cores atuais", mudou: "As cores mudaram", onde: "O desenho" } : null;
  const falha = (texto: string): Nota => ({ texto, falha: true });
  if (!ehErroGravacao(e)) return falha(`O app não conseguiu fazer a gravação. ${e instanceof Error ? e.message : String(e)}`);
  switch (e.tipo) {
    case "bloqueada": {
      const texto = BLOQUEIO[e.motivo];
      return texto ? falha(texto) : null;
    }
    case "recusado":
      if (ajuste) return falha(`${e.motivo.replace(/\.$/, "")}. Nada mudou.`);
      return falha(perfil ? "O teclado não aceita esse perfil. Nada mudou." : "O teclado não aceita esse valor. Nada mudou. Escolha outro.");
    case "semResposta":
      return falha("O teclado não respondeu. Nada mudou nele. Tente de novo.");
    case "tecladoDormiu":
      return e.enviado
        ? { ...falha("O teclado parou de responder durante a gravação. Aperte uma tecla nele: o app vai conferir o que ficou."), ateReler: Date.now() }
        : falha("O teclado não respondeu pelo receptor. Nada mudou. Aperte uma tecla nele para acordá-lo e mude de novo.");
    case "originalNaoSalvo":
      return falha(`Não consegui guardar ${ajuste?.atual ?? "a luz atual"} no computador, então não mudei nada. Veja se há espaço no disco.`);
    // Só as teclas; em teclas/textos.ts está o que dizer delas.
    case "semCopia":
      return falha("Falta uma cópia de segurança. Nada mudou.");
    case "perfilInativo":
      return falha("Esse perfil não está ativo no teclado. Nada mudou.");
    case "macroEmUso":
      return falha("Uma tecla usa esta macro. Dê outra função a ela antes. Nada mudou.");
    case "macroPendente":
      return falha(`A gravação da Macro ${e.indice + 1} parou no meio. Resolva em Macros antes. Nada mudou.`);
    case "semVolta":
      return falha("Não há mudança do app para desfazer.");
    case "mudouNoTeclado":
      if (alvo === "cores") return falha("As cores mudaram no teclado, e o desenho já mostra as novas. Nada foi gravado. Confira e grave de novo.");
      return falha(`${ajuste ? `${ajuste.mudou} fora do app` : "A luz mudou pelo próprio teclado"}. O app não desfez, para manter essa mudança.`);
    case "naoConferiu":
      if (alvo === "cores") return falha("Algumas teclas ficaram com outra cor. Grave de novo.");
      return falha(perfil
        ? "O teclado ficou em outro perfil. O número marcado é o que ele tem agora."
        : `O teclado ficou com outro valor. ${ajuste?.onde ?? "O desenho"} mostra o que ele tem agora.`);
    case "incerto":
      return {
        falha: true,
        ateReler: Date.now(),
        texto: e.caboSaiu
          ? "O cabo saiu durante a gravação. Religue para o app conferir o que ficou."
          : e.causa === "receptorCaiu"
            ? "O receptor saiu do computador durante a gravação. Ligue-o de novo para o app conferir o que ficou."
            : e.causa === "caboLigado"
              ? "O cabo foi ligado durante a gravação pelo receptor. O app vai conferir o que ficou pelo cabo."
              : "Não deu para conferir a gravação. O app vai ler o teclado de novo.",
      };
  }
}
