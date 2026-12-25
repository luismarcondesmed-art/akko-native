import { useEffect, useRef, useState, type Dispatch, type RefObject, type SetStateAction } from "react";
import type { ControleCopias } from "../copias/useCopias";
import { motivoSoLeitura, semPerderFalha, type Nota } from "../gravacao";
import type { ErroGravacao, Estado, FaltaDaCopia, Fonte, Macro, Macros } from "../teclado/tipos";
import type { Leitura } from "../teste/sinais";
import { BYTES, VAZIA, bytesDe, fimDo, igualarTempos, inserir, mesma, mudarTempos, nomeDoCodigo, passosDe, tirar, type Passo } from "./macro";
import { nomeMacro, notaDaMacro, textoUsos } from "./textos";
import { useCaptura } from "./useCaptura";

export type Operacao =
  | { tipo: "gravar"; indice: number; macro: Macro; ciente: boolean }
  | { tipo: "deNovo" | "desfazer" | "voltar" | "limpar"; indice: number };

/** O que precisa de resposta antes de seguir. */
export type Pergunta =
  | { motivo: "risco" | "troca" | "limpar" }
  | { motivo: "copia"; falta: FaltaDaCopia; operacao: Operacao }
  /** `destino`: a macro que a pessoa quis abrir. `null`: só descartar. */
  | { motivo: "descartar"; destino: number | null };

interface Rascunho {
  indice: number;
  macro: Macro;
  /** Para desfazer, um passo por vez. */
  passado: Macro[];
}

const LIMITE_VAZIAS = 3;
/** Tempo do clique duplo no Windows. */
const CLIQUE_DUPLO = 500;
const FEITO = { gravar: "gravada", deNovo: "gravada", desfazer: "de volta à anterior", voltar: "de volta ao original", limpar: "esvaziada" };

const enviar = (f: Fonte, o: Operacao) => {
  switch (o.tipo) {
    case "gravar": return f.gravarMacro(o.indice, o.macro, o.ciente);
    case "deNovo": return f.gravarMacroDeNovo(o.indice);
    case "desfazer": return f.desfazerMacro(o.indice);
    case "voltar": return f.voltarMacroAoOriginal(o.indice);
    case "limpar": return f.limparMacro(o.indice);
  }
};

