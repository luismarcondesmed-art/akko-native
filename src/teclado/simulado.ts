// Só para desenvolver no navegador comum. O build de produção não inclui este
// arquivo: ele é importado apenas dentro de `import.meta.env.DEV`.
import { CAMPO, MEMORIA_INICIAL, aplicar, iguais, observar } from "../luz/mudanca";
import { bytesDe, mesma } from "../macros/macro";
import { COPIAS, FALHAS, GUARDADAS, ITENS, PASTA, RECUSADAS, abrir, comparar, resumo } from "../copias/simulado";
import matriz from "../../docs/dados/matriz-3095.json";
import { GRUPOS, NADA, ehCombinacao, grupoDaFuncao, macroDaFuncao, iguais as mesmaFuncao, normal } from "../teclas/funcoes";
import {
  type Alvo,
  ESTADO_INICIAL, type AlvoLuz, type Catalogo, type CatalogoTeclas, type Configuracao, type Efeito, type ErroGravacao, type Estado, type Evento, type Fonte, type ItemDeMacro, type Luz, type Macro, type Macros,
  type MudancaSono, type OperacaoCopia, type Progresso, type Sono, type ResultadoGravacao, type Teclas,
} from "./tipos";

const configuracao: Configuracao = {
  luzPrincipal: { modo: 1, nome: "Fixa", opcao: null, brilho: 4, velocidade: null, velocidadeMax: 4, cor: { tipo: "arcoIris" } },
  luzLateral: { modo: 4, nome: "Onda", opcao: null, brilho: 4, velocidade: 3, velocidadeMax: 3, cor: { tipo: "arcoIris" } },
  sono: { bluetoothLeve: 120, radioLeve: 120, bluetoothProfundo: 900, radioProfundo: 600 },
  perfil: { numero: 1 },
  opcoes: { sistema: 0, camadaFn: 0, trocaWasd: false, confirmado: false },
  debounce: 3,
  versaoRadio: null,
  falhas: [],
};

const ligado: Estado = {
  ...ESTADO_INICIAL,
  conexao: { tipo: "cabo" },
  teclado: { id: 3095, modelo: "5087 V3", firmware: "1.09" },
  configuracao,
  lidoEm: Date.now(),
  gravacao: { ...ESTADO_INICIAL.gravacao, bloqueio: null, liberadas: ["principal", "lateral", "perfil", "tecla", "sono", "debounce", "cores"], combinacoesLiberadas: true },
};

const peloReceptor: Partial<Estado> = {
  conexao: { tipo: "receptor" },
  receptorPresente: true,
  gravacao: { ...ligado.gravacao, bloqueio: "soPeloCabo" },
};

/** O que o backend calcula a partir da ligação e das liberações. */
function completar(e: Estado): Estado {
  const g = e.gravacao;
  const cabo = [...g.liberadas, ...(g.macrosLiberadas.length ? ["macro" as const] : [])];
  const receptor = PELO_RECEPTOR[cenario] ?? [];
  const lista = e.conexao.tipo === "receptor" ? receptor : cabo;
  const de = (a: Alvo) => (g.bloqueio === "semTeclado" ? "semTeclado" : lista.includes(a) ? (e.lendo ? "lendo" : null) : cabo.includes(a) ? "soPeloCabo" : "naoLiberada");
  return { ...e, gravacao: { ...g, porConexao: { cabo, receptor }, bloqueioPorAlvo: { principal: de("principal"), lateral: de("lateral"), perfil: de("perfil"), tecla: de("tecla"), sono: de("sono"), debounce: de("debounce"), cores: de("cores"), macro: de("macro") } } };
}
const PELO_RECEPTOR: Record<string, Alvo[]> = {
  "Receptor grava luz, perfil e sono": ["principal", "lateral", "perfil", "sono", "debounce", "cores"],
  "Receptor grava também as teclas": ["principal", "lateral", "perfil", "sono", "debounce", "tecla", "cores"],
  "Receptor grava teclas, com macros": ["principal", "lateral", "perfil", "sono", "debounce", "tecla", "cores"],
};
const receptorGrava: Estado = { ...ligado, ...peloReceptor, gravacao: ligado.gravacao, bateria: { percentual: 64, atual: true } };

const TODAS = Array.from({ length: 16 }, (_, i) => i);
const comMacros = (macrosLiberadas: number[], tiposDeMacroLiberados: number[]): Estado => ({ ...ligado, gravacao: { ...ligado.gravacao, macrosLiberadas, tiposDeMacroLiberados } });

