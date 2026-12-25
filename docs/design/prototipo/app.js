// Protótipo. Nada aqui fala com o teclado: as respostas são simuladas segundo docs/contratos/F07.md.
const $ = (s, r = document) => r.querySelector(s);
const $$ = (s, r = document) => [...r.querySelectorAll(s)];
const q = new URLSearchParams(location.search);

const FUNCOES = [
  ...Object.entries({ A: 4, B: 5, C: 6, D: 7, E: 8, F: 9, G: 10, H: 11, I: 12, J: 13, K: 14, L: 15, M: 16, N: 17, O: 18, P: 19, Q: 20, R: 21, S: 22, T: 23, U: 24, V: 25, W: 26, X: 27, Y: 28, Z: 29, 1: 30, 2: 31, 3: 32, 4: 33, 5: 34, 6: 35, 7: 36, 8: 37, 9: 38, 0: 39 })
    .sort((a, b) => a[1] - b[1]).map(([n, c]) => ({ g: "Letras e números", n, v: `0000${c.toString(16).padStart(2, "0")}00` })),
  ...[["Esc", 41], ["Tab", 43], ["Caps Lock", 57, "Caps"], ["Enter", 40], ["Backspace", 42, "Backsp"], ["Espaço", 44, "Esp"], ["Print Screen", 70, "Print"], ["Scroll Lock", 71, "Scroll"], ["Pause", 72], ["Insert", 73, "Ins"], ["Home", 74], ["Page Up", 75, "PgUp"], ["Delete", 76, "Del"], ["End", 77], ["Page Down", 78, "PgDn"], ["Seta acima", 82, "↑"], ["Seta abaixo", 81, "↓"], ["Seta esquerda", 80, "←"], ["Seta direita", 79, "→"], ["Ctrl esquerdo", 224, "Ctrl"], ["Shift esquerdo", 225, "Shift"], ["Alt esquerdo", 226, "Alt"], ["Win esquerdo", 227, "Win"]]
    .map(([n, c, k]) => ({ g: "Edição e navegação", n, k, v: `0000${c.toString(16).padStart(2, "0")}00` })),
  ...[["Tocar ou pausar", "0300cd00", "Tocar"], ["Faixa anterior", "0300b600", "Anter."], ["Próxima faixa", "0300b500", "Próx."], ["Parar", "0300b700"], ["Mudo", "0300e200"], ["Volume menos", "0300ea00", "Vol −"], ["Volume mais", "0300e900", "Vol +"], ["Abrir o player", "03008301", "Player"]].map(([n, v, k]) => ({ g: "Mídia", n, v, k })),
  ...[["Calculadora", "03009201", "Cal"], ["E-mail", "03008a01"], ["Este computador", "03009401", "PC"], ["Busca", "03002102"], ["Página inicial", "03002302", "Início"], ["Bloquear a tela", "0000e30f", "Bloq."], ["Mostrar a área de trabalho", "0000e307", "Mesa"], ["Explorador", "0000e308", "Expl."], ["Copiar", "0000e006"], ["Colar", "0000e019"], ["Suspender", "02008200", "Susp."], ["Desligar", "02008100", "Desl."]].map(([n, v, k]) => ({ g: "Sistema", n, v, k })),
  ...[["Botão esquerdo", "0100f000", "Esq."], ["Botão direito", "0100f100", "Dir."], ["Botão do meio", "0100f200", "Meio"], ["Voltar", "0100f300"], ["Avançar", "0100f400", "Avanç."]].map(([n, v, k]) => ({ g: "Mouse", n, v, k })),
];
const GRUPOS = [...new Set(FUNCOES.map((f) => f.g))];

// Valores de docs/dados/captura-2026-12-22.txt: 87 01 02 04 07 / 88 04 03 04 07 / 84 00 / 91 120 120 900 600.
const disp = {
  luz: {
    principal: { modo: 1, opcao: null, brilho: 4, velocidade: 2, cor: { tipo: "arcoIris" } },
    lateral: { modo: 4, opcao: null, brilho: 4, velocidade: 3, cor: { tipo: "arcoIris" } },
  },
  perfil: 1, perfilConfirmado: false, mapas: { 1: {}, 2: {}, 3: {}, 4: {} },
};
const original = { luz: {}, perfil: null };
const anterior = {};          // um nível por alvo: principal, lateral, perfil, teclas
let lateralAcesa = structuredClone(disp.luz.lateral);
const ui = {
  estado: q.get("estado") ?? "cabo", modulo: q.get("modulo") ?? "luz", alvo: q.get("alvo") ?? "principal",
  tecla: 3, grupo: "Edição e navegação", busca: "", previa: null, comparando: false, desfecho: "confere",
  nota: null, ocupado: false,
};
document.documentElement.dataset.tema = q.get("tema") ?? (matchMedia("(prefers-color-scheme: light)").matches ? "claro" : "escuro");

