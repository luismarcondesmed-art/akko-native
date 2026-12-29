# Protocolo do Akko 5087 V3 (ID 3095)

Referência para implementar o app. Só vale para o ID **3095** (`0x0C17`, `yc3123_akko_5087v2_3m_1k`). Há outros "5087 V3" no site (3130 e 3265) com hardware diferente: confira o ID antes de gravar qualquer coisa.

**Origem das afirmações**
- **[S]** código de web.akkogear.com, lido em 2026-12-22 (arquivos entre crases).
- **[R]** leitura real neste teclado, feita pelo coordenador.
- **[M]** manual do 5087 B V2 (ver "Atalhos").
- **[G]** repositório de referência monsgeek (GPL-3, só fatos). O firmware analisado lá é de **outro** teclado (AT32F405, ID 2949).
- **[I]** inferência nossa. Trate como hipótese.

## 1. Dispositivo e classe

| Item | Valor | Origem |
|---|---|---|
| USB por cabo | `3151:5002`, bcdDevice `0x0109` | [R] |
| Receptor 2,4 GHz | `3151:5006` | [R] |
| Canal de configuração | usage page `0xFFFF`, usage `0x02`, interface 2; feature report de 65 bytes (id 0 + 64) | [R][S] |
| Eventos | usage page `0xFFFF`, usage `0x01`; report id 5 | [R][S] |
| Tipo | mecânico, 4 perfis, 2 camadas Fn para Windows e 2 para Mac | [S] |

Cadeia de classes que o site instancia para o 3095 [S]:

`r5` (`4127feb6.js`) → YC3123 (`bf44d5f6.js`) → teclado comum (`8b4d8711.js`)

- `r5` só define matrizes padrão e cores (arco-íris = 7, cor fixa = 8).
- A classe YC3123 só muda a detecção de bootloader e a gravação de firmware. **Todos os comandos vêm da classe comum.**
- A família YC500 (`yc3121`) usa **outros opcodes**. Não misture.

**`isYC3123`**: o 3095 não tem essa flag; o 3130 tem. Ela não escolhe a classe nem muda comandos. Há só 3 usos no código, todos de interface: ela libera a aba "Teclas avançadas" (MT, SnapKey etc.) e ajusta a limpeza dessas teclas. Para o 3095 o site deixa a aba desativada [S].

Os índices abaixo **não contam** o report id.

## 2. Quadro e checksum

Quadro de 64 bytes, completado com zeros.

- **Bit7** (padrão): `q[7] = 255 - (soma de q[0..=6] & 255)`
- **Bit8** (só `07` e `08`): `q[8] = 255 - (soma de q[0..=7] & 255)`
- **Nenhum**: `F7`, `F6`, `FC`, `FE` (comandos do receptor) e blocos de firmware [S]

A resposta repete o comando em `r[0]`. Exceções: `8A`, `8B`, `8C` e `90` devolvem 64 bytes de dados puros, sem eco [S].

> **Cuidado com o eco.** As respostas reais de `80`, `84` e `89` são idênticas ao pedido. "Valor zero" e "comando não tratado" ficam iguais. **`84` resolvido em 2026-12-23 [R]:** depois de Fn+F10, respondeu `84 01 00 00 00 00 00 7B`; zero é o perfil 1. O `7B` é o checksum do pedido, não o da resposta, como em `86`. `80` e `89` seguem em aberto.

> **Teste sem mudar nada** [I, não feito]: em `86`, a resposta traz o valor em `[1]` e mantém em `[7]` o checksum do pedido, como se o firmware escrevesse sobre o pedido. Então enviar `84 02 00 00 00 00 00 79` deve voltar com `[1] = 0` se houver valor, e com `02` se for eco. O site nunca envia essa forma, e o coordenador decidiu não usá-la.

## 3. Transporte

### 3.1 Cabo [S]
1. Esperar 10 ms; enviar feature report.
2. Esperar 10 ms; ler feature report.
3. Depois de um SET, esperar 100 ms.

Um comando por vez, com trava única para todo o app.

### 3.2 Receptor [S]
Classe única para todo receptor, inclusive o `5006`: **não há fluxo antigo separado**.

**Status `F7`**: esperar 10 ms → enviar `F7` → 10 ms → ler.

| Byte | Significado no site | Observação |
|---|---|---|
| 0 | 1 = resposta do teclado pronta para ler | |
| 1 | bateria do teclado, % | |
| 2 | bateria do mouse, % | |
| 3 | 0 = teclado **on-line** no rádio; 1 = off-line | [G] chama de "carregando" |
| 4 | 0 = mouse on-line | |
| 5 | 1 = pode enviar | |
| 6 | 1 teclado, 2 mouse, 3 ambos | |
| 7, 8 | modo bootloader do rádio (ambos 1) | |

**Enviar**
1. Parar o laço de status.
2. Até 5 vezes: esperar 100 ms, ler `F7`, exigir `[5] == 1`. Se nunca ocorrer, **desistir sem enviar**.
3. Só na primeira vez, ou se o alvo mudou: esperar 10 ms e enviar `F6 0A` (seleciona o teclado; mouse é `F6 05`).
4. Esperar 10 ms, depois mais 10 ms.
5. Enviar o comando com checksum.

**Ler a resposta**
6. Esperar 10 ms.
7. Até 5 vezes: esperar 100 ms, ler `F7`, exigir `[0] == 1`. Se nunca ocorrer, falhar.
8. Esperar 10 ms, enviar `FC`, esperar 10 ms, ler 64 bytes.
9. Religar o laço de status (a cada 2 s).

**Identificar**: com `[3] == 0`, enviar `8F` até 3 vezes, 500 ms entre elas. Aceitar só se `r[0] == 0x8F`.