export const CENARIOS: Record<string, Estado> = {
  "Cabo e receptor": { ...ligado, receptorPresente: true },
  "Só o cabo": ligado,
  Receptor: {
    ...ligado,
    ...peloReceptor,
    bateria: { percentual: 64, atual: true },
    configuracao: {
      ...configuracao,
      luzPrincipal: { modo: 4, nome: "Onda", opcao: { codigo: 2, nome: "para baixo" }, brilho: 2, velocidade: 3, velocidadeMax: 4, cor: { tipo: "fixa", hex: "#00FFFF" } },
      luzLateral: { modo: 0, nome: "Desligada", opcao: null, brilho: 0, velocidade: null, velocidadeMax: 3, cor: null },
      perfil: { numero: 3 },
      sono: { bluetoothLeve: 0, radioLeve: 90, bluetoothProfundo: 5400, radioProfundo: 600 },
    },
  },
  "Receptor grava luz, perfil e sono": receptorGrava,
  "Receptor grava também as teclas": receptorGrava,
  "Valores não reconhecidos": {
    ...ligado,
    configuracao: {
      ...configuracao,
      luzPrincipal: { modo: 4, nome: "Onda", opcao: { codigo: 0, nome: null }, brilho: 3, velocidade: 1, velocidadeMax: 4, cor: { tipo: "desconhecida", codigo: 9 } },
      luzLateral: { modo: 40, nome: null, opcao: null, brilho: null, velocidade: null, velocidadeMax: 3, cor: null },
    },
  },
  "Bateria baixa": { ...ligado, ...peloReceptor, bateria: { percentual: 3, atual: true } },
  "Leitura parcial": {
    ...ligado,
    configuracao: {
      ...configuracao,
      luzLateral: null,
      opcoes: null,
      falhas: [
        { item: "luzLateral", motivo: "O teclado não respondeu pelo rádio" },
        { item: "opcoes", motivo: "O teclado não respondeu pelo rádio" },
      ],
    },
  },
  "Luz já mudada": {
    ...ligado,
    configuracao: {
      ...configuracao,
      luzPrincipal: { modo: 11, nome: "Caleidoscópio", opcao: { codigo: 1, nome: "para dentro" }, brilho: 2, velocidade: 3, velocidadeMax: 4, cor: { tipo: "fixa", hex: "#2EC4B6" } },
      luzLateral: { modo: 0, nome: "Desligada", opcao: null, brilho: 0, velocidade: null, velocidadeMax: 3, cor: null },
    },
    gravacao: {
      ...ligado.gravacao,
      podeDesfazer: ["principal", "lateral"],
      original: {
        principal: { modo: 11, nome: "Caleidoscópio", opcao: { codigo: 0, nome: "para fora" }, brilho: 4, velocidade: 2, velocidadeMax: 4, cor: { tipo: "arcoIris" } },
        lateral: configuracao.luzLateral,
        sono: null,
        debounce: null,
      },
    },
  },
  "Efeito de outra função": {
    ...ligado,
    configuracao: { ...configuracao, luzPrincipal: { modo: 22, nome: "Música", opcao: { codigo: 0, nome: "vertical" }, brilho: 4, velocidade: null, velocidadeMax: 4, cor: { tipo: "arcoIris" } } },
  },
  "Tempos já mudados": {
    ...ligado,
    configuracao: { ...configuracao, sono: { bluetoothLeve: 0, radioLeve: 90, bluetoothProfundo: 64800, radioProfundo: 600 }, debounce: 1 },
    gravacao: { ...ligado.gravacao, podeDesfazer: ["sono", "debounce"], original: { ...ligado.gravacao.original, sono: configuracao.sono, debounce: configuracao.debounce } },
  },
  "Tempos não liberados": { ...ligado, gravacao: { ...ligado.gravacao, liberadas: ["principal", "lateral", "perfil", "tecla"] } },
  "Resposta das teclas não liberada": { ...ligado, gravacao: { ...ligado.gravacao, liberadas: ["principal", "lateral", "perfil", "tecla", "sono"] } },
  "Teclas já mudadas": ligado,
  "Combinações não liberadas": { ...ligado, gravacao: { ...ligado.gravacao, combinacoesLiberadas: false } },
  "Teclas não liberadas": { ...ligado, gravacao: { ...ligado.gravacao, liberadas: ["principal", "lateral", "perfil"] } },
  "Perfil não lido": { ...ligado, configuracao: { ...configuracao, perfil: null, falhas: [{ item: "perfil", motivo: "O teclado repetiu o pedido 84" }] } },
  "Não liberada": { ...ligado, gravacao: { ...ligado.gravacao, bloqueio: "naoLiberada", liberadas: [] } },
  "Macros: só a 1": comMacros([0], [0]),
  "Macros: todas": { ...comMacros(TODAS, [0, 1, 2]), gravacao: { ...comMacros(TODAS, [0, 1, 2]).gravacao, limparLiberado: true } },
  "Macros: sem uso em teclas": comMacros([0], []),
  "Macros: teclas sem leitura": comMacros([0], [0]),
  "Macros: parou no meio": comMacros(TODAS, [0]),
  "Macros: parou no meio, sem volta": comMacros([0], [0]),
  "Macros: leitura recomeça": comMacros([0], [0]),
  "Macros: leitura falha": comMacros([0], [0]),
  "Receptor grava teclas, com macros": { ...receptorGrava, gravacao: comMacros([0], [0]).gravacao },
  "Macros pelo receptor": { ...comMacros([0], [0]), ...peloReceptor, gravacao: { ...comMacros([0], [0]).gravacao, bloqueio: "soPeloCabo" } },
  "Cores por tecla": {
    ...ligado,
    configuracao: { ...configuracao, luzPrincipal: { modo: 13, nome: "Cores por tecla", opcao: { codigo: 0, nome: "padrão 1" }, brilho: 4, velocidade: null, velocidadeMax: 4, cor: null } },
  },
  Procurando: ESTADO_INICIAL,
  "Sem dispositivo": { ...ESTADO_INICIAL, conexao: { tipo: "semDispositivo" } },
  Identificando: { ...ESTADO_INICIAL, conexao: { tipo: "identificando" } },
  "Receptor sem teclado": {
    ...ESTADO_INICIAL,
    conexao: { tipo: "receptorSemTeclado", detalhe: "O teclado não respondeu pelo rádio" },
    receptorPresente: true,
    bateria: { percentual: 42, atual: false },
  },
  "Não suportado": { ...ESTADO_INICIAL, conexao: { tipo: "naoSuportado", id: 3265 } },
  "Outro produto": { ...ESTADO_INICIAL, conexao: { tipo: "naoSuportado", id: null } },
  Erro: {
    ...ESTADO_INICIAL,
    conexao: { tipo: "erro", mensagem: "Falha de comunicação com o dispositivo USB: acesso negado" },
  },
  "Receptor travado": { ...ESTADO_INICIAL, conexao: { tipo: "portaInstavel", emHub: false }, receptorPresente: true },
  "Porta instável no hub": { ...ESTADO_INICIAL, conexao: { tipo: "portaInstavel", emHub: true }, receptorPresente: true },
  "Porta instável": { ...ESTADO_INICIAL, conexao: { tipo: "portaInstavel", emHub: null }, receptorPresente: true },
  Lendo: { ...ligado, lendo: true },
  "Volta rápida": ligado,
  "App parou": ESTADO_INICIAL,
};

let revisao = 1;
const parametros = new URLSearchParams(location.search);
const pedido = parametros.get("cenario") ?? "";
export const cenario = pedido in CENARIOS ? pedido : "Cabo e receptor";