const ESTADOS = {
  cabo: ["5087 V3", "Cabo USB, firmware 1.09"],
  receptor: ["5087 V3", "Receptor 2,4 GHz, bateria 64%"],
  procurando: ["Procurando o teclado", "Verificando as portas USB"],
  semTeclado: ["Nenhum teclado conectado", "Ligue o teclado e ele aparece aqui sozinho"],
  receptorSemTeclado: ["O teclado não responde", "O receptor está ligado, mas não encontra o teclado"],
  erro: ["Falha ao falar com o teclado", "Acesso negado na porta USB"],
  appParou: ["O app parou de ler o teclado", "Feche e abra o Akko Native"],
};
const conectado = () => ui.estado === "cabo" || ui.estado === "receptor";
const editavel = () => ui.estado === "cabo";
const catalogo = (alvo) => CATALOGO[alvo];
const efeitoDe = (alvo, modo) => catalogo(alvo).efeitos.find((e) => e.modo === modo);
const igual = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const mapa = () => disp.mapas[disp.perfil];
const teclaDe = (i) => TECLAS.find((t) => t.i === i);
const nomeValor = (v, t) => (v === "00000000" ? "Nada" : v === t.v ? nomeTecla(t.n) : FUNCOES.find((f) => f.v === v)?.n ?? v);

/* Gravação simulada: uma por vez; do que chega no meio, só o último segue. */
let fila = null;
function gravar(alvo, descricao, aplicar) {
  if (!editavel()) return;
  if (ui.ocupado) { fila = [alvo, descricao, aplicar]; return; }
  const copia = () => structuredClone(alvo === "perfil" ? disp.perfil : alvo === "teclas" ? disp.mapas : disp.luz[alvo]);
  const antes = copia();
  aplicar();
  const mudou = !igual(antes, copia());
  if (!mudou) { ui.previa = null; return desenhar(); }
  ui.ocupado = true; ui.nota = { t: "Gravando no teclado" }; ui.previa = null;
  desenhar();
  setTimeout(() => {
    ui.ocupado = false;
    const voltar = () => { if (alvo === "perfil") disp.perfil = antes; else if (alvo === "teclas") disp.mapas = antes; else disp.luz[alvo] = antes; };
    if (ui.desfecho === "confere") {
      anterior[alvo] = antes;
      if (alvo === "perfil") { disp.perfilConfirmado = true; original.perfil ??= antes; delete anterior.principal; delete anterior.lateral; }
      else if (alvo !== "teclas") original.luz[alvo] ??= antes;
      ui.nota = { t: descricao };
    } else {
      voltar();
      ui.nota = { falha: true, t: {
        naoConferiu: "O teclado ficou com outro valor. O desenho mostra o que ele tem agora.",
        semResposta: "O teclado não respondeu. Nada mudou nele. Tente de novo.",
        mudouNoTeclado: "A luz mudou pelo próprio teclado. O app não desfez, para manter essa mudança.",
        incerto: "O cabo saiu durante a gravação. Religue para o app conferir o que ficou.",
      }[ui.desfecho] };
    }
    desenhar();
    if (fila) { const f = fila; fila = null; gravar(...f); }
  }, 320);
}
let espera;
const depois = (f) => { clearTimeout(espera); espera = setTimeout(f, 400); };

function mudarLuz(alvo, mudanca) {
  const l = disp.luz[alvo], nova = { ...l, ...mudanca };
  if ("modo" in mudanca) {
    if (alvo === "lateral" && l.modo !== 0) lateralAcesa = structuredClone(l);
    if (alvo === "lateral" && l.modo === 0 && mudanca.modo !== 0) Object.assign(nova, { ...lateralAcesa, modo: mudanca.modo });
    const e = efeitoDe(alvo, mudanca.modo);
    nova.opcao = e.opcoes[0] ? { ...e.opcoes[0] } : null;
  }
  return nova;
}
function descrever(alvo, m) {
  const quem = alvo === "principal" ? "Luz das teclas" : "Luz lateral";
  if ("modo" in m) return `${quem}: ${efeitoDe(alvo, m.modo).nome}`;
  if ("brilho" in m) return `${quem}: brilho ${m.brilho}`;
  if ("velocidade" in m) return `${quem}: velocidade ${m.velocidade}`;
  if ("opcao" in m) return `${quem}: ${m.opcao.nome}`;
  return `${quem}: ${m.cor.tipo === "arcoIris" ? "arco-íris" : `cor ${m.cor.hex}`}`;
}
const gravarLuz = (m) => { const a = ui.alvo; gravar(a, `${descrever(a, m)}. Gravado e conferido.`, () => (disp.luz[a] = mudarLuz(a, m))); };
const verLuz = (m) => { ui.previa = m && { alvo: ui.alvo, luz: mudarLuz(ui.alvo, m) }; sujo = true; };