**Gravar (SET) pelo receptor** [S, 2026-12-24]
- Mesma sequência de "Enviar". Exige também `[6]` igual a 1 ou 3; com outro valor o site trata o teclado como indisponível. **Não** olha `[3]` antes de enviar.
- Quadro igual ao do cabo: 64 bytes, report id 0, sem prefixo. Bit8 em `07`/`08`; Bit7 em `04`, `11`, `0A` e nos GET. `F6`, `F7`, `FC` e `FE` vão sem checksum.
- **O site não busca a resposta do SET com `FC` e não confere nada.** Bloqueia o próximo comando por 100 ms; o aviso `0F 01` reinicia essa espera e o `0F 00` a encerra. [G] Pelo rádio os avisos `0F` chegam ~220 ms depois.
- `F6 0A` vale até o receptor sair do USB; depois disso, enviar de novo.
- A função de envio não repete. Para `07`, `08`, `04` e `11`, se nenhum `F7` permitiu enviar, a tela tenta de novo a cada ~1 s, sem limite. Se o Windows aceitou o envio, o site dá por gravado.
- Antes de cada mudança o site manda `FE 40` (parte de parar música/tela). [I] Dispensável no app.
- `8F` não é exigido antes de gravar: o site só o usa para identificar.
- [I] No app: esperar `0F 00` por até ~1 s, reler e comparar; não repetir sozinho.

**Leitura em páginas (`8A`, `90`, `8B`, `8C`)** [S]: o site não confere de que página é a resposta. Pede uma por vez, junta na ordem e, em `8A` e `8C`, troca a que falta por 64 zeros. Só o `8F` tem o eco conferido. [G] O receptor guarda uma única resposta, sem fila; um comando novo a apaga. [I] No app, página faltando é falha, e a cópia de segurança pede leitura dupla.

**Avisos pelo receptor** [S]: usage page `FFFF`, usage 1, interface 1 (comandos: usage 2, interface 2). Valem `0F`, `01`, `03`, `04`–`07`, `08`–`0B` e `0D`. O `88` só é tratado no Bluetooth; bateria e on-line vêm do `F7`. Falta confirmar no `5006` real.

**Teclado dormindo** [S]: `[3] = 1` bloqueia a tela com "dispositivo não conectado". Não há comando para acordar. A cada 0,5 s o site vê se ele voltou ou passa para outro dispositivo acordado.

**O que o site limita sem cabo** [S]

| Função | Pelo receptor |
|---|---|
| Luzes, perfil, sono, teclas, Fn, macros, cor por tecla gravada | liberadas, sem aviso |
| Reler toda a configuração | pede confirmação; avisa que é mais lento e recomenda o cabo |
| Atualização de firmware | não procura versão nova sem cabo |
| Imagem/GIF na tela | bloqueada, com aviso (o 3095 não tem tela) |
| Cor por tecla ao vivo (`0F`) | só cabo |
| Música | não achei bloqueio; ao parar, envia `FE 40`. [G] o formato das faixas muda pelo rádio |

`FE 40` restaura o tamanho de envio em 64; o site usa ao parar música/tela.

**Falha anterior com erro 31** [I]: o `8F` foi enviado logo após o `F7`, sem `F6 0A` e sem esperar `[5]`. A bateria em 3% também pode ter contribuído. Falta comprovar.

**Duas leituras reais do `F7`** [R]

| Situação | Bytes | Leitura |
|---|---|---|
| Sem cabo | `00 03 00 00 01 01 01` | bateria 3, on-line, pode enviar |
| Com cabo | `00 64 00 01 01 01 01` | bateria 100, `[3] = 1`, pode enviar |

`[3] = 1` com o cabo cabe nas duas interpretações (off-line no rádio / carregando). O salto de 3 para 100 não é carga real: **não mostre a bateria do receptor como confiável com o cabo ligado** [I].

**O `F7` repetido derruba o receptor com o cabo ligado** [R, 2026-12-22]

| Teste (cabo ligado, receptor plugado) | Resultado |
|---|---|
| Nenhum comando, 75 s | receptor estável |
| Só enumerar o USB, 8 vezes em 16 s | estável |
| `F7` com checksum a cada 2 s | 3 respostas, depois erro 31 por ~10 s; o receptor some e volta sozinho |
| `F7` a cada 2 s sem reenumerar | cai do mesmo jeito, após 2 respostas |
| `F7` sem checksum a cada 2 s (app) | cai em ciclo |

Depois de reiniciar, o receptor responde `00 00 00 01 01 01 00` ou `00 00 00 00 00 01 00`: bateria 0 (desconhecida) e `[6] = 0`. **`[3]` ficou 0 com o cabo ligado logo após um reinício**, então sozinho não prova que o teclado está no rádio.

Por isso o app **não envia nada ao receptor enquanto há um 5087 V3 no cabo**, mesmo que ele ainda não responda. Antes de cada envio ao receptor, o app confere na lista do Windows se o cabo apareceu e, nesse caso, abandona a leitura. Um cabo só de energia não é percebido. Sem o cabo ele segue o fluxo acima e, se o receptor cair, espera 3, 10, 30 e depois 60 s antes de tentar de novo. A queda também ocorre sem o cabo (abaixo). É outra explicação possível para o erro 31 acima [I]. Repetir o teste: `cargo run --example estabilidade_receptor -- com-checksum`.

**A queda também acontece sem o cabo** [R, 2026-12-24, receptor atrás de dois hubs em série, IOT Manager parado]

| Teste (sem cabo) | Resultado |
|---|---|
| Só abrir o canal, 13 s | estável |
| Um `F7` lido, 13 s | estável; `00 3A 00 01 01 01 01` |
| `F7` a cada 2 s | 3 respostas, erro 31 na quarta e o receptor some; ao voltar, cai já no primeiro `F7` |