/** Como o teclado responde às próximas gravações. */
export const DESFECHOS: Record<string, ErroGravacao | null> = {
  Confere: null,
  "Demora 3 s": null,
  "Nunca responde": null,
  Recusado: { tipo: "recusado", motivo: "valor fora da faixa" },
  "Sem resposta": { tipo: "semResposta", mensagem: "tempo esgotado" },
  "Original não salvo": { tipo: "originalNaoSalvo", mensagem: "disco cheio" },
  "Mudou no teclado": { tipo: "mudouNoTeclado" },
  Lendo: { tipo: "bloqueada", motivo: "lendo" },
  "Não confere": { tipo: "naoConferiu", lido: configuracao.luzPrincipal! },
  // Só para as teclas:
  "Cópia incompleta": null,
  "Cópia antiga": null,
  "Outro perfil ativo": { tipo: "perfilInativo", ativo: 2 },
  "Teclas sem leitura": null,
  "Cores sem leitura": null,
  // Só para as macros:
  "Macro em uso": null,
  "Incerto, cabo saiu": { tipo: "incerto", caboSaiu: true, causa: null, mensagem: "o dispositivo saiu do USB" },
  "Incerto, cabo ligado": { tipo: "incerto", caboSaiu: false, causa: null, mensagem: "tempo esgotado" },
  // Só pelo receptor:
  "Teclado dormiu": { tipo: "tecladoDormiu", enviado: false },
  "Teclado dormiu, sem saber": { tipo: "tecladoDormiu", enviado: true },
  "Receptor caiu": { tipo: "incerto", caboSaiu: false, causa: "receptorCaiu", mensagem: "o receptor saiu do USB" },
  "Cabo ligado no meio": { tipo: "incerto", caboSaiu: false, causa: "caboLigado", mensagem: "o cabo foi ligado" },
};
/** Como a tela fica logo depois de uma falha dessas. O teclado volta em 3 s. */
function depoisDaFalha(erro: ErroGravacao, volta: Estado): Estado {
  if (erro.tipo === "tecladoDormiu") return CENARIOS["Receptor sem teclado"];
  if (erro.tipo !== "incerto") return volta;
  return erro.caboSaiu || erro.causa === "receptorCaiu" ? CENARIOS["Sem dispositivo"] : volta;
}
const relido = (erro: ErroGravacao, e: Estado): Estado =>
  ({ ...e, lidoEm: Date.now(), ...(erro.tipo === "incerto" && erro.causa === "caboLigado" && { conexao: { tipo: "cabo" as const } }) });
const some = (erro: ErroGravacao) => erro.tipo === "incerto" || erro.tipo === "tecladoDormiu";
const DEMORA: Record<string, number> = { "Demora 3 s": 3000, "Nunca responde": 2 ** 31 - 1 };
const desfechoPedido = parametros.get("desfecho") ?? "";
export const desfecho = desfechoPedido in DESFECHOS ? desfechoPedido : "Confere";
const copiasPedidas = parametros.get("copias") ?? "";
export const copias = COPIAS.includes(copiasPedidas) ? copiasPedidas : COPIAS[0];
let atual = completar(CENARIOS[cenario]);
let copia: Progresso | null = null;
let avisar: (e: Estado) => void = () => {};

function publicar(e: Estado) {
  // O uso nas teclas e os nomes mudam sem outra leitura.
  atual = { ...e, copia, macros: e.macros && macrosDoTeclado(e.macros.progresso) };
  atual = completar(atual);
  avisar({ ...atual, revisao: ++revisao });
}

const efeito = (modo: number, nome: string, usa: string, ...opcoes: [number, string][]): Efeito => ({
  modo, nome, velocidade: usa.includes("v"), cor: usa.includes("c"), escolhivel: !usa.includes("x"),
  opcoes: opcoes.map(([codigo, n]) => ({ codigo, nome: n })),
});
/** Cópia de src-tauri/src/protocolo/leitura.rs, só para o simulador. */
const CATALOGO: Catalogo = {
  principal: {
    velocidadeMax: 4,
    brilhoMax: 4,
    efeitos: [
      efeito(1, "Fixa", "c"), efeito(2, "Respiração", "vc"), efeito(3, "Neon", "v"),
      efeito(4, "Onda", "vc", [2, "para baixo"], [3, "para cima"]), efeito(5, "Ondulação", "vc"), efeito(6, "Gotas", "vc"),
      efeito(7, "Cobra", "vc", [0, "em Z"], [1, "espiral"]), efeito(8, "Ao toque", "vc"), efeito(9, "Convergência", "vc"),
      efeito(10, "Onda senoidal", "vc"), efeito(11, "Caleidoscópio", "vc", [0, "para fora"], [1, "para dentro"]),
      efeito(12, "Onda em linha", "vc"),
      efeito(13, "Cores por tecla", "", [0, "padrão 1"], [1, "padrão 2"], [2, "padrão 3"], [3, "padrão 4"], [4, "padrão 5"]),
      efeito(14, "Laser", "vc"), efeito(15, "Onda circular", "vc", [0, "anti-horário"], [1, "horário"]),
      efeito(16, "Cintilação", "vc"), efeito(17, "Chuva", "vc"), efeito(18, "Meteoro", "vc"), efeito(19, "Apaga ao toque", "vc"),
      efeito(21, "Cor da tela", "x"), efeito(22, "Música", "cx", [0, "vertical"], [1, "separado"], [2, "interseção"]),
      efeito(23, "Trem", "vc"), efeito(24, "Fogos", "vc", [0, "direita"], [1, "esquerda"]),
    ],
  },
  lateral: {
    velocidadeMax: 3,
    brilhoMax: 4,
    efeitos: [
      efeito(0, "Desligada", ""), efeito(1, "Fixa", "c"), efeito(2, "Respiração", "vc"), efeito(3, "Neon", "v"),
      efeito(4, "Onda", "vc"), efeito(5, "Cobra", "vc"),
    ],
  },
};

