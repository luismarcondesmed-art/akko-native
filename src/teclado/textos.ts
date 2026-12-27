import type { Cor, Estado, ItemLido, Luz } from "./tipos";

export interface Bloco {
  titulo: string;
  frase: string;
}

export interface Mensagem extends Bloco {
  /** O que a pessoa pode fazer. */
  ajuda?: Bloco[];
  /** Uma linha discreta depois da ajuda. */
  nota?: string;
  /** Teclas citadas na ajuda, claras no desenho. */
  destaque?: string[];
}

const FN_Y = ["Fn", "Y"];

export const APP_PAROU: Mensagem = {
  titulo: "O app parou de ler o teclado",
  frase: "Feche o Akko Native e abra de novo",
  ajuda: [{ titulo: "O teclado continua funcionando", frase: "Só o app parou. O que está gravado no teclado não mudou." }],
};

export function mensagem(e: Estado): Mensagem {
  const c = e.conexao;
  const modelo = `Akko ${e.teclado?.modelo ?? ""}`;
  switch (c.tipo) {
    case "procurando":
      return { titulo: "Procurando o teclado", frase: "Verificando as portas USB" };
    case "identificando":
      return { titulo: "Lendo o teclado", frase: "Pelo receptor isso pode levar alguns segundos" };
    case "cabo":
      return { titulo: modelo, frase: `Cabo USB, firmware ${e.teclado?.firmware}` };
    case "receptor":
      return { titulo: modelo, frase: `Receptor 2,4 GHz, firmware ${e.teclado?.firmware}` };
    case "semDispositivo":
      return {
        titulo: "Nenhum teclado conectado",
        frase: "Ligue o teclado e ele aparece aqui sozinho",
        destaque: FN_Y,
        ajuda: [
          { titulo: "Com o cabo", frase: "Ligue o USB no teclado e no computador." },
          { titulo: "Sem fio", frase: "Ligue o receptor 2,4 GHz no computador e pressione Fn+Y, as duas teclas claras no desenho." },
          { titulo: "Por Bluetooth", frase: "O teclado funciona, mas o app ainda não consegue ler nada dele." },
        ],
      };
    case "receptorSemTeclado":
      return {
        titulo: "O teclado não responde",
        frase: "O receptor está ligado, mas não encontra o teclado",
        destaque: FN_Y,
        ajuda: [
          { titulo: "Acorde o teclado", frase: "Pressione qualquer tecla. Ele dorme sozinho quando fica parado." },
          { titulo: "Volte para 2,4 GHz", frase: "Pressione Fn+Y, as duas teclas claras no desenho." },
          {
            titulo: "Confira a carga",
            frase: `${e.bateria ? `A última carga informada foi ${e.bateria.percentual}%. ` : ""}Se a bateria acabou, ligue o cabo USB.`,
          },
        ],
      };
    case "naoSuportado":
      return {
        titulo: "Este teclado não é compatível",
        frase: "Conecte o Akko 5087 V3 para usar o app",
        ajuda: [
          {
            titulo: "O que está conectado",
            frase: `${c.id === null ? "O dispositivo é de outro modelo." : `O modelo tem o código ${c.id}.`} O app só funciona com o 5087 V3 de código 3095.`,
          },
          { titulo: "Nada foi alterado", frase: "O app não gravou nada nesse dispositivo." },
        ],
      };
    case "portaInstavel":
      if (c.emHub === false)
        return {
          titulo: "O teclado digita, mas o app não consegue configurá-lo",
          frase: "O receptor parou de responder ao app",
          ajuda: [
            { titulo: "Tire o receptor e ligue de novo", frase: "Pode ser na mesma porta. O app reconhece sozinho." },
            { titulo: "Se continuar", frase: "Use outra porta do computador, ou ligue o cabo: por ele tudo funciona." },
          ],
          nota: "Para não cortar a sua digitação, o app só tenta de novo de vez em quando.",
        };
      return {
        titulo: "O teclado digita, mas o app não consegue configurá-lo",
        frase: c.emHub ? "O receptor está em um hub USB que corta a conexão" : "O receptor se desconecta desta porta USB",
        ajuda: [
          { titulo: "Mude o receptor de porta", frase: "Ligue-o direto no computador, não no monitor nem em um hub. O app reconhece sozinho." },
          { titulo: "Ou ligue o cabo", frase: "Pelo cabo tudo funciona." },
        ],
        nota: "O app parou de tentar para não cortar a sua digitação.",
      };
    case "erro":
      return {
        titulo: "Não foi possível falar com o teclado",
        frase: "O app continua tentando sozinho",
        ajuda: [
          { titulo: "Feche outros programas", frase: "Se o IOT Manager ou o site da Akko estiver aberto, feche-o." },
          { titulo: "Ligue de novo", frase: "Desconecte o cabo ou o receptor e ligue outra vez." },
        ],
        nota: `Detalhe: ${c.mensagem.replace(/\.$/, "")}.`,
      };
  }
}