O site manda o mesmo `F7`, com as mesmas pausas de 10 ms. **Com o mesmo receptor direto em uma porta do computador, não caiu** [R, 2026-12-24]: `F7` a cada 2 s, 6 de 6; `8F` pelo rádio, 3 de 3, resposta em 0,23 a 0,27 s; app aberto por 40 s, painel completo e estável. A causa está nessa ligação por hubs; não se sabe qual dos dois, nem se é energia ou sinal. Repetir: `cargo run --example queda_receptor -- abrir`, `uma` ou `repetir 2000`.

**O que derruba é o envio, não a leitura** [R, 2026-12-25, receptor no hub do monitor]: ler o feature report, 25 vezes seguidas, não derrubou. Cada envio (`F7`, `8F`) dá erro 31 ao acaso, na maioria das vezes, após ~117 ms, e o receptor cai por ~1 s, levando junto a digitação. Pausas de 10 ms a 3 s e leituras antes do envio não evitam. O mesmo hub atende um controle de Xbox, também full speed; não se testou sem ele. Repetir: `cargo run --example conversa_receptor -- 15 s w10 g w300`.

**O receptor também trava direto no computador** [R, 2026-12-27, porta 8 do computador, sem cabo, IOT Manager parado]: 18 de 18 tentativas (16 envios, 2 leituras) deram erro 31 em 4 a 6 ms, sem o receptor sair do USB (ligado desde a véspera; o computador dormiu e acordou nesse meio). Antes, no mesmo dia e na mesma porta, tudo funcionou. A causa não é conhecida; não se testou se religar o receptor resolve. Por isso, numa porta direta, o app para como no hub, mas volta a tentar quando o receptor é ligado de novo ou o app é reaberto.

**Uma queda em porta direta** [R, 2026-12-27, 17:31:49]: o receptor saiu do USB e voltou em cerca de 1 s, sem ninguém pedir nada ao app, 1 min depois de o computador acordar e enquanto um teste mandava um `F7` a cada 20 s. É a única do dia no registro `Kernel-PnP/Device Management` (evento 1010). Não foi o driver: são os da Microsoft (`input.inf`, `usb.inf`), a suspensão seletiva está desligada no receptor, e ele ficou em D0 nos 95 s observados. O envio é a causa provável [I].

**Reiniciar a porta USB destrava, e o LED do Caps Lock trava junto** [R, 2026-12-28, porta 8 do computador, app fechado]: com o receptor travado, o LED do teclado (`IOCTL_KEYBOARD_SET_INDICATORS` na interface 0) deu erro 31 em 0,5 ms em 14 de 14 envios, e o `F7` também, em 2 de 2; as teclas seguiam chegando. Dois receptores de outras marcas aceitaram o mesmo LED. Depois de `IOCTL_USB_HUB_CYCLE_PORT` na porta dele, o LED foi aceito em 2 a 4 ms e o `F7` respondeu. O LED e as configurações usam o endpoint de controle; as teclas, o de interrupção. O que causa a trava ainda não é conhecido. `IOCTL_KEYBOARD_QUERY_INDICATORS` devolve sempre 0, travado ou não: não serve para detectar.

Reiniciar a porta exige administrador. Quem faz é o serviço `AkkoNativeAjudante` (`src-tauri/ajudante`), instalado com o app: ao iniciar, ao acordar o computador e a cada 60 s, lê o feature report da interface 2; com três erros 31 seguidos, reinicia a porta. Só em porta direta e sem cabo; no máximo uma vez por minuto, e para depois de três sem melhora. O app também o avisa quando dois envios são recusados, até três vezes por hora.

Por isso o app consulta pouco: com o painel lido, um `F7` a cada 30 s (era a cada 2 s); com o teclado dormindo há mais de 1 min, a cada 15 s. Ao acordar o computador, espera 5 s. Travado em porta direta **sem sair do USB**, tenta de novo após 5 e 30 min; se saiu do USB, não tenta sozinho. As quedas e as falhas ficam em `historico-conexao.txt`, na pasta de dados do app; o que o serviço viu e fez, em `historico-ajudante.txt`, na pasta do programa. Nenhum dos dois guarda teclas nem valores.

**Uma espera a menos** [R, 2026-12-29]: se a última troca acabou bem e nada foi pedido desde então, o app olha o `F7` sem esperar os 100 ms do passo 2. A leitura do painel (8 comandos) caiu de 2,51–2,65 s para 1,81–1,95 s em 12 leituras, sem falha e com os mesmos valores. A espera do passo 7 continua.

**Diferença em relação ao site**: antes de enviar um pedido, se `[0] == 1` o app busca (`FC`) e descarta a resposta atrasada, para não confundi-la com a do novo pedido [I].

### 3.3 Bluetooth [S]
Output report com prefixo `55`; resposta por input report também com `55`; esperas de 100/200 ms. `77` = bateria/on-line, `88` = off-line, `66` = evento. Não testado.

### 3.4 Eventos [S][G]
Input report id 5. Bytes após o id:

| Bytes | Evento |
|---|---|
| `0F 01` / `0F 00` | início / fim de gravação na memória. **Não envie nada entre os dois** |
| `01 p` | perfil mudou |
| `03 x 01` | trava Win |
| `03 x 03` | troca WASD (x = 8 ligada) |
| `03 x 08` | camada Fn |
| `03 x 09` | luz ligada/desligada [G]. O site trata como economia de energia e relê `85`, não `87` |
| `04 modo`, `05 vel`, `06 brilho`, `07 cor` | luz principal mudou [S]; significado de cada um e o valor no 2º byte: [G] |
| `08 modo`, `09 vel`, `0A brilho`, `0B cor` | luz lateral mudou [S]; idem [G] |
| `0D` | restaurado ao padrão |
| `13` | dormiu |