/* Telas */
const era = (t) => `<span class="era">era ${t}</span>`;
const off = () => (editavel() ? "" : " disabled");

function telaLuz() {
  const a = ui.alvo, l = ui.previa?.alvo === a ? ui.previa.luz : disp.luz[a], c = catalogo(a), e = efeitoDe(a, l.modo), o = original.luz[a];
  const pct = (v, m) => `${(v / m) * 100}%`;
  const apagada = l.modo === 0;
  const corViva = l.cor.tipo === "fixa" ? l.cor.hex : null;
  const trilha = corViva ? `linear-gradient(90deg,#1b1b1b,${corViva})` : "linear-gradient(90deg,#1b1b1b,#a33,#ca2 35%,#3c5 55%,#2bd 75%,#64f)";
  const vazio = (n, t) => `<div class="linha"><span>${n}</span><span class="vazio">${t}</span></div>`;
  return `<div class="luz">
    <section>
      <div class="alvos" role="radiogroup" aria-label="Qual luz mudar">
        ${[["principal", "Luz das teclas"], ["lateral", "Luz lateral"]].map(([k, n]) => `<button id="alvo-${k}" role="radio" aria-checked="${k === a}" data-alvo="${k}">${n}</button>`).join("")}
      </div>
      <div class="efeitos" role="radiogroup" aria-label="Efeito">
        ${c.efeitos.map((f) => `<button id="ef-${f.modo}" role="radio" aria-checked="${f.modo === l.modo}" data-modo="${f.modo}"${off()}>${f.nome}</button>`).join("")}
      </div>
    </section>
    <section class="ajustes" aria-label="Ajustes do efeito ${e.nome}">
      ${o && o.modo !== l.modo ? `<div class="linha"><span>Efeito</span><span>${e.nome}</span>${era(efeitoDe(a, o.modo).nome)}</div>` : ""}
      ${apagada ? vazio("Cor", "Escolha um efeito para acender a luz lateral.") : `
      ${e.cor ? `<div class="linha"><span id="r-cor">Cor</span><div class="cores" role="radiogroup" aria-labelledby="r-cor">
        <button id="cor-arco" class="arco" role="radio" aria-label="Arco-íris" title="Arco-íris" aria-checked="${!corViva}" data-cor=""${off()}></button>
        ${CORES.map((h, i) => `<button id="cor-${i}" role="radio" style="--c:${h}" aria-label="${["Vermelho", "Verde", "Azul", "Laranja", "Roxo", "Amarelo", "Branco"][i]}" title="${["Vermelho", "Verde", "Azul", "Laranja", "Roxo", "Amarelo", "Branco"][i]}" aria-checked="${corViva === h}" data-cor="${h}"${off()}></button>`).join("")}
        <label class="${corViva && !CORES.includes(corViva) ? "sim" : ""}">Outra<input id="cor-livre" type="color" aria-label="Outra cor" value="${corViva ?? "#e2b35c"}"${off()}></label></div></div>` : vazio("Cor", "Este efeito percorre as cores sozinho.")}
      <div class="linha"><label for="brilho">Brilho</label><input id="brilho" type="range" min="0" max="4" value="${l.brilho}" style="--trilha:${trilha}" aria-valuetext="${l.brilho} de 4"${off()}>
        ${o && o.brilho !== l.brilho && o.modo ? `<span>${l.brilho} ${era(o.brilho)}</span>` : `<span class="valor">${l.brilho} de 4</span>`}</div>
      ${e.velocidade ? `<div class="linha"><label for="velocidade">Velocidade</label><input id="velocidade" type="range" min="0" max="${c.velocidadeMax}" value="${l.velocidade}" style="--p:${pct(l.velocidade, c.velocidadeMax)}" aria-valuetext="${l.velocidade} de ${c.velocidadeMax}"${off()}><span class="valor">${l.velocidade} de ${c.velocidadeMax}</span></div>` : vazio("Velocidade", "Este efeito não se move.")}
      ${e.opcoes.length ? `<div class="linha"><span id="r-dir">Direção</span><div class="opcoes" role="radiogroup" aria-labelledby="r-dir">${e.opcoes.map((p) => `<button id="op-${p.codigo}" role="radio" aria-checked="${p.codigo === l.opcao?.codigo}" data-opcao="${p.codigo}"${off()}>${p.nome[0].toUpperCase() + p.nome.slice(1)}</button>`).join("")}</div></div>` : ""}`}
    </section></div>`;
}