const memorias = { principal: MEMORIA_INICIAL, lateral: MEMORIA_INICIAL };
const antes: Partial<Record<AlvoLuz, Luz>> = {
  principal: CENARIOS[cenario].gravacao.original.principal ?? undefined,
  lateral: CENARIOS[cenario].gravacao.original.lateral ?? undefined,
};
const esperar = (ms: number) => new Promise((r) => setTimeout(r, ms));
/** Para os testes: tudo que chegou para gravar, e um jeito de mudar o estado como o teclado faria. */
const pedidos: unknown[] = [];
const simular = (mudar: (e: Estado) => Estado) => publicar(mudar(atual));
Object.assign(window, { pedidosSimulados: pedidos, simular });

/** Como o backend: publica o valor lido e só então responde. */
async function gravar(alvo: AlvoLuz, operacao: unknown, calcular: (l: Luz) => Luz | null): Promise<ResultadoGravacao> {
  pedidos.push({ alvo, operacao });
  const luz = () => atual.configuracao![CAMPO[alvo]]!;
  const emAndamento = (sim: boolean) => ({ ...atual.gravacao, emAndamento: sim ? [alvo] : [] });
  const antiga = luz();
  memorias[alvo] = observar(memorias[alvo], antiga);
  const nova = calcular(antiga);
  publicar({ ...atual, gravacao: emAndamento(true) });
  await esperar(DEMORA[desfecho] ?? 250);
  const erro: ErroGravacao | null = nova ? DESFECHOS[desfecho] : { tipo: "semVolta" };
  if (erro) {
    if (some(erro)) {
      const volta = { ...atual, gravacao: { ...emAndamento(false), podeDesfazer: atual.gravacao.podeDesfazer.filter((a) => a !== alvo) } };
      publicar(depoisDaFalha(erro, volta));
      setTimeout(() => publicar(relido(erro, volta)), 3000);
    } else publicar({ ...atual, gravacao: emAndamento(false) });
    throw erro;
  }
  const mudou = !iguais(antiga, nova!);
  if (mudou) antes[alvo] = antiga;
  publicar({
    ...atual,
    configuracao: { ...atual.configuracao!, [CAMPO[alvo]]: nova },
    gravacao: {
      ...emAndamento(false),
      podeDesfazer: mudou ? [...new Set([...atual.gravacao.podeDesfazer, alvo])] : atual.gravacao.podeDesfazer,
      original: { ...atual.gravacao.original, [alvo]: atual.gravacao.original[alvo] ?? antiga },
    },
  });
  return { gravou: mudou };
}

interface Ajustes {
  sono: Sono;
  debounce: number;
}
const ajustesAntes: { [A in keyof Ajustes]: Ajustes[A] | null } = {
  sono: CENARIOS[cenario].gravacao.original.sono, debounce: CENARIOS[cenario].gravacao.original.debounce,
};
async function gravarAjuste<A extends keyof Ajustes>(alvo: A, operacao: unknown, calcular: (v: Ajustes[A]) => Ajustes[A] | null): Promise<ResultadoGravacao> {
  pedidos.push({ alvo, operacao });
  const gravacao = (sim: boolean) => ({ ...atual.gravacao, emAndamento: sim ? [alvo] : [] });
  publicar({ ...atual, gravacao: gravacao(true) });
  await esperar(DEMORA[desfecho] ?? 400);
  const antiga = atual.configuracao![alvo] as Ajustes[A];
  const nova = calcular(antiga);
  const erro: ErroGravacao | null = nova ? DESFECHOS[desfecho] : { tipo: "semVolta" };
  if (erro) {
    const volta = { ...atual, gravacao: gravacao(false) };
    publicar(depoisDaFalha(erro, volta));
    if (some(erro)) setTimeout(() => publicar(relido(erro, volta)), 3000);
    throw erro.tipo === "naoConferiu" ? { ...erro, lido: alvo === "sono" ? antiga : { debounce: antiga } } : erro;
  }
  const gravou = JSON.stringify(nova) !== JSON.stringify(antiga);
  if (gravou) (ajustesAntes as Record<A, Ajustes[A]>)[alvo] = antiga;
  publicar({
    ...atual, configuracao: { ...atual.configuracao!, [alvo]: nova },
    gravacao: {
      ...gravacao(false),
      podeDesfazer: gravou ? [...new Set([...atual.gravacao.podeDesfazer, alvo])] : atual.gravacao.podeDesfazer,
      original: { ...atual.gravacao.original, [alvo]: atual.gravacao.original[alvo] ?? antiga },
    },
  });
  return { gravou };
}

async function trocarPerfil(numero: number): Promise<ResultadoGravacao> {
  pedidos.push({ alvo: "perfil", operacao: numero });
  const base = atual;
  publicar({ ...base, lendo: true, gravacao: { ...base.gravacao, bloqueio: "lendo", emAndamento: ["perfil"] } });
  await esperar(DEMORA[desfecho] ?? 500);
  const erro = DESFECHOS[desfecho];
  if (erro) {
    publicar(depoisDaFalha(erro, base));
    if (some(erro)) setTimeout(() => publicar(relido(erro, base)), 3000);
    throw erro.tipo === "naoConferiu" ? { ...erro, lido: base.configuracao!.perfil } : erro;
  }
  publicar({
    ...base, teclas: null, macros: null, lidoEm: Date.now(),
    configuracao: { ...base.configuracao!, perfil: { numero } },
    gravacao: { ...base.gravacao, podeDesfazer: [] },
  });
  return { gravou: true };
}