O site espera 300 ms sem novos eventos e relê o valor afetado; não usa o 2º byte da luz. Como o sentido da velocidade no evento não foi conferido, releia também.

## 4. Comandos

Todos **Bit7**, salvo indicação. Origem [S].

| Função | Ler | Gravar | Dados |
|---|---|---|---|
| ID e versão USB | `8F` | — | ID u32 LE em 1–4; versão u16 LE em 7–8; `[9]==1` bootloader; `[11]==1` aceita luz sincronizada (só cabo) |
| Versão do rádio | `80` | — | u16 LE em 1–2; 0 = desconhecida |
| Perfil | `84` | `04` | [1] = 0–3 |
| Debounce | `86` | `06` | [1]; faixa do site 1–10 |
| Taxa de resposta | `83` | `03` | **[2]**: 0=8000, 1=4000, 2=2000, 3=1000, 4=500, 5=250, 6=125 Hz |
| Luz principal | `87` | `07` **Bit8** | seção 5 |
| Luz lateral | `88` | `08` **Bit8** | seção 5 |
| Luz ligada / economia | `85` | — | [1]==1. A classe do 3095 não grava |
| Opções | `89` | `09` | seção 6 |
| Sono | `91` | `11` | seção 6 |
| SO automático | `97` | `17` | [1] = 0/1 |
| Teclas | `8A` | `0A` | seção 7 |
| Camada Fn | `90` | `10` | seção 7 |
| Macro | `8B` | `0B` | seção 8 |
| Cor por tecla | `8C` | `0C` | seção 9 |
| Animação | — | `12` | seção 9 |
| Restaurar padrão | — | `01` | esperar 2 s. **Apaga tudo** |

### Respostas reais decodificadas [R]

| Resposta | Decodificação |
|---|---|
| `8F 17 0C 00 00 06 00 09 01` | ID `0x00000C17` = 3095; versão `0x0109` (igual ao bcdDevice). Bytes 5–6 (`06 00`): o site não usa |
| `80 00 00 00 00 00 00 7F` | versão do rádio 0 = desconhecida (igual ao eco) |
| `84 00 00 00 00 00 00 7B` | perfil 0, o primeiro (igual ao eco, mas confirmado) |
| `84 01 00 00 00 00 00 7B` | perfil 1, o segundo, depois de Fn+F10. `87` e `88` vieram iguais aos do perfil 0, o que não prova que a luz é global |
| `83 00 01 00 00 00 00 7C` | código 1 = 4000 Hz pela tabela. **Duvidoso**: o nome interno indica 1k. Não mostrar nem gravar até medir |
| `86 03 00 00 00 00 00 79` | debounce 3 (unidade provável: ms [I]) |
| `87 01 02 04 07 FA FA FA 00` | Fixa; velocidade 4−2 = 2; brilho 4; opção 0; nibble 7 = arco-íris; RGB `FAFAFA` |
| `89 00 00 00 00 00 00 76` | Windows, camada Fn 0, sem troca WASD (igual ao eco) |
| `91 00 00 00 00 00 00 6E 78 00 78 00 84 03 58 02` | BT leve 120 s; 2,4G leve 120 s; BT profundo 900 s; 2,4G profundo 600 s. Coincide com os 2/15/10 min do manual [M] |
| `88 04 03 04 07 FF FF FF 00` | lateral: Onda; velocidade 3 (direta, máxima); brilho 4; arco-íris |
| `85 00 00 00 00 00 00 7A` | 0 (igual ao eco) |
| `97 00 00 00 00 00 00 68` | SO automático 0 (igual ao eco) |
| `8A` perfil 0, 8 páginas | matriz de teclas **idêntica** à do site |
| `90` Windows, camada 0, 8 páginas | 5 diferenças em relação ao site; ver seção 7 |
| `8C` padrão 0, 6 páginas | quase tudo zero, com alguns bytes `FF` isolados |

Captura completa: `dados/captura-2026-12-22.txt`.

## 5. Iluminação [S]

`07`/`87`: `[1]` modo, `[2]` velocidade, `[3]` brilho 0–4, `[4]` = opção<<4 \| cor, `[5..7]` RGB. `08`/`88`: mesma ordem.

- **Principal: velocidade invertida**, `[2] = 4 - velocidade`. **Lateral: direta**, máximo 3.
- Nibble de cor ao gravar: só 7 = arco-íris ou 8 = cor fixa. Os valores 0–6 (cores predefinidas) só são interpretados na leitura (ver JSON); o site nunca os grava, salvo o 0/4 da música.
- O RGB vai sempre, **também com arco-íris** (a última cor guardada).
- Branco: `07` e `08` trocam `FF FF FF` por `FA FF FA`. Na leitura, só `FA FF FA` exato vira branco. A lateral real respondeu `FF FF FF`: aceite os dois como branco. `FA FA FA` não é convertido.

**Campos por efeito**

| Efeito | Velocidade | Cor e arco-íris | Opção (nibble alto) |
|---|---|---|---|
| Principal, demais modos | 0–4 | sim | site manda 0 (ou o valor lido) |
| Fixa (1) | não | sim | 0 |
| Cobra (7) | 0–4 | sim | 0 em Z, 1 espiral |
| Onda (4) | 0–4 | sim | **só 2 para baixo, 3 para cima** |
| Caleidoscópio (11) | 0–4 | sim | 0 para fora, 1 para dentro |
| Onda circular (15) | 0–4 | sim | 0 anti-horário, 1 horário |
| Fogos (24) | 0–4 | sim | 0 direita, 1 esquerda |
| Neon (3) | 0–4 | não: nibble 8 e RGB guardado | 0 |
| Cores por tecla (13) | não | não: nibble 0, RGB fixo `00 C8 C8` | padrão 0–4 |
| Música (22) | não | nibble 0 arco-íris, 4 cor fixa | 0 vertical, 1 separado, 2 interseção |
| Cor da tela (21) | não | não: `[4] = 0` | — |
| Lateral Onda (4), Cobra (5), Respiração (2) | 0–3 | sim | nenhuma na tela; o site repete o valor guardado (0) |
| Lateral Fixa (1) | não | sim | idem |
| Lateral Neon (3) | 0–3 | não: `[4] = 8` | — |
| Lateral Desligada (0) | não | não | — |