function telaTeclas() {
  const t = teclaDe(ui.tecla), v = mapa()[t.i] ?? t.v, fn = t.n === "Fn", b = ui.busca.trim().toLowerCase();
  const lista = FUNCOES.filter((f) => (b ? f.n.toLowerCase().includes(b) : f.g === ui.grupo));
  const frase = fn ? "Não pode mudar: sem a Fn o teclado perde os atalhos de luz, perfil e conexão."
    : v === "00000000" ? "Não faz nada no perfil " + disp.perfil + "." : v === t.v ? "Faz o que está escrito nela." : `Agora faz ${nomeValor(v, t)} no perfil ${disp.perfil}.`;
  return `<div class="teclas">
    <section class="tecla-atual"><h2>${nomeTecla(t.n)}</h2><p>${frase}</p>
      ${fn ? "" : `<div class="acoes">
        <button class="botao" id="restaurar"${v === t.v || !editavel() ? " disabled" : ""}>Restaurar tecla</button>
        <button class="botao" id="desativar"${v === "00000000" || !editavel() ? " disabled" : ""}>Desativar</button></div>`}
    </section>
    <section class="funcoes" aria-label="Função da tecla">
      <div class="busca"><input id="busca" type="search" placeholder="Buscar tecla ou função" aria-label="Buscar tecla ou função" value="${ui.busca}">
        <div class="grupos">${GRUPOS.map((g, i) => `<button id="g-${i}" data-grupo="${g}" aria-pressed="${!b && g === ui.grupo}">${g}</button>`).join("")}</div></div>
      <div class="efeitos" role="radiogroup" aria-label="Funções">
        ${lista.map((f) => `<button id="f-${f.v}" role="radio" aria-checked="${f.v === v}" data-funcao="${f.v}"${fn ? " disabled" : off()}>${f.n}</button>`).join("") || `<p>Nada com “${ui.busca}”. Tente “volume” ou “seta”.</p>`}
      </div>
    </section></div>`;
}

function telaTeclado() {
  const resumo = (a) => { const l = disp.luz[a], e = efeitoDe(a, l.modo); return l.modo === 0 ? "Desligada" : `${e.nome}, ${l.cor.tipo === "arcoIris" ? "arco-íris" : l.cor.hex}, brilho ${l.brilho} de 4`; };
  const n = Object.keys(mapa()).length;
  return `<div class="geral">
    <section><h3>Luz das teclas</h3><p>${resumo("principal")}</p><button class="ir" id="ir-p" data-ir="principal">Mudar a luz das teclas</button></section>
    <section><h3>Luz lateral</h3><p>${resumo("lateral")}</p><button class="ir" id="ir-l" data-ir="lateral">Mudar a luz lateral</button></section>
    <section><h3>Teclas do perfil ${disp.perfil}</h3><p>${n ? `${n} ${n > 1 ? "teclas mudadas" : "tecla mudada"}` : "Todas como vieram de fábrica"}</p><button class="ir" id="ir-t" data-ir="teclas">Mudar uma tecla</button></section>
    <section><h3>Tempo até dormir</h3><table><tr><td></td><th scope="col">Leve</th><th scope="col">Profundo</th></tr>
      <tr><th scope="row">2,4 GHz</th><td>2 min</td><td>10 min</td></tr><tr><th scope="row">Bluetooth</th><td>2 min</td><td>15 min</td></tr></table></section></div>`;
}

const ajuda = (...blocos) => `<div class="ajuda">${blocos.map(([t, p, x = ""]) => `<section><h3>${t}</h3><p>${p}</p>${x}</section>`).join("")}</div>`;
const TENTAR = `<button class="botao" id="tentar">Tentar de novo</button>`;
const TELAS_SEM = {
  procurando: () => "",
  semTeclado: () => ajuda(["Com o cabo", "Ligue o USB no teclado e no computador. É pelo cabo que o app consegue mudar a luz e as teclas."],
    ["Sem fio", "Ligue o receptor 2,4 GHz no computador e aperte Fn+Y, as duas teclas claras no desenho."],
    ["Por Bluetooth", "O teclado funciona, mas o app ainda não consegue ler nem mudar nada."]),
  receptorSemTeclado: () => ajuda(["Acorde o teclado", "Aperte qualquer tecla. Ele dorme sozinho depois de 2 minutos parado."],
    ["Volte para 2,4 GHz", "Aperte Fn+Y, as duas teclas claras no desenho."],
    ["Confira a carga", "A última bateria informada foi 42%. Se acabou, ligue o cabo USB.", TENTAR]),
  erro: () => ajuda(["Feche outros programas", "O IOT Manager e o site da Akko usam a mesma porta. Feche os dois."],
    ["Religue o cabo", "Tire o cabo USB, espere dois segundos e ligue de novo."],
    ["O app continua tentando", "A próxima tentativa é em 10 segundos.", TENTAR]),
  appParou: () => ajuda(["O teclado continua funcionando", "Só o Akko Native parou. O que já foi gravado está no teclado."]),
};

