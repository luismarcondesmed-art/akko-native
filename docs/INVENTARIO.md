# Inventário de funções: Akko 5087 V3

Teclado confirmado por leitura no cabo: **ID 3095** (`0x0C17`), `yc3123_akko_5087v2_3m_1k`, `3151:5002`, firmware `0x0109`, mecânico, receptor `3151:5006`. Detalhes dos comandos em [PROTOCOLO.md](PROTOCOLO.md).

**Origens**: [S] código do site; [R] leitura real; [M] manual; [G] repositório de referência (outro teclado); [I] inferência.

**Dependência**: "local" = o app faz sozinho; "IOT" = hoje depende do IOT Manager, o app terá de substituir; "servidor" = depende da Akko.

## Funções

O status compara com o app. Atualizado em 2026-12-24, na versão 0.3.0. Prioridade 1 vem primeiro.

### Etapa 1: conexão e leitura (sem risco de alterar)

| ID | Função | Prior. | Comandos | No site | No IOT Manager | Depende de | Status |
|---|---|---|---|---|---|---|---|
| F01 | Conectar por cabo e detectar plugar/desplugar | 1 | feature report | sim [S] | sim | local | feito |
| F02 | Identificar modelo e versões | 1 | `8F`, `80` | sim [S][R] | — | local | feito |
| F03 | Ler todas as configurações (painel) | 1 | `84 86 87 88 89 91` | sim [S][R] | — | local | feito |
| F04 | Conectar pelo receptor 2,4 GHz | 1 | `F7 F6 FC` | sim [S] | sim | local | feito |
| F05 | Bateria e estado on-line | 1 | `F7` | sim [S][R] | sim | local | feito |
| F06 | Acompanhar mudanças feitas no teclado (Fn) | 2 | eventos id 5 | sim [S] | — | local | feito pelo cabo; pelo receptor o teclado não manda aviso |

### Etapa 2: ajustes simples e reversíveis

| ID | Função | Prior. | Comandos | No site | No IOT Manager | Depende de | Status |
|---|---|---|---|---|---|---|---|
| F07 | Luz principal: 23 efeitos, brilho, velocidade, cor, direção | 2 | `87` / `07` | sim [S] | — | local | feito, cabo e receptor |
| F08 | Luz lateral: 6 modos | 2 | `88` / `08` | sim [S] | — | local | feito, cabo e receptor |
| F09 | Perfil ativo (4) | 2 | `84` / `04` | sim [S] | — | local | feito, cabo e receptor |
| F10 | Tempos de sono (2,4G e Bluetooth) | 3 | `91` / `11` | sim, menos 2,4G profundo [S] | — | local | feito, cabo e receptor |
| F11 | Trocar WASD com setas | 3 | `89` / `09` | não: o botão só aparece para 13 outros IDs [S]; no teclado, Fn+W | — | local | fora: já existe em Fn+W |

### Etapa 3: teclas e macros

| ID | Função | Prior. | Comandos | No site | No IOT Manager | Depende de | Status |
|---|---|---|---|---|---|---|---|
| F12 | Remapear tecla por perfil | 3 | `8A` / `0A` | sim [S] | — | local | feito, cabo e receptor |
| F13 | Desativar tecla e restaurar uma tecla | 3 | `0A` | sim [S] | — | local | feito, cabo e receptor |
| F14 | Combinações (até 3 teclas) | 3 | `0A` | sim [S] | — | local | feito, cabo e receptor |
| F15 | Funções de mídia, sistema e mouse | 3 | `0A` | sim [S] | — | local | feito, cabo e receptor |
| F16 | Camadas Fn (2 Windows + 2 Mac) | 4 | `90` / `10` | sim [S] | — | local | falta |
| F17 | Criar, gravar e editar macros. Pendente: movimento do mouse (só é lido e preservado; a unidade do atraso não é conhecida) | 4 | `8B` / `0B` | sim [S] | — | local | pronto no código; falta o teste no teclado |
| F18 | Atribuir macro (n vezes, liga/desliga, segurando) | 4 | `0A` | sim [S] | — | local | pronto no código; falta o teste no teclado |

### Etapa 4: iluminação avançada

| ID | Função | Prior. | Comandos | No site | No IOT Manager | Depende de | Status |
|---|---|---|---|---|---|---|---|
| F19 | Cor por tecla (5 padrões): pincel, borracha, cor aleatória, desfazer | 4 | `8C` / `0C` | sim [S] | — | local | feito na 0.7.0; no aparelho, só pelo receptor. Cor aleatória na 0.9.0 |
| F20 | Animação por quadros e importação de GIF | 5 | `12` | sim [S] | — | local | falta |
| F21 | Luz no ritmo da música | 5 | `07` modo 22 + `0D` | sim [S] | sim (`rhythm_service`) | IOT | falta |
| F22 | Luz acompanha a tela | 5 | `07` modo 21 + `0E` | sim [S] | sim (`screen_capture_service`) | IOT | falta |
| F23 | Cor por tecla ao vivo | 6 | `0F` | só no app Akko, cabo, se `8F[11]==1` [S] | — | local | falta |