- **Opção fora da lista** (só na principal): o site troca pela primeira válida. Na Onda, 0 ou 1 viram 2.
- **Efeito sem velocidade**: o site mantém a velocidade lida; se o efeito ainda não foi usado, vale 0 e `[2]` vai como 4 na principal. A Fixa lida tem `[2] = 2`: preserve.
- **Padrões do site para um efeito ainda não usado**: brilho 4, velocidade = metade do máximo (2 na principal, 1 na lateral), branco, opção 0, arco-íris se o efeito aceitar.
- **Os valores são guardados por efeito, na memória do app.** O teclado só devolve o efeito atual. Ao desligar a lateral, o site manda velocidade 0, brilho 0 e branco; ao religar, usa o que guardou. O app também precisa guardar.

**Desligar a principal**: o layout do site não oferece o modo 0, embora a classe conheça "LightOff". Restam brilho 0 (não testado [I]) ou Fn+L.

**Antes e depois de gravar**

1. Um laço do site passa a cada **1 s** e compara o estado da tela com o último valor lido ou gravado. Só grava se mudou, então mudanças rápidas viram uma gravação com o último valor. Não há outro limite. O código da tela (deslizante) não foi lido.
2. Para a música/tela, se ativa → grava → bloqueia comandos por 100 ms → guarda o valor como atual. **Não relê** `87`/`88`. Se falhar, tenta de novo na volta seguinte.
3. Evento de luz (seção 3.4): 300 ms após o último evento, relê `87` ou `88`.

**Perfil (`04`)**: para música/tela → `04 p` → 100 ms → relê as teclas do novo perfil (`8A`) → retoma música/tela. **Não relê `84`, `87` nem `88`.** No evento `01`, espera 100 ms, lê `84` e depois `8A`. O comando de luz não leva perfil, o que sugere luz global [I]; só o teclado confirma.

**Memória**: não achamos no site limite de gravações. Em [G], `0F 01`/`0F 00` marca gravação na flash. Se `07`/`08` gera esse evento no 3095, não se sabe: grave ao soltar o controle, não a cada passo [I].

## 6. Opções e sono [S]

**`09`**: `[1]` 0, `[2]` camada Fn, `[3]` anti-toque, `[4]` RT Stab/25, `[5]` troca WASD (0/1). Na leitura, `[1]` é o sistema: 0 Win, 1 Mac, 2 iOS, 3 Android. O site **não grava** `[1]`.
Leia antes e regrave os campos que não mudaram. `[3]` e `[4]` só servem a magnéticos: mantenha.
- O site normaliza ao ler: `[3]` diferente de 0 vira 1, `[4]` acima de 5 vira 0, `[5]` só é ligado se for exatamente 1. `[6]` e o resto vão zerados [S].
- **O botão da troca WASD não aparece no site para o 3095**: só para uma lista fixa de 13 IDs, sem ele [S]. O comando existe na classe e o teclado tem Fn+W, mas `09` nunca foi testado neste aparelho.
- Aviso `03 08 03` = ligada, `03 00 03` = desligada [G]. O site ignora esse aviso [S]. Ele relê `89` ao abrir, depois de restaurar o teclado e nos avisos de camada Fn e Win/Mac, não na troca de perfil [S].

**`11`**: quatro u16 LE em segundos: `[8]` BT leve, `[10]` 2,4G leve, `[12]` BT profundo, `[14]` 2,4G profundo.
Faixas do site: leve 0–64800 (0 = nunca), profundo 10–64800. O site não mostra o profundo do 2,4G para o 3095, mas o comando grava os quatro: **preserve o valor lido**.
- A tela usa minutos inteiros, de 0 a 1080, digitados, sem lista nem regra entre os campos. O mínimo do BT profundo (10 s) arredonda para 0 minuto, então ela aceita 0 também nele [S]. O texto "0 = não entra em espera" é um só para a seção; o efeito de 0 no profundo é desconhecido.
- `[1..6]` e `[16..63]` vão zerados. Se a leitura falha, o site assume 120/120/1680/1680 s: **não copie isso**, recuse gravar [S].
- `91` só é relido ao abrir e depois de restaurar o teclado [S].

Depois de `09` ou `11`, o site espera 100 ms e não relê [S]. Nenhum dos dois leva número de perfil [S]; se o firmware os guarda por perfil não se sabe.

## 7. Teclas [S]

Matriz de 128 posições × 4 bytes = 512 bytes. `índice = coluna*6 + linha`. Matriz padrão em `dados/matriz-3095.json`.

**Posição da Fn**: o desenho do site para o 3095 (`dda1ed4c.js`, 88 teclas com a Cal) traz, à direita do espaço, Alt, Win, Fn, Ctrl [S]. A matriz lida do teclado tem a mesma ordem de índices: 65 RAlt, 71 RWin, 77 Fn, 83 RCtrl [R]. O usuário confirmou essa ordem no teclado dele. Uma foto de loja mostra Alt, Fn, Menu, Ctrl: não vale para este aparelho.