/* Desenho */
let sujo = true;
function legendas() {
  const cmp = ui.comparando;
  for (const g of $$(".tecla")) {
    const t = teclaDe(+g.dataset.i), v = cmp ? t.v : mapa()[t.i] ?? t.v, mudou = v !== t.v && conectado();
    const f = FUNCOES.find((x) => x.v === v);
    $("text", g).textContent = !mudou ? LEGENDA[t.n] ?? t.n : v === "00000000" ? "—" : f.k ?? f.n;
    g.classList.toggle("mudada", mudou);
    g.classList.toggle("escolhida", ui.modulo === "teclas" && conectado() && t.i === ui.tecla);
    g.classList.toggle("chama", ["semTeclado", "receptorSemTeclado"].includes(ui.estado) && (t.n === "Fn" || t.n === "Y"));
    const ativo = ui.modulo === "teclas" && conectado();
    g.tabIndex = ativo && t.i === ui.tecla ? 0 : -1;
    g.setAttribute("aria-label", nomeTecla(t.n) + (mudou ? `, faz ${nomeValor(v, t)}` : ""));
    g.setAttribute("aria-hidden", !ativo);
    g.setAttribute("aria-pressed", ativo && t.i === ui.tecla);
  }
  $("svg").classList.toggle("escolher", ui.modulo === "teclas" && conectado());
  $("svg").classList.toggle("apagado", !conectado());
  $("svg").classList.toggle("sem-luz", ui.modulo === "teclas");
}
const calmo = matchMedia("(prefers-reduced-motion: reduce)");
let ultimo = 0;
function quadro(agora) {
  requestAnimationFrame(quadro);
  if (agora - ultimo < 33) return;
  if (calmo.matches && !sujo) return;
  ultimo = agora; sujo = false;
  toques = toques.filter((t) => performance.now() - t.t < 1400);
  const t = calmo.matches ? 1.3 : agora / 1000, on = conectado() && ui.modulo !== "teclas"; // em Teclas a luz sai de cena
  const atual = (a) => (ui.comparando && original.luz[a]) || (ui.previa?.alvo === a && ui.previa.luz) || disp.luz[a];
  const p = atual("principal"), l = atual("lateral");
  for (const r of brilhos) {
    const k = r.k;
    r.el.style.fill = r.re.style.fill = on ? pintar(p, efeito(p.modo, p.opcao?.codigo ?? 0, ritmo(p, t), k.x + k.w / 2, k.y, k.i), PLACA) : "rgb(120,120,118)";
  }
  for (const s of barras) s.el.style.fill = on && l.modo ? pintar(l, efeitoLateral(l.modo, ritmo(l, t), s.y), BARRA) : "rgb(58,58,57)";
}