/** O próprio teclado avisa em vermelho abaixo disso (Fn+Espaço). */
const BATERIA_BAIXA = 30;

export function textoBateria({ conexao, bateria }: Estado): { frase: string; alerta?: boolean } {
  if (conexao.tipo === "cabo") return { frase: "A carga só aparece sem o cabo, pelo receptor." };
  if (!bateria) return { frase: "O teclado ainda não informou a carga." };
  if (!bateria.atual) return { frase: `A última carga informada foi ${bateria.percentual}%.` };
  if (bateria.percentual < BATERIA_BAIXA) return { frase: `${bateria.percentual}%. Ligue o cabo para carregar.`, alerta: true };
  return { frase: `${bateria.percentual}%` };
}

const hora = new Intl.DateTimeFormat("pt-BR", { hour: "2-digit", minute: "2-digit", second: "2-digit" });

export function textoRodape({ conexao, configuracao, lidoEm }: Estado, lendo: boolean): string | null {
  if (lendo) return "Lendo o teclado";
  if (conexao.tipo === "receptorSemTeclado" && conexao.detalhe) return `${conexao.detalhe}.`;
  if (configuracao?.falhas.length) return "Parte da leitura falhou. Use “Ler de novo” se não se completar sozinha.";
  if (configuracao && lidoEm) return `O desenho mostra o que foi lido do teclado às ${hora.format(lidoEm)}.`;
  return null;
}

/** Cores prontas do firmware. */
export const CORES: Record<string, string> = {
  "#FF0000": "vermelho", "#00FF00": "verde", "#0000FF": "azul", "#FF5500": "laranja",
  "#7700FF": "roxo", "#FFFF00": "amarelo", "#FFFFFF": "branco",
};

export function textoCor(cor: Cor): string {
  switch (cor.tipo) {
    case "arcoIris":
      return "arco-íris";
    case "fixa":
      return CORES[cor.hex] ?? `cor ${cor.hex}`;
    case "desconhecida":
      return `cor não reconhecida (${cor.codigo})`;
  }
}

function textoOpcao({ codigo, nome }: NonNullable<Luz["opcao"]>): string {
  return nome ?? `opção não reconhecida (${codigo})`;
}

/** Uma luz em uma frase: "Onda, para baixo, arco-íris, brilho 4 de 4, velocidade 3 de 4". */
export function resumoLuz(l: Luz): string {
  const nome = l.nome ?? `Efeito não reconhecido (${l.modo})`;
  if (l.nome === "Desligada") return nome;
  return [
    nome,
    l.opcao && textoOpcao(l.opcao),
    l.cor && textoCor(l.cor),
    l.brilho === null ? "brilho não reconhecido" : `brilho ${l.brilho} de 4`,
    l.velocidade !== null && `velocidade ${l.velocidade} de ${l.velocidadeMax}`,
  ].filter(Boolean).join(", ");
}

export function duracao(segundos: number): string {
  if (segundos === 0) return "nunca";
  const h = Math.floor(segundos / 3600);
  const min = Math.floor((segundos % 3600) / 60);
  const s = segundos % 60;
  return [h && `${h} h`, min && `${min} min`, s && `${s} s`].filter(Boolean).join(" ");
}

export const NOME_ITEM: Record<ItemLido, string> = {
  luzPrincipal: "luz das teclas",
  luzLateral: "luz lateral",
  sono: "tempos de sono",
  perfil: "perfil",
  opcoes: "opções",
  debounce: "resposta das teclas",
  versaoRadio: "versão do rádio",
};