| Ação | Bytes |
|---|---|
| Ler perfil | `8A, perfil, FF, página 0–7, 0` → 8 × 64 bytes |
| Gravar **uma** tecla | `0A, perfil, índice, 0, 0, 1, 0, ck, b0..b3` |
| Gravar tudo | `0A, perfil, FF, página 0–9, tamanho, última?, 0, ck` + 56 bytes; a última tem 8 |
| Ler Fn | `90, sistema, camada, FF, página 0–7` |
| Gravar uma tecla Fn | `10, sistema, camada, índice, 0, 0, 0, ck, b0..b3` |
| Gravar Fn inteira | `10, sistema, camada, FF, página 0–9, 56 (0 na 9), última?, ck` + 56 bytes |

Sistema na camada Fn: 0 = Windows, 1 = Mac. Prefira gravar uma tecla por vez, como o site.

### Gravar uma tecla (F12)
- Quadro `0A`: `[1]` perfil, `[2]` índice (até 127), `[3]` e `[4]` zero, `[5]` = 1 na última gravação de uma sequência (tecla sozinha: sempre 1), `[6]` subcamada 0–3 das teclas magnéticas (aqui sempre 0), `[7]` Bit7, `[8..11]` valor [S]. Em outro firmware, `[5]` é o pedido de salvar na flash [G]. O tipo do valor não muda o quadro [S]; macro exige também `0B`.
- Depois de gravar, o site espera 100 ms e **não relê** [S]. Ele só grava no perfil ativo; o quadro leva o número do perfil, mas gravar em outro não foi testado.
- **Proteção da Fn** [S]: por contagem, no perfil ativo. A Fn original só muda se outra tecla do perfil já for Fn; a última Fn remapeada só muda se a Fn original estiver no padrão.
- **Restaurar** no site [S]: `0A` com o valor da matriz padrão, a mesma nos 4 perfis.
- **Tecla sozinha**: a matriz padrão e o restaurar usam `00 00 tecla 00`; a tela de combinação do site grava a primeira tecla escolhida em `b1` (`00 tecla 00 00`) [S]. Ao ler, aceite as duas formas.
- **Oferecidos na tela do site para o 3095, no Windows** [S]: Fn, mídia, volume, player, calculadora, e-mail, meu computador, busca, página inicial, brilho, atualizar, zoom, ImeOn/ImeOff; mouse: 3 botões, avançar, voltar e rolagem; desativada. Estão na tabela, mas não nessa tela: energia (`02…`), voltar (`03002402`), bloquear, área de trabalho, explorador, copiar e colar.

### Combinação (F14)
- `00 b1 b2 b3`: até 3 usos HID, na **ordem da escolha**; o que sobra é 0 [S]. Modificadores são usos E0–E7, não máscara [S][G]. Ctrl+C = `00 E0 06 00`; Ctrl+Shift+Esc = `00 E0 E1 29`.
- A tela exige pelo menos 1 tecla e aceita no máximo 3, sem repetir. Não exige modificador, não reordena e aceita esquerdo e direito juntos [S].
- Lista do site no idioma padrão (102 teclas) [S]: 04–31, 33–57, 59–63, 65, E0–E6. Ficam fora 32, 58 (Enter do numérico), 64, 87–8B e E7 (Win direito), além de Fn, mídia e mouse. Outros idiomas têm outras listas.
- Na leitura, o site mostra as posições como estão e compara os 4 bytes exatos com o padrão: outra ordem é outro valor [S].
- Em outro firmware, os três usos são pressionados na ordem `b2, b1, b3`, e valores abaixo de 04 são ignorados [G].

**Valor de 4 bytes**

| Formato | Significado |
|---|---|
| `00 mod tecla tecla2` | tecla comum ou combinação (usage HID; modificadores E0–E7) |
| `00 00 00 00` | desativada |
| `01 00 F0..F4 00` | mouse: esquerdo, direito, meio, voltar, avançar |
| `02 00 81..83 00` | desligar, suspender, acordar |
| `03 00 lo hi` | mídia (usage Consumer) |
| `09 tipo índice 00` | macro: 0 = n vezes, 1 = liga/desliga, 2 = enquanto pressionada |
| `0A 01 00 00` | Fn. **Nunca deixe o perfil sem Fn**: o site bloqueia |

### Funções da camada Fn de fábrica
Valores extraídos da matriz do 3095 [S]; significado cruzado com a tabela do site e com [M].

| Tecla | Valor | Função |
|---|---|---|
| W | `0A0A0000` | troca WASD/setas |
| E, R, T | `0E000000/0100/0200` | Bluetooth 1, 2, 3 |
| Y | `0E000500` | 2,4 GHz |
| U | `0E000600` | cabo |
| Espaço | `0A080000` | mostrar bateria |
| L | `0A0C0000` | liga/desliga luz |
| LWin | `0A030000` | trava Win |
| RCtrl | `0A170000` | RCtrl vira Menu |
| RAlt | `0A0B0000` | **desconhecida** |
| ↑ ↓ | `0D020100/0200` | brilho |
| − = | `0D030100/0200` | velocidade |
| ← → | `0D050002/0001` | direção |
| \\ | `0D050100` | cor |
| Ins, Home, PgUp, Del, End, PgDn | `0D0104..0900` | grupos de efeitos |
| LCtrl, Z, X, LAlt | `0D080000..0300` | lateral: modo, brilho, velocidade, cor |
| F9–F12 | `08000301..0304` | perfis 1–4 [I] |

### Camada Fn: o teclado difere do site [R]

| Índice | Tecla | No site | Lido no teclado |
|---|---|---|---|
| 31 | 5 | `0E000600` | `00000000` |
| 54 | F9 | `08000301` | `08000400` |
| 60 | F10 | `08000302` | `08000401` |
| 66 | F11 | `08000303` | `08000402` |
| 72 | F12 | `08000304` | `08000403` |