/** Macros (F17): leitura, rascunho, captura e gravação. Vive no App: o rascunho sobrevive à troca de módulo. */
export function useControleMacros(
  estado: Estado, fonte: Fonte | null, aberto: boolean, setNota: Dispatch<SetStateAction<Nota | null>>,
  /** Há uma troca de perfil pedida: ela relê o painel e as macros. */
  trocandoPerfil: RefObject<boolean>,
  copias: ControleCopias,
  leitura: Leitura,
  /** O módulo Teclas precisa delas para oferecer macros como função. */
  lerJunto: boolean,
) {
  const g = estado.gravacao;
  const soLeitura = motivoSoLeitura(g, "macro");
  const lidas = soLeitura ? null : estado.macros;

  // Leitura. As macros somem do estado sempre que o painel é relido.
  const [lendo, setLendo] = useState(false);
  const [falhaAoLer, setFalhaAoLer] = useState<{ em: number | null } | null>(null);
  const vazias = useRef(0);
  const falhou = falhaAoLer !== null && falhaAoLer.em === estado.lidoEm;
  const precisa = (aberto || lerJunto) && !lidas && !soLeitura && !estado.lendo && g.bloqueioPorAlvo.macro === null && estado.configuracao !== null && !falhou;
  const lidoEm = estado.lidoEm;
  useEffect(() => {
    if (lidas) vazias.current = 0;
  }, [lidas]);
  useEffect(() => {
    if (!precisa || lendo || !fonte) return;
    setLendo(true);
    fonte.lerMacros()
      .then(() => {
        if (++vazias.current >= LIMITE_VAZIAS) setFalhaAoLer({ em: lidoEm });
      }, () => setFalhaAoLer({ em: lidoEm }))
      .finally(() => setLendo(false));
  }, [precisa, lendo, fonte, lidoEm]);
  const lerDeNovo = () => {
    vazias.current = 0;
    setFalhaAoLer(null);
  };
  const andamento = estado.leituraDasMacros;
  /** A leitura recomeçou do zero porque algo mudou no teclado. */
  const [feitos, setFeitos] = useState({ antes: 0, recomecou: false });
  const agoraFeitos = andamento?.feitos ?? 0;
  if (!andamento ? feitos.antes || feitos.recomecou : agoraFeitos !== feitos.antes) {
    setFeitos({ antes: agoraFeitos, recomecou: andamento !== null && (feitos.recomecou || agoraFeitos < feitos.antes) });
  }

  /** Até a releitura acabar, ficam as últimas: quem edita não perde a tela. */
  const [ultimas, setUltimas] = useState<Macros | null>(null);
  if (lidas && lidas !== ultimas) setUltimas(lidas);
  const vistas = lidas ?? (soLeitura ? null : ultimas);

  const [pedido, setIndice] = useState<number | null>(null);
  const liberada = (i: number) => g.macrosLiberadas.includes(i);
  /** As que se podem gravar e as que já têm alguma coisa. */
  const visiveis = vistas?.itens.flatMap((m, i) => (liberada(i) || (m.situacao !== "vazia" && m.situacao !== "naoSeSabe") ? [i] : [])) ?? [];
  const indice = pedido !== null && visiveis.includes(pedido) ? pedido : visiveis[0] ?? 0;
  const item = vistas?.itens[indice] ?? null;
  const pendente = vistas?.itens.findIndex((m) => m.situacao === "incompleta") ?? -1;

  const [rascunho, setRascunho] = useState<Rascunho | null>(null);
  const [passo, setPasso] = useState<number | null>(null);
  const [pergunta, setPergunta] = useState<Pergunta | null>(null);
  const [criando, setCriando] = useState(false);
  const [capturando, setCapturando] = useState(false);
  const [emVoo, setEmVoo] = useState<Operacao | null>(null);
  const enviando = useRef(false);
  /** O teclado já recebeu todas as páginas: falta conferir. */
  const [enviou, setEnviou] = useState(false);
  const progresso = estado.macros?.progresso ?? null;
  if (emVoo && progresso && !enviou) setEnviou(true);
  /** Campos com um valor que não serve: gravar agora levaria o valor antigo. */
  const invalidos = useRef(new Set<string>());

  // Gravada, ou conferida depois de uma dúvida: o rascunho já está no teclado.
  const doRascunho = rascunho && lidas?.itens[rascunho.indice].macro;
  if (rascunho && doRascunho && !emVoo && !capturando && mesma(doRascunho, rascunho.macro)) setRascunho(null);

  const meu = rascunho?.indice === indice ? rascunho : null;
  const base = item?.macro ?? VAZIA;
  const macro = meu?.macro ?? base;
  const mudou = rascunho !== null && !mesma(rascunho.macro, vistas?.itens[rascunho.indice].macro ?? VAZIA);
  const bytes = bytesDe(macro.eventos);
  const passos = passosDe(macro.eventos);
  const marcado = passos.find((p) => p.em === passo) ?? null;

  const emUso = item !== null && item.usos.length > 0;
  /** Para onde levar o que está em uso ou não pode ser trocado: outra macro liberada e sem uso. */
  const vaga = vistas?.itens.findIndex((m, i) => i !== indice && liberada(i) && !m.usos.length && (m.situacao === "vazia" || m.situacao === "naoSeSabe")) ?? -1;
  /** Por que esta macro não pode ser gravada, em ordem de importância. */
  const impedimento = !vistas || !item || item.situacao === "incompleta" ? null
    : pendente >= 0 ? `A gravação da ${nomeMacro(pendente)} parou no meio. Resolva essa antes de gravar outra.`
      : !liberada(indice) ? "Gravar esta macro ainda não foi testado neste teclado."
        : item.situacao === "intocavel" ? "Por segurança, o app não grava por cima dela: não conseguiria devolvê-la."
          : !vistas.usosCompletos ? "Algumas teclas não puderam ser lidas, e uma delas pode usar esta macro. Leia de novo antes de gravar."
            : emUso ? `Em uso: ${textoUsos(item.usos)}. Para mudar, dê antes outra função à tecla${vaga >= 0 ? " ou continue em outra macro" : ""}.`
              : null;
  const livre = lidas !== null && emVoo === null && !criando && !capturando && g.bloqueioPorAlvo.macro === null && copias.operacao === null;
  /** Mexer no rascunho não depende do teclado, só de não haver outra coisa no lugar dele. */
  const aberta = item !== null && ["vazia", "naoSeSabe", "editavel"].includes(item.situacao);
  /** Uma gravação interrompida abriu outra macro por cima do rascunho. */
  const alheio = mudou && !meu ? rascunho.indice : null;
  const editavel = item !== null && alheio === null && liberada(indice) && (aberta || meu !== null) && !emVoo && !pergunta;
  const podeGravar = livre && !pergunta && impedimento === null && item?.situacao !== "incompleta" && meu !== null && mudou && macro.eventos.length > 0 && bytes <= BYTES;

  // A pergunta e o editor ocupam o mesmo lugar: o segundo clique de um clique duplo cairia no outro.
  const trocouEm = useRef(0);
  useEffect(() => {
    trocouEm.current = Date.now();
  }, [pergunta, criando, emVoo]);
  const cedo = () => Date.now() - trocouEm.current < CLIQUE_DUPLO;

  const agora = useRef({ aberto });
  useEffect(() => {
    agora.current = { aberto };
  });

  const executar = (o: Operacao) => {
    if (!fonte || enviando.current || trocandoPerfil.current) return;
    enviando.current = true;
    setEnviou(false);
    setPasso(null);
    setPergunta(null);
    setNota(null);
    setEmVoo(o);
    enviar(fonte, o)
      .then(({ gravou }) => {
        if (o.tipo === "gravar") setRascunho((r) => (r?.macro === o.macro ? null : r));
        setNota(semPerderFalha({ texto: gravou ? `${nomeMacro(o.indice)} ${FEITO[o.tipo]} e conferida.` : `A ${nomeMacro(o.indice)} já estava assim no teclado.` }));
      })
      .catch((e: ErroGravacao) => {
        if (e?.tipo === "semCopia" && agora.current.aberto) return setPergunta({ motivo: "copia", falta: e.motivo, operacao: o });
        const nota = notaDaMacro(e, o.indice);
        if (nota) setNota(semPerderFalha(nota));
      })
      .finally(() => {
        enviando.current = false;
        setEmVoo(null);
      });
  };

  const mudar = (novo: Macro) => {
    if (!editavel || capturando) return false;
    setNota(null);
    setRascunho({ indice, macro: novo, passado: [...(meu?.passado ?? []), macro].slice(-50) });
    return true;
  };
  const mudarEventos = (eventos: Macro["eventos"]) => mudar({ ...macro, eventos });

  const captura = useCaptura(capturando, leitura, bytes, (novos, fim) => {
    setCapturando(false);
    if (novos.length) {
      setRascunho({ indice, macro: { ...macro, eventos: [...macro.eventos, ...novos] }, passado: [...(meu?.passado ?? []), macro].slice(-50) });
    }
    if (fim === "foco") setNota({ texto: `A captura parou porque o app saiu da frente. ${novos.length ? "O que veio antes está na macro." : "Nada foi capturado."}`, falha: true });
    if (fim === "cheia") setNota({ texto: "A captura parou: não cabe mais nada nesta macro.", falha: true });
  });
  const { parar } = captura;
  // Sem a mesa não há o botão de parar.
  const semMesa = capturando && (!aberto || item === null || !editavel);
  useEffect(() => {
    if (semMesa) parar();
  });

  const abrir = (i: number) => {
    setNota(null);
    setPasso(null);
    setPergunta(null);
    setIndice(i);
    if (!mudou) setRascunho(null);
  };
  const descartar = (destino: number | null) => {
    setRascunho(null);
    abrir(destino ?? indice);
  };

  // Uma gravação que parou no meio vem antes de tudo.
  const [avisada, setAvisada] = useState(-1);
  if (avisada !== pendente && lidas) {
    setAvisada(pendente);
    if (pendente >= 0 && !capturando) setIndice(pendente);
  }

  const gravar = (ciente = false) => podeGravar && executar({ tipo: "gravar", indice, macro, ciente });
  const copiarEGravar = async (operacao: Operacao) => {
    if (criando || copias.operacao) return;
    setCriando(true);
    const criou = await copias.criar();
    setCriando(false);
    if (criou) executar(operacao);
  };
  const daMacro = (tipo: "deNovo" | "desfazer" | "voltar" | "limpar", pode: boolean) => ({
    pode: pode && livre && !pergunta && (item?.situacao === "incompleta" || impedimento === null),
    fazer: () => {
      if (!pode || !livre || cedo()) return;
      if (tipo === "limpar" && pergunta?.motivo !== "limpar") return setPergunta({ motivo: "limpar" });
      executar({ tipo, indice });
    },
  });
  // Na interrompida, o rascunho é o que não terminou de ir.
  const semRascunho = !mudou || item?.situacao === "incompleta";

  return {
    soLeitura, vistas, lendo: !lidas && !falhou, falhou, lerDeNovo, andamento, recomecou: feitos.recomecou,
    visiveis, liberada, alheio, indice, item, pendente, impedimento, vaga, emUso, livre,
    escolher: (i: number) => {
      if (i === indice || emVoo || criando) return;
      if (capturando) return parar();
      // Pelo que está no teclado: um rascunho de outra macro também se perderia.
      if (mudou && i !== rascunho?.indice) return setPergunta({ motivo: "descartar", destino: i });
      abrir(i);
    },
    macro, base, meu, mudou, aberta, editavel, bytes, passos, marcado,
    marcar: (p: Passo) => setPasso(p.em === passo ? null : p.em),
    desmarcar: () => setPasso(null),
    comecarOutra: () => liberada(indice) && alheio === null && !cedo() && setRascunho({ indice, macro: VAZIA, passado: [] }),
    repetir: (repeticoes: number) => repeticoes !== macro.repeticoes && mudar({ ...macro, repeticoes }),
    tempos: (p: Passo, segura: number, espera: number) => mudarEventos(mudarTempos(macro.eventos, p, segura, espera)),
    igualar: (p: Passo) => mudarEventos(igualarTempos(macro.eventos, p)),
    tirar: (p: Passo) => {
      if (!mudarEventos(tirar(macro.eventos, p))) return;
      setPasso(null);
    },
    /** Depois do passo escolhido, ou no fim. */
    inserir: (seguradas: number[], codigo: number) => {
      const em = marcado ? fimDo(marcado) : macro.eventos.length;
      const eventos = inserir(macro.eventos, em, seguradas, codigo);
      if (!eventos) return setNota({ texto: `${nomeDoCodigo(codigo)} não entrou: uma dessas teclas já está apertada nesse ponto.`, falha: true });
      if (bytesDe(eventos) > BYTES) return setNota({ texto: `${nomeDoCodigo(codigo)} não entrou: não cabe mais nada nesta macro.`, falha: true });
      if (mudarEventos(eventos) && marcado) setPasso(passosDe(eventos).filter((p) => p.em < em + 2 * (seguradas.filter((c) => c !== codigo).length + 1)).pop()?.em ?? null);
    },
    desfazerRascunho: () => {
      if (!meu?.passado.length || !editavel || capturando) return;
      setNota(null);
      setPasso(null);
      setRascunho({ ...meu, macro: meu.passado[meu.passado.length - 1], passado: meu.passado.slice(0, -1) });
    },
    podeDesfazerRascunho: mudou && meu !== null && meu.passado.length > 0,
    capturando, captura,
    capturar: () => {
      if (!editavel || capturando || cedo()) return;
      setNota(null);
      setPasso(null);
      setCapturando(true);
    },
    invalidos,
    podeGravar,
    gravar: () => {
      if (!podeGravar || cedo()) return;
      if (invalidos.current.size) return setNota({ texto: "Há um número que não serve. Corrija antes de gravar.", falha: true });
      setNota(null);
      setPasso(null);
      if (item?.situacao === "naoSeSabe") return setPergunta({ motivo: "risco" });
      if (item?.situacao === "preservada") return setPergunta({ motivo: "troca" });
      gravar();
    },
    pedirDescarte: () => mudou && !emVoo && !criando && !cedo() && setPergunta({ motivo: "descartar", destino: null }),
    /** Leva o rascunho para uma macro que pode ser gravada. */
    levarParaVaga: () => {
      if (vaga < 0 || cedo() || (rascunho && !meu)) return;
      abrir(vaga);
      setRascunho({ indice: vaga, macro, passado: meu?.passado ?? [] });
    },
    deNovo: daMacro("deNovo", item?.situacao === "incompleta"),
    desfazer: daMacro("desfazer", semRascunho && !!item?.podeDesfazer),
    voltar: daMacro("voltar", semRascunho && !!item?.podeVoltar),
    limpar: daMacro("limpar", semRascunho && g.limparLiberado && (item?.situacao === "editavel" || item?.situacao === "preservada")),
    nomear: (nome: string) => {
      if (!fonte || nome.trim() === (item?.nome ?? "")) return;
      setNota(null);
      fonte.nomearMacro(indice, nome).catch((e) => setNota(notaDaMacro(e, indice)));
    },
    /** Já está no teclado, conferida, e pode ir para uma tecla. */
    podeUsar: !mudou && lidas !== null && pendente < 0 && !emVoo && g.tiposDeMacroLiberados.length > 0 && liberada(indice)
      && (item?.situacao === "editavel" || item?.situacao === "preservada"),
    pergunta, criando,
    responder: () => {
      if (!pergunta || cedo()) return;
      switch (pergunta.motivo) {
        case "descartar": return descartar(pergunta.destino);
        case "copia": return void copiarEGravar(pergunta.operacao);
        case "limpar": return livre ? executar({ tipo: "limpar", indice }) : undefined;
        default: return livre ? executar({ tipo: "gravar", indice, macro, ciente: pergunta.motivo === "risco" }) : undefined;
      }
    },
    desistir: () => criando || setPergunta(null),
    ocupada: emVoo !== null, emVoo, progresso, enviou,
    /** Ao sair do módulo. O rascunho e o que já foi pedido seguem. */
    sair: () => {
      if (capturando) parar();
      setPasso(null);
      if (!criando) setPergunta(null);
      setNota(null);
    },
  };
}

export type ControleMacros = ReturnType<typeof useControleMacros>;