// Teclas: as funções de cada perfil, o que tinham antes do app e o passo para desfazer.
const FABRICA = matriz.matrizPadraoHex.toUpperCase().match(/.{8}/g)!;
const mapas: Record<number, string[]> = { 1: [...FABRICA], 2: [...FABRICA], 3: [...FABRICA], 4: [...FABRICA] };
const originais: Record<number, Record<number, string>> = { 1: {}, 2: {}, 3: {}, 4: {} };
const desfeitas: Record<number, Record<number, { antes: string; gravado: string }>> = { 1: {}, 2: {}, 3: {}, 4: {} };
const por = (indices: Record<number, string>) => Object.entries(indices).forEach(([i, v]) => { mapas[1][+i] = v; });
if (["Teclas já mudadas", "Combinações não liberadas"].includes(cenario)) {
  // Caps era Ctrl; Print tinha uma macro; Scroll, Pause e End vieram do programa oficial.
  por({ 3: "00002900", 12: NADA, 78: "0300CD00", 84: "00004500", 90: "09000200", 92: "0E000500", 96: "00E00600", 85: "00E0E129", 86: "00E40600", 8: "00040000" });
  originais[1] = { 3: "0000E000", 12: "00003B00", 78: "03009201", 84: "09000000" };
  desfeitas[1] = { 78: { antes: "03009201", gravado: "0300CD00" } };
}
const CATALOGO_TECLAS: CatalogoTeclas = {
  posicoes: matriz.teclas.map((t) => ({ indice: t.indice, fabrica: t.padrao.toUpperCase(), fixa: t.indice === 77 })),
  funcoes: [
    ...[[0x04, 0x65], [0x87, 0x8b], [0xe0, 0xe7]].flatMap(([de, ate]) => Array.from({ length: ate - de + 1 }, (_, i) => (
      { valor: `0000${(de + i).toString(16).toUpperCase().padStart(2, "0")}00`, grupo: "tecla" as const, id: null }))),
    ...["0300B600", "0300B500", "0300B700", "0300CD00", "03008301", "0300E200", "0300EA00", "0300E900", "03007000", "03006F00"]
      .map((valor) => ({ valor, grupo: "midia" as const, id: valor })),
    ...["03009201", "03008A01", "03009401", "03002102", "03002302", "03002702"].map((valor) => ({ valor, grupo: "atalhos" as const, id: valor })),
    { valor: "0A010000", grupo: "fn", id: "fn" },
    ...["0100F000", "0100F100", "0100F200", "0100F300", "0100F400"].map((valor) => ({ valor, grupo: "mouse" as const, id: valor })),
    { valor: NADA, grupo: "desativada", id: "desativada" },
  ],
  combinaveis: [[0x04, 0x31], [0x33, 0x57], [0x59, 0x63], [0x65, 0x65], [0xe0, 0xe6]].flatMap(([de, ate]) => Array.from({ length: ate - de + 1 }, (_, i) => de + i)),
};
// Função sem nome na interface: a lista mostraria o código.
Object.assign(window, { semNome: CATALOGO_TECLAS.funcoes.filter((f) => !GRUPOS.some((g) => g.id === grupoDaFuncao(f.valor))) });
const gravavel = (v: string) => CATALOGO_TECLAS.funcoes.some((f) => f.valor === normal(v))
  || (atual.gravacao.combinacoesLiberadas && ehCombinacao(v, CATALOGO_TECLAS.combinaveis))
  || macroPode(v);
const macroPode = (v: string) => {
  const m = macroDaFuncao(v);
  return m !== null && atual.gravacao.tiposDeMacroLiberados.includes(m.tipo) && atual.gravacao.macrosLiberadas.includes(m.indice)
    && !pendencia && ["editavel", "preservada"].includes(banco[m.indice].situacao);
};
const teclasDo = (perfil: number): Teclas => ({
  perfil, valores: [...mapas[perfil]], originais: { ...originais[perfil] },
  podeDesfazer: Object.entries(desfeitas[perfil]).filter(([i, d]) => mapas[perfil][+i] === d.gravado && gravavel(d.antes)).map(([i]) => +i),
  podeVoltar: Object.entries(originais[perfil]).filter(([i, v]) => gravavel(v) && !mesmaFuncao(v, mapas[perfil][+i])).map(([i]) => +i),
});

// Macros: o que há em cada uma, a anterior e a original.
interface Guardada { situacao: ItemDeMacro["situacao"]; macro: Macro | null; bytes: number; nome: string | null }
const doConteudo = (macro: Macro, nome: string | null = null): Guardada => ({ situacao: "editavel", macro, bytes: bytesDe(macro.eventos), nome });
const semNada = (i: number): Guardada => ({ situacao: i === 0 || cenario === "Macros: todas" && i < 8 ? "vazia" : "naoSeSabe", macro: null, bytes: 0, nome: null });
const digitar = (codigos: number[], atraso = 60): Evento[] => codigos.flatMap((codigo) => [{ codigo, aperta: true, atraso }, { codigo, aperta: false, atraso }]);
const banco: Guardada[] = TODAS.map(semNada);
const anteriores: Record<number, Guardada> = {};
const primeiras: Record<number, Guardada> = {};
let pendencia: { indice: number; nova: Guardada } | null = null;
if (cenario === "Macros: todas") {
  banco[0] = doConteudo({ repeticoes: 1, eventos: [{ codigo: 0xe1, aperta: true, atraso: 40 }, ...digitar([0x04]), { codigo: 0xe1, aperta: false, atraso: 200 }, ...digitar([0x17, 0x17, 0x28])] }, "Assinatura");
  banco[1] = { situacao: "preservada", macro: null, bytes: 96, nome: null };
  banco[2] = { situacao: "intocavel", macro: null, bytes: 218, nome: null };
  banco[3] = doConteudo({ repeticoes: 5, eventos: digitar([0xf0], 300) });
  mapas[1][90] = "09000300";
  mapas[2][95] = "09010300";
}
if (cenario.startsWith("Macros: parou no meio")) {
  pendencia = { indice: 0, nova: doConteudo({ repeticoes: 1, eventos: digitar([0x05]) }) };
  if (cenario === "Macros: parou no meio") anteriores[0] = doConteudo({ repeticoes: 1, eventos: digitar([0x04]) });
}