function desenhar() {
  const foco = document.activeElement?.id;
  const [t, f] = ESTADOS[ui.estado];
  $("#titulo").textContent = t; $("#frase").textContent = f;
  const on = conectado();
  $("#modulos").innerHTML = [["teclado", "Teclado"], ["luz", "Luz"], ["teclas", "Teclas"]].map(([k, n], i) => `<button id="m-${k}" data-modulo="${k}" title="Ctrl+${i + 1}"${k === ui.modulo ? ' aria-current="page"' : ""}>${n}</button>`).join("");
  $("#modulos").style.visibility = on ? "" : "hidden";
  $("#perfis").innerHTML = on ? `<span id="r-perfil"${disp.perfilConfirmado ? "" : ' title="O teclado respondeu zero, que pode ser o perfil 1 ou uma resposta vazia."'}>${disp.perfilConfirmado ? "Perfil" : "Perfil, a confirmar"}</span><div role="radiogroup" aria-labelledby="r-perfil">${[1, 2, 3, 4].map((n) => `<button id="p-${n}" role="radio" aria-checked="${n === disp.perfil}" data-perfil="${n}" title="Alt+${n}"${off()}>${n}</button>`).join("")}</div>` : "";
  const rolagem = $(".funcoes .efeitos")?.scrollTop;
  $("#painel").innerHTML = on ? { luz: telaLuz, teclas: telaTeclas, teclado: telaTeclado }[ui.modulo]() : TELAS_SEM[ui.estado]();
  if (rolagem) { const e = $(".funcoes .efeitos"); if (e) e.scrollTop = rolagem; }
  rodape(); legendas(); setas(); sujo = true;
  if (foco && document.activeElement?.id !== foco) document.getElementById(foco)?.focus({ preventScroll: true });
}
const alvoAtual = () => (ui.modulo === "teclas" ? "teclas" : ui.modulo === "luz" ? ui.alvo : null);
function rodape() {
  const g = $("#gravacao"), a = alvoAtual();
  const base = ui.estado === "receptor" ? "Para mudar a luz, as teclas ou o perfil, ligue o cabo USB." : ui.estado === "cabo" ? "O desenho mostra o que está no teclado. Lido às 19:33." : "";
  g.textContent = !conectado() ? "" : ui.comparando ? "Assim estava antes de você mudar. O teclado não foi alterado." : ui.nota?.t ?? base;
  g.className = ui.nota?.falha && !ui.comparando && conectado() ? "falha" : "";
  const temOrig = a === "teclas" ? Object.keys(mapa()).length > 0 : a && original.luz[a] && !igual(original.luz[a], disp.luz[a]);
  $("#voltas").innerHTML = !editavel() || !a ? "" : [
    temOrig && `<button class="botao" id="comparar">Segure para comparar</button><button class="botao" id="original">Voltar ao original</button>`,
    a in anterior && `<button class="botao" id="desfazer" title="Ctrl+Z">Desfazer</button>`].filter(Boolean).join("");
}
function desfazer() {
  const a = alvoAtual(); if (!a || !(a in anterior)) return;
  const v = anterior[a];
  gravar(a, "Desfeito. Gravado e conferido.", () => { if (a === "teclas") disp.mapas = v; else disp.luz[a] = v; });
}
function voltarOriginal() {
  const a = alvoAtual();
  if (a === "teclas") gravar(a, `Teclas do perfil ${disp.perfil} de volta ao original. Gravado e conferido.`, () => (disp.mapas = { ...disp.mapas, [disp.perfil]: {} }));
  else gravar(a, "Luz de volta ao original. Gravado e conferido.", () => (disp.luz[a] = structuredClone(original.luz[a])));
}
function gravarTecla(v) {
  const t = teclaDe(ui.tecla);
  gravar("teclas", `${nomeTecla(t.n)}: ${v === t.v ? "restaurada" : v === "00000000" ? "desativada" : nomeValor(v, t)}. Gravado e conferido.`, () => {
    const m = { ...mapa() }; if (v === t.v) delete m[t.i]; else m[t.i] = v; disp.mapas = { ...disp.mapas, [disp.perfil]: m };
  });
}
function abrir(m) { ui.modulo = m; ui.previa = null; ui.nota = null; desenhar(); }
function escolherTecla(i, focar) {
  ui.tecla = i; ui.nota = null; desenhar();
  if (focar) $(`.tecla[data-i="${i}"]`).focus();
}

/* Um Tab por grupo; setas andam dentro dele. */
function setas() {
  for (const g of $$('[role="radiogroup"]')) {
    const rs = $$('[role="radio"]:not(:disabled)', g), a = rs.find((r) => r.getAttribute("aria-checked") === "true") ?? rs[0];
    rs.forEach((r) => (r.tabIndex = r === a ? 0 : -1));
  }
}
const mudancaDe = (b) => (b.dataset.modo ? { modo: +b.dataset.modo } : b.dataset.opcao ? { opcao: efeitoDe(ui.alvo, disp.luz[ui.alvo].modo).opcoes.find((o) => o.codigo === +b.dataset.opcao) } : "cor" in b.dataset ? { cor: b.dataset.cor ? { tipo: "fixa", hex: b.dataset.cor } : { tipo: "arcoIris" } } : null);