**"Restaurar tecla" deve usar os valores lidos do teclado**, não os do site. A comparação supõe que a camada Fn nunca foi alterada pelo usuário.

## 8. Macros [S]

Até 50 no site, sem limite próprio para o 3095. **Limite a 0–15** no app. Em [G] as fontes se contradizem: `PROTOCOL.md` diz que índice ≥ 16 estoura a pilha; `oob_hazards.txt` diz que 0–49 é válido e que mais alto corrompe outras áreas da flash. Não se sabe o que vale no 3095.

### Gravar (`0B`)
`0B, índice, página, 56, última?, 0, 0, ck (Bit7)` + 56 bytes, completados com zero.

- O byte 3 é sempre 56, também na última página. O byte 4 é 1 só na última enviada.
- O site monta 256 bytes e envia de 1 a 5 páginas. A 5ª leva 32 bytes úteis e 24 zeros.
- O site conta as páginas que têm algum byte diferente de zero. Se a última página só tiver zeros (por exemplo, o `hi` de um atraso longo), ela não vai. **No app, calcule pelo tamanho real, com os 4 zeros do fim.**
- Sem espera própria entre páginas; 100 ms depois da última. O site não lê de volta.
- O site não manda página extra de zeros nem limpa o resto de uma macro antiga. Se o firmware limpa: desconhecido.
- Apagar no site só remove a cópia local; não achei `0B` de limpeza. Macro sem eventos vira 1 página: `01 00` e zeros.

Cabeçalhos do índice 0:

| Páginas | Quadros |
|---|---|
| 1 | `0B 00 00 38 01 00 00 BB` |
| 2 | `0B 00 00 38 00 00 00 BC`, `0B 00 01 38 01 00 00 BA` |
| 5 | `…00 38 00 00 00 BC`, `…01 38 00 00 00 BB`, `…02 38 00 00 00 BA`, `…03 38 00 00 00 B9`, `…04 38 01 00 00 B7` |

### Limite de tamanho
- A tela do site para em 248 bytes de eventos (250 com as repetições), mas só confere durante a gravação das teclas. Ao inserir à mão, não confere.
- **Recomendado no app [I]: 4 páginas, 224 bytes no total** (2 de repetições, até 218 de eventos, 4 zeros). Em [G] cada macro ocupa 256 bytes e a gravação copia o tamanho acumulado; se 5 páginas contarem 280, 24 bytes podem cair na macro seguinte. Não confirmado.

### Ler (`8B`)
- `8B, índice, página 0–3, 0, 0, 0, 0, ck`; o site para na primeira página que contenha 4 zeros seguidos em qualquer posição.
- O site só lê o índice que alguma tecla usa, ao ler as teclas (`8A`/`90`).
- 4 zeros dentro de uma macro válida só surgem no movimento de mouse `F9 00 00 00` com atraso múltiplo de 256 ms. Para cópia de segurança, leia sempre as 4 páginas; ao interpretar, teste o fim só no início de cada evento.
- No 3095, `8B` 0–15 devolveu tudo zero [R].
- Em [G], `8B N` lê `base + N*512`, mas `0B` e a execução usam `base + N*256`: `8B 1` devolve a macro 2 e as ímpares nunca são lidas. Se valer aqui, os zeros lidos **não provam** que 1, 3, 5… estão vazias. Teste: gravar só a macro 1 e ler `8B 1`. **Guarde cópia local.**

### Conteúdo
Repetições (u16 LE, 1–65535), depois eventos. No site, cada evento é seguido de um atraso.

| Evento | Bytes |
|---|---|
| Tecla/botão, atraso 1–127 ms | `código, atraso \| 0x80 se pressionou` |
| Tecla/botão, atraso 128–65535 ms | `código, 0x80 ou 00, lo, hi` |
| Mover mouse, atraso 1–127 ms | `F9, atraso, dx, dy` |
| Mover mouse, atraso 128–65535 ms | `F9, 00, dx, dy, lo, hi` |

- **Não grave atraso 0.** O gravador do site o escreve em 2 bytes, que o leitor do próprio site entende como forma longa. [G] usa a forma longa. A tela do site impõe mínimo de 1 ms.
- Botões: F0 esquerdo, F1 direito, F2 meio, F3 voltar, F4 avançar. Movimento: −127 a 127 por eixo. O site não tem roda nem mídia em macro.
- O leitor do site divide por 2 o atraso curto do mouse; o gravador não. Assimetria do site.
- Atraso: gravado do uso real, ou intervalo fixo (padrão 1 ms); ao inserir à mão, 50 ms. O último evento ganha 50 ms.
- O site recusa salvar com tecla ou botão sem soltar.

### Atribuir
- Valor da tecla: `09 tipo índice 00`. Tipo 0 = n vezes, 1 = liga/desliga, 2 = enquanto segura. As repetições ficam só na macro; a tela só deixa editá-las no tipo 0, mas o site grava o valor em todos. Se o firmware as usa em 1 e 2: desconhecido.
- Índice no site: reaproveita o da mesma tecla; senão, o menor que nenhuma tecla usa. Cada tecla tem a sua cópia da macro.
- Ordem: `0B` primeiro, depois a tecla. O site acaba gravando a macro duas vezes; não é preciso imitar.
- Desconhecido no 3095: macro sem os 4 zeros, tecla sem soltar, tecla que aponta para macro vazia ou índice ≥ 16, e o que fica se a gravação parar no meio. O app deve impedir os quatro primeiros casos.

## 9. Cores por tecla e animação [S]

RGB por índice da matriz: 128 × 3 = 384 bytes; o site envia 378.