### Etapa 5: dados, conta e aplicativo

| ID | Função | Prior. | Comandos | No site | No IOT Manager | Depende de | Status |
|---|---|---|---|---|---|---|---|
| F24 | Salvar as teclas de uma camada no PC, renomear, gravar de volta. O site **não** exporta nem importa arquivo; a cópia completa em arquivo é função nossa | 3 | — | parcial [S] | guarda o banco local | local | cópia feita (cabo); falta restaurar |
| F25 | Restaurar padrão de fábrica | 5 | `01` | sim [S] | — | local | falta |
| F26 | Teste de teclas | 4 | — | sim (`/keyboard-testing`) [S] | — | local | sempre ligado sobre o desenho desde a 0.6.0 |
| F27 | Idiomas (site: 14 + automático) | 4 | — | sim [S] | — | local | falta |
| F28 | Guia de atalhos Fn e pareamento | 3 | — | não | — | local | atalhos feitos na 0.7.0; falta o passo a passo do pareamento |
| F29 | Iniciar com o Windows, bandeja, atualizar o app | 4 | — | parcial [S] | sim (autostart) | local | falta |
| F30 | Conta: cadastro, login, senha | 7 | — | sim [S] | — | **servidor** | falta |
| F31 | Comunidade: baixar/compartilhar luzes, animações, macros, configurações; curtir | 7 | — | sim [S] | — | **servidor** | falta |
| F32 | Verificar versão nova de firmware | 6 | `8F` | sim [S] | — | **servidor** | falta |

### Etapa 6: incertas ou de risco

| ID | Função | Prior. | Comandos | No site | No IOT Manager | Depende de | Status |
|---|---|---|---|---|---|---|---|
| F33 | Conectar por Bluetooth | 6 | prefixo `55` | sim [S] | — | local | falta |
| F34 | Detectar sistema automaticamente | 6 | `97` / `17` | comando existe; tela não localizada [S] | — | local | falta |
| F35 | Debounce | 6 | `86` / `06` | **oculta** para o 3095 [S] | — | local | feito na 0.4.0; testado pelo receptor |
| F36 | Taxa de resposta | 6 | `83` / `03` | **oculta** para o 3095 [S] | — | local | fora: o receptor já está no máximo do USB, 1000 Hz |
| F37 | Teclas avançadas não magnéticas (MT, SnapKey) | 6 | `0A` | **desativada** para o 3095 (sem `isYC3123`) [S] | — | local | falta |
| F38 | Atualizar firmware | **última** | `7F BA` | sim, só cabo [S] | — | **servidor**. **Pode inutilizar o teclado** | falta |
| F39 | Modo de resgate do firmware | **última** | bootloader | sim [S] | — | **servidor**. **Alto risco** | falta |

### Não se aplica

| ID | Função | Motivo |
|---|---|---|
| F40 | Magnéticas (curso, RT, DKS, TGL, zona morta, calibração, tipo de switch) | teclado mecânico |
| F41 | Tela OLED/TFT, relógio, informações do sistema | sem tela |

**Contagem**: 41 linhas; 39 aplicáveis ou possíveis, 2 não se aplicam. Das 39, 3 estão ocultas/desativadas no site para este ID (F35–F37), 5 dependem do servidor da Akko (F30–F32, F38, F39) e 2 do IOT Manager (F21, F22).

## Ordem de desenvolvimento sugerida

1. F01 → F02 → F03 (cabo)
2. F04 → F05 → F06 (receptor e eventos)
3. F07 → F08 → F09 (primeiras gravações; fáceis de desfazer)
4. F24: cópia de segurança **antes** de mexer nas teclas
5. F11 → F10 → F12 → F13 → F14 → F15 → F28
6. F16 → F17 → F18 → F19 → F26 → F27 → F29
7. F20 → F21 → F22 → F25
8. F23, F32–F37, depois F30 e F31
9. F38 e F39 só com autorização explícita do usuário

## Regras de segurança para todas as gravações

- Conferir `ID == 3095` antes de cada sessão de escrita.
- Ler, alterar só o campo desejado, gravar, reler e comparar.
- Esperar o evento `0F 00` (ou 100 ms) antes do próximo comando.
- Limitar: perfil 0–3, camada Fn 0–1, página 0–9, macro 0–15, padrão de cor 0–4.
- Não usar o receptor para as primeiras gravações de teclas.

## Atalhos e pareamento

