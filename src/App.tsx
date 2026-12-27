import { lazy, Suspense, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { isTauri } from "@tauri-apps/api/core";
import { Abas, MODULOS, idDaAba, type Modulo } from "./Abas";
import { Sobre } from "./Sobre";
import { MesaCopias } from "./copias/MesaCopias";
import { textoAndamento } from "./copias/textos";
import { useCopias } from "./copias/useCopias";
import { COMPARANDO, DEMORANDO, DEMORANDO_PELO_RECEPTOR, GRAVANDO, TROCANDO, motivoSoLeitura, type Nota } from "./gravacao";
import { LegendasFn, MesaFn } from "./fn/AtalhosFn";
import { MesaLuz } from "./luz/MesaLuz";
import { PinturaTeclas } from "./luz/PinturaTeclas";
import { Voltas } from "./luz/Voltas";
import { CAMPO } from "./luz/mudanca";
import { POR_TECLA, useControleCores } from "./luz/useControleCores";
import { useControleLuz } from "./luz/useControleLuz";
import { AcoesDaMacro, MesaMacros } from "./macros/MesaMacros";
import { nomeMacro } from "./macros/textos";
import { useControleMacros } from "./macros/useControleMacros";
import { PERFIS, SeletorPerfil } from "./perfil/SeletorPerfil";
import { useControleResposta } from "./resposta/useControleResposta";
import { useControleSono } from "./sono/useControleSono";
import { useTrocaDePerfil } from "./perfil/useTrocaDePerfil";
import { Ajuda } from "./teclado/Ajuda";
import { DesenhoTeclado } from "./teclado/DesenhoTeclado";
import { MesaTeclado } from "./teclado/MesaTeclado";
import { APP_PAROU, mensagem, textoRodape } from "./teclado/textos";
import type { AlvoLuz } from "./teclado/tipos";
import { useDepoisDe, useMostrado } from "./teclado/useMostrado";
import { useTeclado } from "./teclado/useTeclado";
import { EscolhaTeclas } from "./teclas/EscolhaTeclas";
import { MesaTeclas } from "./teclas/MesaTeclas";
import { TECLAS, nomeFuncao } from "./teclas/funcoes";
import { useControleTeclas } from "./teclas/useControleTeclas";
import { AoVivo } from "./teste/AoVivo";
import { TeclasApertadas } from "./teste/TeclasApertadas";
import { mapaDe } from "./teste/sinais";
import { BotaoAtualizar } from "./atualizacao/BotaoAtualizar";
import { useAtualizacao } from "./atualizacao/useAtualizacao";

const PainelSimulado =
  import.meta.env.DEV && !isTauri() ? lazy(() => import("./teclado/PainelSimulado")) : null;

/** Bem acima do que uma gravação conferida leva, com todas as repetições. Menos a de uma macro: ali, tirar o cabo é que estraga. */
const DEMORA = 10_000;
/** Pelo rádio, os piores casos previstos em F40.md passam de 30 s. */
const DEMORA_PELO_RECEPTOR = 60_000;

/** O teste ao vivo precisa saber o que cada tecla faz, qualquer que seja o módulo. */
const LER_JUNTO = true;
/** Quanto fica no rodapé a explicação de uma tecla. */
const RECADO = 4_000;

const focarAba = (m: Modulo) => document.getElementById(idDaAba(m))?.focus();

export default function App() {
  const { estado: atual, falhaDoApp, reler, catalogo, fonte } = useTeclado();
  const estado = useMostrado(atual);
  const lendo = useDepoisDe(300, atual.lendo);
  const [pedido, setModulo] = useState<Modulo>("teclado");
  const modulos = MODULOS.filter((m) => (m.id === "macros" ? estado.gravacao.macrosLiberadas.length > 0 : m.id !== "teclas" || estado.gravacao.liberadas.includes("tecla")));
  const modulo = modulos.some((m) => m.id === pedido) ? pedido : "teclado";
  /** O resultado da última gravação, até a próxima ação. */
  const [nota, setNota] = useState<Nota | null>(null);
  const trocandoPerfil = useRef(false);
  const luz = useControleLuz(estado, catalogo, fonte, setNota, trocandoPerfil);
  const cores = useControleCores(estado, estado.configuracao?.luzPrincipal ?? null, fonte, setNota, trocandoPerfil);
  /** Os atalhos da tecla Fn, também no lugar do resumo. */
  const [vendoFn, setVendoFn] = useState(false);
  const botaoFn = useRef<HTMLButtonElement>(null);
  /** As cópias ocupam a mesa do módulo Teclado, com ou sem teclado ligado. */
  const [vendoCopias, setVendoCopias] = useState(false);
  const botaoCopias = useRef<HTMLButtonElement>(null);
  const copias = useCopias(fonte, atual.copia, setNota);
  const teclas = useControleTeclas(estado, fonte, modulo === "teclas", setNota, trocandoPerfil, copias, LER_JUNTO);
  const busca = useRef<HTMLInputElement>(null);
  const sono = useControleSono(estado, fonte, setNota, trocandoPerfil);
  const resposta = useControleResposta(estado, fonte, setNota, trocandoPerfil);
  /** Na Luz, o mesmo entre as cores das teclas e o resto. */
  const ultimaLuz = useRef<"luz" | "cores">("luz");
  useEffect(() => {
    if (cores.ocupada) ultimaLuz.current = "cores";
  }, [cores.ocupada]);
  useEffect(() => {
    if (luz.algumaOcupada) ultimaLuz.current = "luz";
  }, [luz.algumaOcupada]);
  const nasCores = luz.alvo === "principal" && luz.luz?.modo === POR_TECLA && cores.padrao !== null;
  const desfazerLuz = () => {
    const dasCores = nasCores && cores.podeDesfazer && (cores.temPassos || ultimaLuz.current === "cores" || !luz.podeDesfazer);
    if (dasCores) cores.desfazer();
    else luz.desfazer();
  };
  /** O ajuste do módulo Teclado gravado por último é o que Ctrl+Z desfaz. */
  const ultimoAjuste = useRef<"sono" | "resposta">("sono");
  useEffect(() => {
    if (sono.ocupada) ultimoAjuste.current = "sono";
  }, [sono.ocupada]);
  useEffect(() => {
    if (resposta.ocupada) ultimoAjuste.current = "resposta";
  }, [resposta.ocupada]);
  const desfazerAjuste = () => {
    if (resposta.pendente) return resposta.desfazer();
    if (Object.keys(sono.rascunho).length) return sono.desfazer();
    const daResposta = resposta.podeDesfazer && (ultimoAjuste.current === "resposta" || !sono.podeDesfazer);
    if (daResposta) resposta.desfazer();
    else sono.desfazer();
  };
  const sairDosAjustes = () => {
    sono.sair();
    resposta.sair();
  };
  const leitura = useMemo(
    () => ({
      mapa: mapaDe(teclas.lidas?.valores ?? null),
      lido: teclas.lidas !== null,
      lendo: !teclas.soLeitura && teclas.perfil !== null && teclas.lendo,
      // Com as teclas lidas e sem esta opção, não se sabe se W e as setas estão trocados: podem estar.
      trocaWasd: estado.configuracao?.opcoes?.trocaWasd ?? teclas.lidas !== null,
    }),
    [teclas.lidas, teclas.soLeitura, teclas.perfil, teclas.lendo, estado.configuracao],
  );
  const macros = useControleMacros(
    estado, fonte, modulo === "macros", setNota, trocandoPerfil, copias, leitura,
    modulo === "teclas" && teclas.grupo === "macros" && teclas.comMacros,
  );
  const gravando = luz.algumaOcupada || cores.ocupada || teclas.ocupada || sono.ocupada || resposta.ocupada || macros.ocupada;
  const perfil = useTrocaDePerfil(atual, fonte, gravando, setNota);
  useEffect(() => {
    trocandoPerfil.current = perfil.trocando;
  }, [perfil.trocando]);
  const [recado, setRecado] = useState<{ texto: string } | null>(null);
  const avisarTecla = useCallback((texto: string) => setRecado({ texto }), []);
  useEffect(() => {
    if (!recado) return;
    const t = setTimeout(() => setRecado(null), RECADO);
    return () => clearTimeout(t);
  }, [recado]);
  const atualizacao = useAtualizacao(gravando || perfil.trocando || copias.operacao !== null);
  const [itemPedido, setItemPedido] = useState<string | null>(null);
  const comTeclas = copias.comparacao?.resultado.itens.filter((i) => i.posicoes.some((p) => TECLAS.has(p.indice)));
  const contornado = comTeclas?.find((i) => i.item === itemPedido) ?? comTeclas?.[0] ?? null;
  const marcadas = useMemo(() => contornado?.posicoes.map((p) => p.indice).filter((i) => TECLAS.has(i)), [contornado]);
  const peloReceptor = estado.conexao.tipo === "receptor";
  const demorando = useDepoisDe(peloReceptor ? DEMORA_PELO_RECEPTOR : DEMORA, !macros.ocupada && ((perfil.trocando && !teclas.ocupada) || gravando), teclas.emVoo);

  const m = falhaDoApp ? APP_PAROU : mensagem(estado);
  const c = falhaDoApp ? null : estado.configuracao;
  const ocupado = atual.lendo || atual.conexao.tipo === "identificando" || atual.conexao.tipo === "procurando";
  const naLuz = c !== null && modulo === "luz";
  const nasTeclas = c !== null && modulo === "teclas";
  const nasMacros = c !== null && modulo === "macros";
  const noResumo = !naLuz && !nasTeclas && !nasMacros;
  /** As teclas do desenho só se escolhem quando dá para saber o que fazem. */
  const escolhendo = nasTeclas && !teclas.soLeitura && !teclas.falhaAoLer && teclas.perfil !== null;
  const lendoTeclas = useDepoisDe(300, escolhendo && teclas.lendo);
  const naFn = noResumo && c !== null && vendoFn && !vendoCopias;
  const resumoLivre = noResumo && !vendoCopias && !naFn;
  const nasCopias = vendoCopias && !falhaDoApp;
  /** Com uma cópia aberta, o desenho é o dela. */
  const guardada = nasCopias ? copias.aberta?.valores ?? null : null;
  /** A luz que o desenho mostra, e as cores dela se for a das cores por tecla. */
  const noDesenho = guardada ? guardada.luzPrincipal : nasTeclas || nasMacros || naFn ? null : c && luz.desenho.principal;
  const pintadas = !guardada && noDesenho?.modo === POR_TECLA && noDesenho.opcao?.codigo === (cores.padrao ?? 0) - 1 ? cores.valores : null;
  const podeMudar = (a: AlvoLuz) => motivoSoLeitura(estado.gravacao, a) === null;

  const abrir = (novo: Modulo) => {
    setVendoCopias(false);
    setVendoFn(false);
    if (novo === modulo) return;
    luz.sair();
    if (naLuz) cores.sair();
    // Ao voltar, a pergunta e os contornos que surgiram com outro módulo aberto estão lá.
    if (modulo === "teclas") teclas.sair();
    if (modulo === "macros") macros.sair();
    sairDosAjustes();
    setModulo(novo);
  };
  const irParaLuz = (a: AlvoLuz) => {
    luz.abrirAlvo(a);
    if (naLuz) return;
    abrir("luz");
    focarAba("luz");
  };

  const abrirCopias = () => {
    abrir("teclado");
    setNota(null);
    // Depois de limpar o rodapé: um tempo digitado que não serve precisa avisar.
    sairDosAjustes();
    setVendoCopias(true);
    void copias.listar();
  };
  const fecharCopias = () => {
    flushSync(() => setVendoCopias(false));
    botaoCopias.current?.focus();
  };

  const abrirFn = () => {
    setNota(null);
    sairDosAjustes();
    setVendoFn(true);
  };
  const fecharFn = () => {
    flushSync(() => setVendoFn(false));
    botaoFn.current?.focus();
  };

  const trocarPerfil = (numero: number) => {
    // Primeiro, porque limpa o rodapé, e um tempo digitado que não serve precisa avisar.
    perfil.trocar(numero);
    // O que as setas deixaram pendente é do perfil de agora: a troca espera por ele.
    luz.sair();
    teclas.sair();
    sairDosAjustes();
  };

  /** F18: nada é atribuído sozinho. A pessoa escolhe a tecla e grava. */
  const usarMacro = () => {
    abrir("teclas");
    teclas.abrirGrupo("macros");
    setNota({ texto: `Escolha a tecla no desenho e depois a ${nomeMacro(macros.indice)} na lista.` });
    focarAba("teclas");
  };

  const irParaBusca = () => {
    flushSync(() => {
      abrir("teclas");
      teclas.desistir();
    });
    busca.current?.focus();
    busca.current?.select();
  };

  const aoTeclar = (e: KeyboardEvent) => {
    if (e.shiftKey || !c || document.querySelector("dialog[open]")) return;
    const numero = Number(e.key);
    // Alt com o teclado numérico digita caracteres pelo código.
    if (e.altKey && !e.ctrlKey && !e.code.startsWith("Numpad") && PERFIS.includes(numero)) {
      e.preventDefault();
      if (!e.repeat) trocarPerfil(numero);
    }
    if (!e.ctrlKey || e.altKey) return;
    const novo = modulos[numero - 1];
    if (novo) {
      e.preventDefault();
      abrir(novo.id);
      focarAba(novo.id);
    } else if (e.key.toLowerCase() === "z" && naLuz) {
      e.preventDefault();
      if (!e.repeat) desfazerLuz();
    } else if (e.key.toLowerCase() === "z" && noResumo && !nasCopias) {
      e.preventDefault();
      if (!e.repeat) desfazerAjuste();
    } else if (e.key.toLowerCase() === "z" && nasTeclas && document.activeElement !== busca.current) {
      e.preventDefault();
      if (!e.repeat) teclas.desfazer();
    } else if (e.key.toLowerCase() === "z" && nasMacros && !(document.activeElement instanceof HTMLInputElement)) {
      e.preventDefault();
      if (!e.repeat) macros.desfazerRascunho();
    } else if (e.key.toLowerCase() === "f" && modulos.some((m) => m.id === "teclas")) {
      e.preventDefault();
      irParaBusca();
    }
  };
  const atalhos = useRef(aoTeclar);
  useEffect(() => {
    atalhos.current = aoTeclar;
  });
  useEffect(() => {
    const ouvir = (e: KeyboardEvent) => atalhos.current(e);
    window.addEventListener("keydown", ouvir);
    return () => window.removeEventListener("keydown", ouvir);
  }, []);

  const fazendo = luz.comparando || teclas.comparando ? COMPARANDO : macros.emVoo ? `Gravando a ${nomeMacro(macros.emVoo.indice)}. Não tire o cabo.` : perfil.trocando ? TROCANDO : gravando ? GRAVANDO : null;
  const relido = nota?.ateReler && (estado.lidoEm ?? 0) > nota.ateReler;
  const outroPerfil = nota?.noPerfil && nota.noPerfil !== c?.perfil?.numero;
  const notaVale = relido || outroPerfil ? null : nota;
  // Sem teclado na tela, só uma falha de gravação ainda interessa.
  const aviso: Nota | null = demorando ? { texto: peloReceptor ? DEMORANDO_PELO_RECEPTOR : DEMORANDO, falha: true } : c || nasCopias
    ? (fazendo ? { texto: fazendo } : notaVale ?? (copias.operacao && { texto: textoAndamento(copias.operacao) }))
    : notaVale?.falha ? notaVale : null;
  const soLeitura = naLuz ? luz.soLeitura : nasTeclas ? teclas.soLeitura : nasMacros ? macros.soLeitura : perfil.soLeitura;
  const motivo = c && !nasCopias && !aviso && !lendo && (!noResumo || !c.falhas.length) ? soLeitura : null;
  // De quem são as luzes está escrito no topo da cópia aberta.
  const daCopia = guardada && marcadas ? "As teclas contornadas estão diferentes da cópia." : null;
  const frase = aviso?.texto ?? (nasCopias && guardada ? null : motivo ?? (lendoTeclas ? `Lendo as teclas do perfil ${teclas.perfil}` : nasMacros && !lendo ? "As macros valem para os 4 perfis." : naFn ? "Segure Fn e aperte a tecla. Estes são os atalhos de fábrica." : textoRodape(estado, lendo)));
  // O resultado da última gravação cede a vez à tecla recém-apertada; uma falha ou algo em curso, não.
  const explicando = recado && (!aviso || (!aviso.falha && aviso === notaVale));
  const rodape = falhaDoApp ? null : explicando ? recado.texto : [frase, daCopia].filter(Boolean).join(" ") || (guardada && "O desenho mostra as luzes da cópia, não as do teclado.");

  return (
    <div className="app">
      <header>
        <div role="status">
          <h1>{m.titulo}</h1>
          <p>{m.frase}</p>
        </div>
        {c && <Abas modulos={modulos} aberto={modulo} abrir={abrir} />}
        {c && <SeletorPerfil ativo={c.perfil?.numero ?? null} desativado={perfil.soLeitura !== null} trocar={trocarPerfil} />}
      </header>

      <DesenhoTeclado
        luz={noDesenho}
        cores={pintadas}
        lateral={guardada ? guardada.luzLateral : nasTeclas || nasMacros || naFn ? null : c && luz.desenho.lateral}
        ligado={c !== null || guardada !== null}
        daCopia={guardada !== null}
        destaque={nasCopias ? undefined : m.destaque}
        marcadas={guardada ? marcadas : escolhendo ? teclas.contornadas : undefined}
        aoVivo={!(nasMacros && macros.capturando) && <AoVivo leitura={leitura} avisar={avisarTecla} />}
        escolha={nasMacros && macros.capturando ? (
          <TeclasApertadas embaixo={macros.captura.embaixo} mapa={leitura.mapa} />
        ) : escolhendo && !nasCopias && (
          <EscolhaTeclas valores={teclas.desenho} escolhida={teclas.escolhida} escolher={teclas.escolher} aoConfirmar={irParaBusca} />
        ) || (naFn ? <LegendasFn /> : naLuz && !nasCopias && nasCores && pintadas && !cores.soLeitura && <PinturaTeclas controle={cores} />)}
        // As teclas só escolhem dentro da Luz; a barra lateral leva até ela.
        aoClicar={c && !nasCopias && !nasTeclas && !nasMacros && !naFn ? (a) => (naLuz || a === "lateral") && irParaLuz(a) : undefined}
      />

      <main>
        {nasCopias ? (
          <div id="mesa" role={c ? "tabpanel" : undefined} aria-labelledby={c ? idDaAba(modulo) : undefined}>
            <MesaCopias
              controle={copias} peloCabo={estado.conexao.tipo === "cabo"}
              noDesenho={contornado?.item ?? null} mostrarNoDesenho={setItemPedido}
            />
          </div>
        ) : c ? (
          <div id="mesa" role="tabpanel" aria-labelledby={idDaAba(modulo)}>
            {naLuz ? (
              <MesaLuz controle={luz} cores={cores} falha={c.falhas.find((f) => f.item === CAMPO[luz.alvo])?.motivo} />
            ) : nasTeclas ? (
              <MesaTeclas controle={teclas} busca={busca} copias={copias} macros={macros} />
            ) : nasMacros ? (
              <MesaMacros controle={macros} copias={copias} />
            ) : naFn ? (
              <MesaFn />
            ) : (
              <MesaTeclado
                estado={estado} configuracao={c} sono={sono} resposta={resposta} irParaLuz={irParaLuz}
                podeMudar={{ principal: podeMudar("principal"), lateral: podeMudar("lateral") }}
              />
            )}
          </div>
        ) : m.ajuda && <Ajuda blocos={m.ajuda} nota={m.nota} detalhe={falhaDoApp} />}
      </main>

      <footer>
        <p role="status" className={aviso?.falha ? "falha" : motivo && !explicando ? "motivo" : undefined}>{rodape}</p>
        <div className="acoes">
          {nasCopias && <button type="button" className="botao" onClick={fecharCopias}>Fechar cópias</button>}
          {naFn && <button type="button" className="botao" onClick={fecharFn}>Fechar atalhos</button>}
          {resumoLivre && <BotaoAtualizar atualizacao={atualizacao} />}
          {resumoLivre && c && <button ref={botaoFn} type="button" className="texto" onClick={abrirFn}>Atalhos da tecla Fn</button>}
          {resumoLivre && !falhaDoApp && (
            <button ref={botaoCopias} type="button" className="texto" onClick={abrirCopias}>Cópias de segurança</button>
          )}
          {nasTeclas && !teclas.soLeitura && (
            <Voltas controle={teclas} dicaOriginal={teclas.original ? `Como era antes do app: ${nomeFuncao(teclas.original)}` : undefined} />
          )}
          {nasMacros && !nasCopias && !macros.soLeitura && <AcoesDaMacro controle={macros} usar={usarMacro} />}
          {naLuz ? <Voltas controle={{ ...luz, podeDesfazer: luz.podeDesfazer || (nasCores && cores.podeDesfazer), desfazer: desfazerLuz, ocupado: luz.ocupado || cores.ocupada }} /> : resumoLivre && <Sobre atualizacao={atualizacao} />}
          {!falhaDoApp && (resumoLivre || (naLuz && c.falhas.length > 0)) && (
            // aria-disabled em vez de disabled: o botão não perde o foco enquanto lê.
            <button
              type="button" className="botao" aria-disabled={ocupado}
              onClick={() => {
                if (ocupado) return;
                setNota(null);
                void reler();
              }}
            >
              {c ? "Ler de novo" : "Tentar de novo"}
            </button>
          )}
        </div>
      </footer>
      {PainelSimulado && <Suspense><PainelSimulado /></Suspense>}
    </div>
  );
}