document.addEventListener("click", (ev) => {
  const b = ev.target.closest("button, .tecla, .faixa-lateral"); if (!b || b.disabled || b.closest("#bancada")) return;
  const d = b.dataset;
  if (b.matches(".faixa-lateral")) { if (conectado()) { ui.alvo = "lateral"; abrir("luz"); } }
  else if (b.matches(".tecla")) { if (!conectado()) return; if (ui.modulo === "teclas") escolherTecla(+d.i, true); else if (ui.modulo === "luz") { ui.alvo = "principal"; desenhar(); } }
  else if (d.modulo) abrir(d.modulo);
  else if (d.alvo) { ui.alvo = d.alvo; ui.previa = null; ui.nota = null; desenhar(); }
  else if (d.perfil) gravar("perfil", `Perfil ${d.perfil} ativo. As teclas podem ter outra função nele.`, () => (disp.perfil = +d.perfil));
  else if (d.grupo) { ui.grupo = d.grupo; ui.busca = ""; desenhar(); }
  else if (d.funcao) gravarTecla(d.funcao);
  else if (d.ir) { if (d.ir !== "teclas") ui.alvo = d.ir; abrir(d.ir === "teclas" ? "teclas" : "luz"); }
  else if (b.id === "restaurar") gravarTecla(teclaDe(ui.tecla).v);
  else if (b.id === "desativar") gravarTecla("00000000");
  else if (b.id === "desfazer") desfazer();
  else if (b.id === "original") voltarOriginal();
  else if (b.id === "tentar") { ui.estado = "cabo"; bancada(); desenhar(); }
  else { const m = mudancaDe(b); if (m) { clearTimeout(espera); gravarLuz(m); } }
});
// Passar o mouse num efeito mostra a prévia no desenho; o teclado só muda no clique.
document.addEventListener("pointerover", (ev) => {
  const b = ev.target.closest("[data-modo]");
  if (b && !b.disabled && ev.pointerType === "mouse") verLuz({ modo: +b.dataset.modo });
  else if (ui.previa && !ev.target.closest("input") && !ui.ocupado) verLuz(null);
});
let porTecla = false;
document.addEventListener("input", (ev) => {
  const e = ev.target;
  if (e.id === "busca") { ui.busca = e.value; const p = e.selectionStart; desenhar(); $("#busca").setSelectionRange(p, p); return; }
  if (e.id === "brilho" || e.id === "velocidade") {
    const m = { [e.id]: +e.value }; verLuz(m);
    e.style.setProperty("--p", `${(e.value / e.max) * 100}%`); e.setAttribute("aria-valuetext", `${e.value} de ${e.max}`);
    e.nextElementSibling.textContent = `${e.value} de ${e.max}`;
    if (porTecla) depois(() => gravarLuz(m));
  }
  if (e.id === "cor-livre") verLuz({ cor: { tipo: "fixa", hex: e.value.toUpperCase() } });
});
document.addEventListener("change", (ev) => {
  const e = ev.target;
  if (e.closest("#bancada")) return;
  if ((e.id === "brilho" || e.id === "velocidade") && !porTecla) gravarLuz({ [e.id]: +e.value });
  if (e.id === "cor-livre") gravarLuz({ cor: { tipo: "fixa", hex: e.value.toUpperCase() } });
});
document.addEventListener("pointerdown", (ev) => { porTecla = false; if (ev.target.id === "comparar") comparar(true); });
for (const n of ["pointerup", "pointercancel", "blur"]) window.addEventListener(n, () => comparar(false));
function comparar(sim) { if (ui.comparando === sim) return; ui.comparando = sim; legendas(); const g = $("#gravacao"); const b = $("#voltas").innerHTML; rodape(); if (sim) $("#voltas").innerHTML = b, $("#comparar")?.focus(); sujo = true; }