- Ler: `8C, padrão 0–4, FF, página 0–5`.
- Gravar: `0C, padrão, FF, página 0–6, 56 (42 na última), última?, 0, ck` + 56 bytes.
- Exibir: luz no modo 13 com o mesmo padrão. **Nunca use padrão > 4** (estouro de memória em [G]).
- Conferido no aparelho em 2026-12-27, pelo receptor: as 7 páginas saem em 1,3 s, sem espera além da do rádio, e a releitura já traz as cores novas. Ler um padrão leva de 2,5 a 5,6 s. Pelo cabo, só no simulador.
- Neste teclado, antes de o app gravar, os padrões 1, 2 e 3 tinham 8, 14 e 33 teclas em vermelho; o 4 e o 5, nenhuma acesa [R, 2026-12-27].
- Animação: `12` → esperar 300 ms + 500 ms; por quadro e página 0–6: `12, quadro, página, 1, total, atraso lo, atraso hi, ck` + 56 bytes, 5 ms entre envios. Limite de quadros não encontrado.

## 10. Música e tela

O site não envia esses dados: ele pede ao IOT Manager (gRPC-Web em `127.0.0.1`), que captura som/tela [S]. O app terá de fazer isso.

- **Música**: luz no modo 22, depois `0D` a ~50 Hz, 16 faixas [G].
  - Cabo: Bit7, um byte por faixa (0–6) em 8–23.
  - Receptor: **sem checksum**, dois níveis por byte (0–5) em 1–8, par no nibble baixo.
- **Tela**: luz no modo 21, depois `0E` com a cor média [G]. Conferir o formato em [G] antes de implementar.
- **Cor por tecla ao vivo**: `0F, 1, página, 56, última?, 0, 0, ck` + 56 bytes. Só cabo e só se `8F[11]==1` [S].

Os formatos `0D`/`0E` vêm de outro firmware: testar no cabo.

## 11. Firmware: alto risco, por último [S]

**Pode inutilizar o teclado.** Não envie `7F`, `F8`, `BA` nem `C5` em testes.

- O arquivo vem do servidor da Akko, pelo ID.
- Entrar: `7F 55 AA 55 AA 00 00 82`. O teclado reaparece com outro PID.
- YC3123: início `BA C0` com tamanho u32 LE em 8 (Bit7); blocos crus de 64 bytes, a partir do deslocamento 65536 do arquivo; fim `BA C2` com dois u32 LE em 8 e 12, sem checksum; sucesso se `r[2] == 0x55`.
- Não use o formato `BA` descrito em [G]: é de outro chip.

## 12. Vetores de teste

Primeiros bytes do quadro de 64; o resto é zero. Calculados com a regra da seção 2.

```
GET 8F                8F 00 00 00 00 00 00 70
GET 80                80 00 00 00 00 00 00 7F
GET 84                84 00 00 00 00 00 00 7B
GET 83                83 00 00 00 00 00 00 7C
GET 86                86 00 00 00 00 00 00 79
GET 87                87 00 00 00 00 00 00 78
GET 88                88 00 00 00 00 00 00 77
GET 89                89 00 00 00 00 00 00 76
GET 85                85 00 00 00 00 00 00 7A
GET 91                91 00 00 00 00 00 00 6E
GET 97                97 00 00 00 00 00 00 68
luz lida acima        07 01 02 04 07 FA FA FA FC
fixa ciano, vel 0     07 01 04 04 08 00 FF FF E9
fixa branca, vel 2    07 01 02 04 08 FA FF FA F6
respiração arco, v3   07 02 01 04 07 FF 00 00 EB
cores por tecla, p1   07 0D 04 04 00 00 C8 C8 53
lateral onda, vel 2   08 04 02 04 07 FF 00 00 E7
lateral desligada     08 00 00 00 08 FA FF FA FC
lateral lida acima    08 04 03 04 07 FF FF FF E8
lateral lida, site    08 04 03 04 07 FA FF FA F2
neon principal, v2    07 03 02 04 08 FA FF FA F4
onda baixo arco, v2   07 04 02 04 27 FA FF FA D4
perfil 0              04 00 00 00 00 00 00 FB
perfil 1              04 01 00 00 00 00 00 FA
debounce 3            06 03 00 00 00 00 00 F6
WASD ligado           09 00 00 00 00 01 00 F5
WASD desligado        09 00 00 00 00 00 00 F6
sono lido acima       11 00 00 00 00 00 00 EE 78 00 78 00 84 03 58 02
Caps vira Esc, p0     0A 00 03 00 00 01 00 F1 00 00 29 00
Caps volta, p0        0A 00 03 00 00 01 00 F1 00 00 39 00
ler teclas p0 pág 0   8A 00 FF 00 00 00 00 76
ler teclas p0 pág 7   8A 00 FF 07 00 00 00 6F
ler Fn Win c0 pág 0   90 00 00 FF 00 00 00 70
Fn+A = calculadora    10 00 00 09 00 00 00 E6 03 00 92 01
ler macro 0 pág 0     8B 00 00 00 00 00 00 74
macro "a" 1x, 10 ms   0B 00 00 38 01 00 00 BB 01 00 04 8A 04 0A
macro 0 em F12, p0    0A 00 48 00 00 01 00 AC 09 00 00 00
ler cores p0 pág 0    8C 00 FF 00 00 00 00 74
gravar cores pág 0    0C 00 FF 00 38 00 00 BC
gravar cores pág 6    0C 00 FF 06 2A 01 00 C3
animação início       12 00 00 00 00 00 00 ED
quadro 0/2, 100 ms    12 00 00 01 02 64 00 86
receptor (sem ck)     F7 | F6 0A | FC | FE 40
```

O site envia `F7` sem checksum; a leitura real funcionou com o quadro usado pelo coordenador. As duas formas parecem aceitas [I].