function macrosDoTeclado(progresso: Macros["progresso"]): Macros {
  const daMacro = (n: number) => Object.entries(mapas).flatMap(([p, valores]) => valores.flatMap((v, indice) => {
    const m = macroDaFuncao(v);
    return m?.indice === n ? [{ onde: `teclas${p}`, indice, tipo: m.tipo }] : [];
  }));
  const temVolta = (g: Guardada | undefined) => !!g && (g.situacao !== "vazia" || atual.gravacao.limparLiberado);
  return {
    progresso, usosCompletos: cenario !== "Macros: teclas sem leitura",
    itens: banco.map((g, i) => {
      const interrompida = pendencia?.indice === i;
      return {
        ...g, ...(interrompida && { situacao: "incompleta" as const, macro: null }), usos: daMacro(i),
        podeDesfazer: temVolta(anteriores[i]) && (!pendencia || interrompida),
        podeVoltar: temVolta(primeiras[i]) && primeiras[i] !== g && (!pendencia || interrompida),
      };
    }),
  };
}

let lendoMacros: Promise<void> | null = null;
let recomecos = cenario === "Macros: leitura recomeça" ? 1 : 0;
async function lerMacros() {
  pedidos.push({ lerMacros: true });
  const total = 24;
  const fim = (macros: Macros | null) => publicar({ ...atual, leituraDasMacros: null, macros });
  for (let feitos = 0; feitos < total; feitos++) {
    publicar({ ...atual, leituraDasMacros: { feitos, total } });
    await esperar(copias === "Devagar" ? 400 : 40);
    if (atual.conexao.tipo !== "cabo" || (cenario === "Macros: leitura falha" && feitos === 9 && recomecos++ === 0)) {
      fim(null);
      throw { tipo: "semResposta", mensagem: "tempo esgotado" };
    }
    if (cenario === "Macros: leitura recomeça" && feitos === 15 && recomecos-- > 0) feitos = -1;
  }
  fim(macrosDoTeclado(null));
}

/** As recusas do backend, na mesma ordem, e as páginas uma a uma. */
async function gravarMacro(indice: number, operacao: string, nova: Guardada | undefined, ciente = false): Promise<ResultadoGravacao> {
  pedidos.push({ alvo: "macro", indice, operacao, macro: nova?.macro ?? null, ciente });
  const emAndamento = (sim: boolean) => ({ ...atual.gravacao, emAndamento: sim ? ["macro" as const] : [] });
  const falhar = (e: ErroGravacao) => {
    publicar({ ...atual, gravacao: emAndamento(false), macros: atual.macros && macrosDoTeclado(null) });
    throw e;
  };
  publicar({ ...atual, gravacao: emAndamento(true) });
  await esperar(DEMORA[desfecho] ?? 600);
  if (!atual.gravacao.macrosLiberadas.includes(indice)) return falhar({ tipo: "bloqueada", motivo: "naoLiberada" });
  if (pendencia && (pendencia.indice !== indice || operacao === "gravar")) return falhar({ tipo: "macroPendente", indice: pendencia.indice });
  if (!nova) return falhar({ tipo: "semVolta" });
  if (nova.macro && (!nova.macro.eventos.length || bytesDe(nova.macro.eventos) > 218)) return falhar({ tipo: "recusado", motivo: "A macro não cabe" });
  if (desfecho === "Macro em uso" && !jaMudou) {
    jaMudou = true;
    mapas[2][90] = `0900${indice.toString(16).padStart(2, "0")}00`;
  }
  const usos = macrosDoTeclado(null).itens[indice].usos;
  if (usos.length) return falhar({ tipo: "macroEmUso", usos });
  const antes = banco[indice];
  if (desfecho === "Mudou no teclado" && !jaMudou) {
    jaMudou = true;
    banco[indice] = doConteudo({ repeticoes: 1, eventos: digitar([0x1d]) });
    return falhar({ tipo: "mudouNoTeclado" });
  }
  if (antes.macro && nova.macro && mesma(antes.macro, nova.macro)) return publicar({ ...atual, gravacao: emAndamento(false) }), { gravou: false };
  if (antes.situacao === "naoSeSabe" && !ciente) return falhar({ tipo: "recusado", motivo: "Falta confirmar o risco" });
  if (!copiaServe) {
    const falta = guardadas.length === 0 ? "nenhuma" : desfecho === "Cópia incompleta" ? "incompleta" : desfecho === "Cópia antiga" ? "antiga" : null;
    if (falta) return falhar({ tipo: "semCopia", motivo: falta, perfil: null });
  }
  const erro = DESFECHOS[desfecho];
  if (erro && !["incerto", "mudouNoTeclado", "naoConferiu"].includes(erro.tipo)) return falhar(erro);
  const paginas = Math.ceil((2 + nova.bytes + 4) / 56);
  for (let pagina = 1; pagina <= paginas; pagina++) {
    publicar({ ...atual, macros: atual.macros && macrosDoTeclado({ indice, pagina, paginas }) });
    await esperar(150);
    if (erro?.tipo === "incerto" && operacao === "gravar") {
      pendencia = { indice, nova };
      if (antes.situacao !== "vazia" && antes.situacao !== "naoSeSabe") anteriores[indice] = antes;
      const volta = { ...atual, gravacao: emAndamento(false), teclas: null, macros: null };
      publicar(erro.caboSaiu ? CENARIOS["Sem dispositivo"] : volta);
      setTimeout(() => publicar({ ...volta, lidoEm: Date.now() }), 3000);
      throw erro;
    }
  }
  publicar({ ...atual, macros: atual.macros && macrosDoTeclado(null) });
  await esperar(600);
  pendencia = null;
  primeiras[indice] ??= antes;
  anteriores[indice] = antes;
  banco[indice] = nova;
  publicar({ ...atual, gravacao: emAndamento(false), macros: atual.macros && macrosDoTeclado(null) });
  return { gravou: true };
}

let copiaServe = false;
let jaMudou = false;

/** Cinco padrões, como o teclado de fábrica: cada um de uma cor, com as letras WASD em outra. */
const padroes = ["#0A64FF", "#FF5500", "#00FF00", "#7700FF", "#000000"].map((cor) =>
  Array.from({ length: 128 }, (_, i) => ([14, 9, 15, 21].includes(i) ? "#FFFFFF" : cor)));