const CODIGOS = { Escape: "Esc", Backquote: "`", Minus: "-", Equal: "=", BracketLeft: "[", BracketRight: "]", Backslash: "\\", Semicolon: ";", Quote: "'", Comma: ",", Period: ".", Slash: "/", ShiftLeft: "LShift", ShiftRight: "RShift", ControlLeft: "LCtrl", ControlRight: "RCtrl", AltLeft: "LAlt", AltRight: "RAlt", ArrowUp: "Up", ArrowDown: "Down", ArrowLeft: "Left", ArrowRight: "Right", Delete: "Del", Insert: "Ins", PageUp: "PgUp", PageDown: "PgDn" };
document.addEventListener("keydown", (ev) => {
  porTecla = true;
  const nome = CODIGOS[ev.code] ?? ev.code.replace(/^(Key|Digit)/, ""), k = TECLAS.find((t) => t.n === nome);
  if (k && !ev.repeat) toques.push({ x: k.x + k.w / 2, y: k.y, t: performance.now() });
  const el = document.activeElement;
  if (el?.id === "comparar" && [" ", "Enter"].includes(ev.key)) { ev.preventDefault(); return comparar(true); }
  if (conectado() && ev.ctrlKey && "123".includes(ev.key)) { ev.preventDefault(); return abrir(["teclado", "luz", "teclas"][ev.key - 1]); }
  if (ev.altKey && "1234".includes(ev.key) && editavel()) { ev.preventDefault(); return $(`#p-${ev.key}`).click(); }
  if (ev.ctrlKey && ev.key.toLowerCase() === "z" && el?.id !== "busca") { ev.preventDefault(); return desfazer(); }
  if (ev.ctrlKey && ev.key.toLowerCase() === "f" && conectado()) { ev.preventDefault(); if (ui.modulo !== "teclas") abrir("teclas"); return $("#busca").focus(); }
  const dir = { ArrowRight: [1, 0], ArrowLeft: [-1, 0], ArrowDown: [0, 1], ArrowUp: [0, -1] }[ev.key];
  if (el?.matches?.(".tecla")) {
    if (["Enter", " "].includes(ev.key)) { ev.preventDefault(); return $("#busca").focus(); }
    if (!dir) return; ev.preventDefault();
    const a = teclaDe(+el.dataset.i), cx = a.x + a.w / 2;
    const alvo = TECLAS.filter((t) => t !== a && (dir[0] ? fileira(t.y) === fileira(a.y) && (t.x - a.x) * dir[0] > 0 : (fileira(t.y) - fileira(a.y)) * dir[1] > 0))
      .sort((p, r) => { const d = (t) => (dir[0] ? Math.abs(t.x - a.x) : Math.abs(fileira(t.y) - fileira(a.y)) * 100 + Math.abs(t.x + t.w / 2 - cx)); return d(p) - d(r); })[0];
    return alvo && escolherTecla(alvo.i, true);
  }
  if (el?.matches?.('[role="radio"]') && dir) {
    ev.preventDefault();
    const rs = $$('[role="radio"]:not(:disabled)', el.closest('[role="radiogroup"]')), i = rs.indexOf(el);
    let passo = dir[0] || dir[1];
    if (dir[1] && el.closest(".efeitos")) passo = dir[1] * rs.filter((r) => r.offsetTop === rs[0].offsetTop).length;
    const n = rs[i + passo]; if (!n) return;
    rs.forEach((r) => (r.tabIndex = r === n ? 0 : -1)); n.focus();
    if (n.dataset.alvo) return n.click();
    // Luz: prévia já, gravação 400 ms depois da última seta. Tecla e perfil: só com Enter ou Espaço.
    const m = mudancaDe(n); if (m) { verLuz(m); depois(() => gravarLuz(m)); }
  }
});
document.addEventListener("keyup", (ev) => { if ([" ", "Enter"].includes(ev.key)) comparar(false); });

/* Bancada: fora do aplicativo. Some com ?limpo. */
function bancada() {
  const s = (id, nome, ops, v) => `<label>${nome} <select id="${id}">${Object.entries(ops).map(([k, n]) => `<option value="${k}"${k === v ? " selected" : ""}>${n}</option>`).join("")}</select></label>`;
  $("#bancada").innerHTML = `<b>Protótipo</b>` + s("b-estado", "Conexão", { cabo: "Cabo", receptor: "Receptor", procurando: "Procurando", semTeclado: "Sem teclado", receptorSemTeclado: "Receptor sem resposta", erro: "Erro na porta", appParou: "App parou" }, ui.estado)
    + s("b-desfecho", "Próxima gravação", { confere: "Confere", naoConferiu: "Não confere", semResposta: "Sem resposta", incerto: "Cabo sai no meio", mudouNoTeclado: "Mudou por Fn (ao desfazer)" }, ui.desfecho)
    + s("b-tema", "Tema", { escuro: "Escuro", claro: "Claro" }, document.documentElement.dataset.tema);
}
$("#bancada").addEventListener("change", (ev) => {
  if (ev.target.id === "b-estado") { ui.estado = ev.target.value; ui.nota = null; }
  if (ev.target.id === "b-desfecho") ui.desfecho = ev.target.value;
  if (ev.target.id === "b-tema") document.documentElement.dataset.tema = ev.target.value;
  desenhar();
});
if (q.has("limpo")) $("#bancada").remove();
else { bancada(); document.documentElement.style.setProperty("--bancada", "34px"); }

montarTeclado($("#teclado"));
const brilhos = $$(".brilho").map((el) => ({ el, re: $(`.reflexo[data-i="${el.dataset.i}"]`), k: teclaDe(+el.dataset.i) }));
const barras = $$(".seg").map((el) => ({ el, y: el.dataset.y / 11 }));
desenhar();
requestAnimationFrame(quadro);