**Não achei manual oficial do 5087 V3 mecânico**: a página de downloads da Akko lista só o V3 HE, o V5, o B V2 e o S. A tabela vem da matriz de fábrica do 3095 [S], conferida com o [manual do 5087 B V2](https://file.akkogear.com/5087B_V2.pdf) [M]. A página do notice-facile.com sobre o 5087 V3 cita Fn+Q/W/E e Fn+Esc, o que contradiz a matriz: não usei.

| Atalho | Função | Origem |
|---|---|---|
| Fn+E / R / T | Bluetooth 1/2/3; segurar 3 s pareia (azul rápido) | [S][M] |
| Fn+Y | 2,4 GHz; segurar 3 s pareia (verde rápido), com o receptor plugado | [S][M] |
| Fn+U | cabo | [S][M] |
| Fn+Espaço | bateria nas teclas 1–0 (vermelho < 30%) | [S][M] |
| Fn+LWin | trava Win | [S][M] |
| Fn+W | troca WASD/setas | [S][M] |
| Fn+RCtrl (3 s) | RCtrl vira Menu | [S][M] |
| LWin+RWin (5 s) | restaura fábrica | [M] |
| Fn+L | liga/desliga luz | [S][M] |
| Fn+↑/↓, −/=, ←/→ | brilho, velocidade, direção | [S][M] |
| Fn+\\ | cor da luz principal | [S][M] |
| Fn+Ins, Home, PgUp, Del, End, PgDn | grupos de efeitos | [S][M] |
| Fn+LCtrl, Z, X, LAlt | lateral: modo, brilho, velocidade, cor | [S][M] |
| Fn+F1–F8 | computador, e-mail, busca, página inicial, player, tocar/pausar, anterior, próxima | [S][M] |
| Fn+M, `,`, `.` | mudo, volume −, volume + | [S][M] |
| Fn+F9–F12 | perfis 1–4 | [I] |

A trava Win **não tem comando** no protocolo deste modelo: o app só pode mostrar o estado, por evento. A chave traseira do B V2 (Windows/desligado/Mac) pode existir no V3; conferir.

## O que o site oferece por serviço

- **IOT Manager** (gRPC-Web local) [S]: lista e acesso HID, trava de dispositivo, música, tela, informações do sistema, banco local, autostart. O app substitui tudo. Os dois não devem acessar o teclado ao mesmo tempo.
- **Servidor** (`*.rongyuan.tech`) [S]: login, comunidade, versões e arquivos de firmware. API não documentada, de terceiros. Não foi chamada.

## Dados gerados

- `dados/dispositivo-3095.json`: recursos, faixas e efeitos.
- `dados/matriz-3095.json`: matriz padrão, camada Fn e desenho das teclas (87 mais a "Cal"). As posições x/y são nossas, ajustadas pela foto do produto.
- `dados/codigos-teclas.json`: usages HID e funções.

A matriz do repositório de referência foi comparada com a do site: **nenhuma divergência** nas 128 posições. A lida do teclado também é idêntica; já a camada Fn tem 5 diferenças (PROTOCOLO, seção 7). O nome lá está errado ("5087B V2 HE"); vale o do site, "5087 V3".

## Dúvidas que só o teclado resolve

1. O fluxo com `F6 0A` elimina o erro 31? E o `F7` a cada 2 s, que derruba o receptor com o cabo ligado (PROTOCOLO 3.2), também derruba sem ele? Testar **sem o cabo**, com bateria carregada.
2. `F7[3]` é off-line ou carregando? Testar: desligado sem cabo; ligado sem cabo; cabo só de energia.
3. A bateria do `F7` acompanha a do Fn+Espaço?
4. `80`, `84` e `89` devolvem valor ou só eco? Mudar o perfil (Fn+F10) e a troca WASD (Fn+W) e reler.
5. Taxa real: `83` indica 4000 Hz, mas o receptor é USB full speed com intervalo de 1 ms: 1000 Hz no máximo [R]. A do cabo não foi medida.
6. `06` grava o debounce: 3 e 1 aceitos e conferidos [T, 2026-12-24]. Falta medir se o atraso muda.
7. Resolvido: `88`, `97`, `85`, `8A`, `90`, `8C` e `8F` lidos em 2026-12-22 (PROTOCOLO, seção 4). `85` e `97` podem ser só eco. `8F[9..11]` = 0.
8. ~~Tecla de calculadora (índice 78)~~ **Resolvida**: o usuário confirmou a tecla "Cal" no teclado dele. São 88 teclas.
9. O que faz Fn+RAlt (`0A0B0000`)?
10. Fn+F9–F12 trocam mesmo de perfil? A luz muda junto (por perfil) ou é global?
11. `0D`, `0E`, `0F` e `12` funcionam neste firmware? Quantos quadros cabem?
12. `8B` lê as macros 1 em diante corretamente?
13. Brilho 0 apaga a luz principal?
14. `07`, `08` e `04` geram `0F 01`/`0F 00` (gravação na memória)?