const voltasDasCores: { antes?: string[]; original?: string[] }[] = padroes.map(() => ({}));
const coresDo = (padrao: number) => {
  const { antes, original } = voltasDasCores[padrao - 1];
  const valores = [...padroes[padrao - 1]];
  return { padrao, valores, podeDesfazer: !!antes, podeVoltar: !!original && original.join() !== valores.join() };
};

async function lerCores(padrao: number) {
  pedidos.push({ lerCores: padrao });
  await esperar(500);
  const motivo = atual.gravacao.bloqueioPorAlvo.cores;
  if (motivo) throw { tipo: "bloqueada", motivo };
  if (desfecho === "Cores sem leitura") throw { tipo: "semResposta", mensagem: "tempo esgotado" };
  publicar({ ...atual, cores: coresDo(padrao) });
}

async function gravarCores(padrao: number, operacao: unknown, calcular: (v: string[]) => string[] | undefined): Promise<ResultadoGravacao> {
  pedidos.push({ alvo: "cores", padrao, operacao });
  const emAndamento = (sim: boolean) => ({ ...atual.gravacao, emAndamento: sim ? ["cores" as const] : [] });
  const lista = padroes[padrao - 1];
  publicar({ ...atual, gravacao: emAndamento(true) });
  await esperar(DEMORA[desfecho] ?? 900);
  const falhar = (e: ErroGravacao) => {
    publicar({ ...atual, gravacao: emAndamento(false), cores: coresDo(padrao) });
    throw e;
  };
  if (desfecho === "Mudou no teclado" && !jaMudou) {
    jaMudou = true;
    lista[0] = "#FFFF00";
    return falhar({ tipo: "mudouNoTeclado" });
  }
  const novo = calcular(lista);
  if (!novo) return falhar({ tipo: "semVolta" });
  const erro = DESFECHOS[desfecho];
  if (erro && some(erro)) {
    const volta = { ...atual, gravacao: emAndamento(false), cores: null };
    publicar(depoisDaFalha(erro, volta));
    setTimeout(() => publicar(relido(erro, volta)), 3000);
    throw erro;
  }
  if (erro && erro.tipo !== "mudouNoTeclado") return falhar(erro);
  voltasDasCores[padrao - 1] = { antes: lista, original: voltasDasCores[padrao - 1].original ?? lista };
  padroes[padrao - 1] = novo;
  publicar({ ...atual, gravacao: emAndamento(false), cores: coresDo(padrao) });
  return { gravou: true };
}

async function lerTeclas(perfil: number) {
  pedidos.push({ lerTeclas: perfil });
  await esperar(400);
  const motivo = atual.gravacao.bloqueioPorAlvo.tecla;
  if (motivo) throw { tipo: "bloqueada", motivo };
  if (desfecho === "Teclas sem leitura") throw { tipo: "semResposta", mensagem: "tempo esgotado" };
  publicar({ ...atual, teclas: teclasDo(perfil) });
}

/** As mesmas recusas do backend, na mesma ordem. */
async function gravarTecla(perfil: number, indice: number, operacao: string, calcular: () => string | undefined): Promise<ResultadoGravacao> {
  pedidos.push({ alvo: "tecla", perfil, indice, operacao });
  const emAndamento = (sim: boolean) => ({ ...atual.gravacao, emAndamento: sim ? ["tecla" as const] : [] });
  const mapa = mapas[perfil];
  publicar({ ...atual, gravacao: emAndamento(true) });
  await esperar(DEMORA[desfecho] ?? 700);
  const falhar = (e: ErroGravacao) => {
    publicar({ ...atual, gravacao: emAndamento(false), teclas: teclasDo(perfil) });
    throw e;
  };
  const ativo = atual.configuracao?.perfil?.numero;
  if (ativo !== perfil) return falhar({ tipo: "perfilInativo", ativo: ativo ?? 1 });
  if (desfecho === "Mudou no teclado" && !jaMudou) {
    jaMudou = true;
    [mapa[66], mapa[9]] = ["00000500", "0300E200"];
    return falhar({ tipo: "mudouNoTeclado" });
  }
  const novo = calcular();
  if (novo === undefined) return falhar({ tipo: "semVolta" });
  const antiga = mapa[indice];
  if (mesmaFuncao(antiga, novo)) return publicar({ ...atual, gravacao: emAndamento(false) }), { gravou: false };
  if (!gravavel(novo)) return falhar({ tipo: "recusado", motivo: `O app não grava a função ${novo} nesta tecla` });
  if (!copiaServe) {
    const falta = guardadas.length === 0 ? "nenhuma" : desfecho === "Cópia incompleta" ? "incompleta" : desfecho === "Cópia antiga" ? "antiga" : null;
    if (falta) return falhar({ tipo: "semCopia", motivo: falta, perfil });
  }
  const erro = DESFECHOS[desfecho];
  if (erro?.tipo === "naoConferiu") {
    [mapa[indice], mapa[9]] = ["00000500", NADA];
    return falhar({ tipo: "naoConferiu", lido: { valor: "00000500", outras: [9] } });
  }
  if (erro && some(erro)) {
    const volta = { ...atual, gravacao: emAndamento(false), teclas: null };
    publicar(depoisDaFalha(erro, volta));
    setTimeout(() => publicar(relido(erro, volta)), 3000);
    throw erro;
  }
  if (erro && erro.tipo !== "mudouNoTeclado") return falhar(erro);
  originais[perfil][indice] ??= antiga;
  desfeitas[perfil][indice] = { antes: antiga, gravado: normal(novo) };
  mapa[indice] = normal(novo);
  publicar({ ...atual, gravacao: emAndamento(false), teclas: teclasDo(perfil) });
  return { gravou: true };
}

const guardadas = copias === "Nenhuma" ? [] : copias === "Muitas cópias"
  ? [...GUARDADAS, ...Array.from({ length: 20 }, (_, i) => resumo(`Cópia ${i + 1}.json`, Date.now() - (i + 9) * 864e5))] : [...GUARDADAS];
let cancelar = false;

/** Um passo por item, como a leitura real, só que mais rápido. */
async function lerTudo(operacao: OperacaoCopia) {
  if (copia) throw { tipo: "emAndamento" };
  if (atual.conexao.tipo !== "cabo") throw { tipo: "bloqueada", motivo: atual.configuracao ? "soPeloCabo" : "semTeclado" };
  pedidos.push({ copia: operacao });
  cancelar = false;
  let fim: unknown = null;
  for (let feitos = 0; feitos < ITENS.length && !fim; feitos++) {
    copia = { operacao, feitos, total: ITENS.length };
    publicar(atual);
    await esperar(copias === "Devagar" ? 270 : 60);
    if (cancelar) fim = { tipo: "cancelada" };
    else if (feitos === 12 && ["Cabo sai", "Teclado para"].includes(copias)) fim = FALHAS[copias];
  }
  copia = null;
  publicar(fim && copias === "Cabo sai" && !cancelar ? CENARIOS["Sem dispositivo"] : atual);
  if (fim) throw fim;
}
const acharCopia = (arquivo: string) => {
  const r = guardadas.find((c) => c.arquivo === arquivo);
  if (!r) throw { tipo: "arquivo", mensagem: `${arquivo} não está mais na pasta das cópias` };
  return r;
};

export const fonteSimulada: Fonte = {
  async criarCopia() {
    await lerTudo("criar");
    if (copias === "Disco cheio") throw FALHAS[copias];
    const agora = new Date();
    const nome = `Akko 5087 V3 ${agora.toLocaleDateString("sv")} ${agora.toLocaleTimeString("sv").replace(":", "h").replace(":", "m")}.json`;
    const nova = resumo(nome, agora.getTime(), {
      perfil: atual.configuracao!.perfil?.numero ?? null, faltando: copias === "Leitura com falhas" ? ["macro3", "cores2"] : [],
    });
    guardadas.unshift(nova);
    copiaServe = true;
    return nova;
  },
  async compararCopia(arquivo) {
    const r = acharCopia(arquivo);
    await lerTudo("comparar");
    return comparar(r, atual.configuracao!, copias === "Só fora do desenho");
  },
  async cancelarCopia() {
    cancelar = true;
  },
  async listarCopias() {
    if (copias === "Pasta sem acesso") throw FALHAS[copias];
    return { pasta: PASTA, copias: [...guardadas], recusadas: copias === "Nenhuma" ? [] : RECUSADAS };
  },
  abrirCopia: async (arquivo) => abrir(acharCopia(arquivo), configuracao),
  gravarPerfil: trocarPerfil,
  catalogoTeclas: async () => CATALOGO_TECLAS,
  lerTeclas,
  gravarTecla: (perfil, i, valor) => gravarTecla(perfil, i, valor, () => valor),
  desfazerTecla: (perfil, i) => gravarTecla(perfil, i, "desfazer", () => desfeitas[perfil][i]?.antes),
  restaurarTecla: (perfil, i) => gravarTecla(perfil, i, "restaurar", () => FABRICA[i]),
  voltarTeclaAoOriginal: (perfil, i) => gravarTecla(perfil, i, "original", () => originais[perfil][i]),
  lerCores,
  gravarCores: (p, cores) => gravarCores(p, cores, (v) => v.map((c, i) => cores[i] ?? c)),
  desfazerCores: (p) => gravarCores(p, "desfazer", () => voltasDasCores[p - 1].antes),
  voltarCoresAoOriginal: (p) => gravarCores(p, "original", () => voltasDasCores[p - 1].original),
  lerMacros: () => (lendoMacros ??= lerMacros().finally(() => { lendoMacros = null; })),
  gravarMacro: (i, macro, ciente) => gravarMacro(i, "gravar", doConteudo(macro), ciente),
  gravarMacroDeNovo: (i) => gravarMacro(i, "deNovo", pendencia?.nova),
  desfazerMacro: (i) => gravarMacro(i, "desfazer", anteriores[i], true),
  voltarMacroAoOriginal: (i) => gravarMacro(i, "original", primeiras[i], true),
  limparMacro: (i) => gravarMacro(i, "limpar", { situacao: "vazia", macro: null, bytes: 0, nome: null }),
  async nomearMacro(i, nome) {
    pedidos.push({ nomearMacro: i, nome });
    banco[i] = { ...banco[i], nome: nome.trim() || null };
    publicar(atual);
  },
  catalogo: async () => CATALOGO,
  gravarLuz: (alvo, m) => gravar(alvo, m, (l) => aplicar(CATALOGO[alvo], l, m, memorias[alvo])),
  gravarSono: (m: MudancaSono) => gravarAjuste("sono", m, (s) => ({ ...s, ...m })),
  gravarDebounce: (v) => gravarAjuste("debounce", v, () => v),
  desfazer: (alvo) => alvo === "sono" || alvo === "debounce" ? gravarAjuste(alvo, "desfazer", () => ajustesAntes[alvo]) : gravar(alvo, "desfazer", () => antes[alvo] ?? null),
  voltarAoOriginal: (alvo) => alvo === "sono" || alvo === "debounce" ? gravarAjuste(alvo, "original", () => atual.gravacao.original[alvo]) : gravar(alvo, "original", () => atual.gravacao.original[alvo]),
  async acompanhar(aoMudar) {
    if (cenario === "App parou") throw new Error("A leitura do teclado parou por um erro interno.");
    avisar = aoMudar;
    publicar(atual);
    if (cenario === "Volta rápida") {
      // Identifica em 200 ms, como no cabo: a tela não deve piscar.
      setTimeout(() => publicar(CENARIOS.Identificando), 1000);
      setTimeout(() => publicar(ligado), 1200);
    }
    return () => {
      avisar = () => {};
    };
  },
  async reler() {
    const base = atual;
    publicar({ ...base, lendo: true });
    setTimeout(() => publicar({ ...base, teclas: null, cores: null, macros: null, lendo: false, lidoEm: base.lidoEm && Date.now() }), 700);
  },
};
