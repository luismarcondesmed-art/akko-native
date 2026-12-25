# Integração: um produto só

## Estrutura da janela
1. **Cabeçalho**: modelo e conexão à esquerda, módulos no centro, perfil à direita. Sempre visível.
2. **Teclado**: o mesmo componente em todos os módulos. Nunca desmonta.
3. **Mesa**: os controles do módulo aberto.
4. **Rodapé**: o que aconteceu no teclado, à esquerda; Segure para comparar, Voltar ao original e Desfazer, à direita. Sempre no mesmo lugar.

O teclado também navega: clicar na barra lateral abre a luz lateral; em Teclas, clicar numa tecla a escolhe.

## O que persiste
- Tecla escolhida, luz escolhida (teclas ou lateral), grupo de funções e busca sobrevivem à troca de módulo.
- A tecla escolhida só aparece marcada onde tem uso: Teclas hoje; cores por tecla (F19) depois.
- Perfil vale para o app todo. Trocar relê o teclado e mantém módulo e tecla.
- Não se sabe se a luz é por perfil ou global: a tela não diz nenhuma das duas coisas. O que diz é que as teclas podem ter outra função no perfil novo.

## Mudar, desfazer, comparar
Igual em todo módulo que grava.

1. Passar o mouse num efeito, ou arrastar um controle: **prévia só no desenho**.
2. Clicar ou soltar grava. Por setas, 400 ms depois da última. Não existe "Aplicar", salvo em Macros. Num campo de texto, grava com Enter ou ao sair dele; Esc desiste. Uma combinação de teclas tem botão, porque com duas ainda pode vir a terceira.
3. O rodapé diz "Gravando no teclado" e depois o resultado. O desenho passa a mostrar o valor **lido**.
4. O que difere do original ganha a marca mel "era …".
5. **Desfazer** volta um passo no alvo aberto. **Voltar ao original** volta ao valor de antes da primeira gravação do app. **Segure para comparar** mostra o original no desenho, sem gravar.
6. Os três botões só existem quando há o que fazer com eles.

Em funções e perfis, setas só movem o foco; grava com Enter ou Espaço.

Exceção: ações que apagam muito (F25, importar por cima) ou que não têm volta pelo app (trocar uma tecla com macro) pedem confirmação numa frase com o que será perdido.

## Conexão e falhas

| Estado (`tipos.ts`) | Desenho | Mesa | Rodapé |
|---|---|---|---|
| `cabo` | aceso, com a luz lida | tudo ativo | última leitura ou gravação |
| `receptor` | aceso | valores visíveis; cada controle segue `bloqueioPorAlvo` (F40) | só o que falta: "Para mudar as teclas, ligue o cabo USB."; com nada liberado, "Para mudar a luz, as teclas, o sono ou o perfil, ligue o cabo USB."; o aviso de demora vem aos 60 s e não fala em cabo; em Teclas, sem a leitura liberada, a mesa pede o cabo. Macros e cópias sempre pedem o cabo; trocar uma tecla sem cópia de segurança também, e o rodapé diz isso |
| `procurando` | apagado | vazia | vazio |
| `identificando` | apagado | só depois de 300 ms: "Lendo o teclado" no título | vazio |
| `semDispositivo` | apagado, Fn e Y claras | cabo, sem fio, Bluetooth | vazio |
| `receptorSemTeclado` | apagado, Fn e Y claras | acordar, Fn+Y, bateria, tentar de novo | vazio |
| `naoSuportado` (`id` pode ser null) | apagado | o app só funciona com o 5087 V3; nada foi enviado | vazio |
| `erro` | apagado | mensagem recebida, IOT Manager, religar, próxima tentativa | vazio |
| `falhaDoApp` | apagado | o que está gravado continua no teclado; reabrir o app | vazio |
| leitura parcial | aceso | só o item que falhou diz "Não foi lido"; o resto funciona | "Tentando ler de novo" |
| `lendo` | mantém o último | mantém, sem piscar | só depois de 300 ms: "Lendo o teclado" |

- O módulo aberto volta sozinho quando o teclado reconecta.
- Se o cabo sai no meio de uma gravação, o desenho apaga e, ao voltar, mostra o que foi lido, nunca o que foi pedido.
- Offline, "Cópias de segurança" continua no rodapé: dá para ver as cópias guardadas no PC, com as luzes delas no desenho.
- Fechar o app não desfaz nada. Se o ajuste sobrevive a desligar o teclado ainda não foi testado: a tela não promete isso.
- No módulo Luz, o rodapé troca "Sobre" e "Ler de novo" por comparar, original e desfazer; "Ler de novo" volta se algo não foi lido.

## Cópias de segurança (F24)
- Entrada: link no rodapé do módulo Teclado e das telas sem teclado. Não é um módulo: ocupa a mesa de Teclado, e a aba Teclado ou "Fechar cópias" saem dela.
- À esquerda, "Nova cópia", as guardadas e as que não abrem, com o motivo. À direita, a escolhida. As duas colunas rolam sozinhas.
- "Nova cópia" traz os avisos (senha em macro, OneDrive, pasta) junto do botão que cria.
- Com uma cópia aberta, o desenho mostra as luzes dela: está escrito no topo da cópia e no rótulo do desenho. Na comparação, as teclas diferentes ganham contorno mel, e o valor da cópia vem como "era …".
- A leitura segue ao mudar de módulo; o rodapé conta o andamento e o resultado.
- Perfil não lido: a tela diz que não se sabe com qual perfil as luzes estavam. Perfil lido: "com o perfil N ativo", sem dizer que a luz é dele.
- Restaurar não existe e não é citado.

## Teclas (F12)
- A aba só existe quando `tecla` está em `liberadas`. Só o perfil ativo, só pelo cabo; as teclas são lidas ao abrir o módulo e de novo sempre que somem do estado.
- No desenho, sem luz: anel branco na tecla escolhida, tracejado com o foco; legenda mel com a função nova em toda tecla que não faz o que está escrito nela.
- À esquerda, a tecla e o que ela faz; à direita, busca, grupos e funções. A lista vem do catálogo do backend; `teclas/funcoes.ts` só dá os nomes, que as cópias também usam.
- Duas voltas diferentes: **Restaurar tecla** põe a função de fábrica; **Voltar ao original** põe a de antes da primeira mudança pelo app. Quando levam a lugares diferentes, a mesa diz qual é cada uma.
- Macro ou função desconhecida: o aviso aparece ao escolher a tecla, e a troca pede confirmação.
- Escolher outra tecla enquanto uma grava põe o pedido na fila, um por tecla. Falha, troca de perfil ou nova leitura descartam a fila, e o rodapé diz.
- Mudança que o app não pediu (`mudouNoTeclado`, `outras`): o desenho mostra os valores novos, com contorno mel, e nada é regravado.

## Combinações (F14)
- "Combinar teclas", sob a busca, só existe com `combinacoesLiberadas` e fora da Fn. A mesma lista passa a somar em vez de gravar, só com o que pode entrar numa combinação; as escolhidas ficam em cima, e clicar nelas tira.
- Ctrl, Shift, Alt e Win vão sempre para a frente, na ordem em que foram escolhidos: depois de uma letra, ela seria digitada antes. O resto mantém a ordem da escolha.
- Uma tecla que já tem combinação abre com ela montada. Escolher outra tecla, trocar de perfil ou sair do módulo desiste sem gravar.
- Durante a montagem, Desfazer e Ctrl+Z saem dela sem gravar.
- Pergunta, lista e soma ocupam o mesmo lugar: por 500 ms depois de uma tomar o lugar da outra, nada grava, para o segundo clique de um clique duplo não cair no que acabou de aparecer.

## Tempo até dormir (F10)
- Na própria tabela do módulo Teclado: três campos em minutos. O profundo do 2,4 GHz é só texto, porque o app não o muda.
- Um tempo que não é minuto inteiro aparece por extenso, e só muda se a pessoa digitar outro.
- Vírgula, ponto, sinal ou letra ficam no campo como a pessoa pôs e são recusados com aviso. Tirá-los em silêncio gravaria 15 no lugar de "1,5".
- Desfazer e Voltar ao original ficam sob a tabela, porque valem só para ela. Não há comparar: a marca "era …" já mostra o original.
- Só se confere o valor gravado. A tela não diz que o teclado dorme nessa hora, nem se os tempos são de cada perfil.

## Teste de teclas (F26)
- Entrada: "Testar teclas", no rodapé do módulo Teclado e das telas sem teclado. Não é um módulo: é uma conferência do aparelho, usada de vez em quando, e as abas somem justamente quando não há teclado reconhecido, que é quando ela mais serve. Ocupa a mesa de Teclado, como as cópias; uma aba ou "Fechar teste" saem dela.
- O Windows entrega a função, não a tecla. O teste volta da função à tecla pelo que está gravado no perfil ativo (lido ao abrir, só pelo cabo). Sem isso (receptor, por exemplo), vale a posição de fábrica: ela acende e ganha o visto, e a mesa avisa que uma tecla mudada pode acender outra.
- No desenho, sem luz: **acesa** (branca) enquanto está embaixo; **tracejada** quando só pode ser ela; **visto** depois de testada. As legendas mel de Teclas continuam.
- Mais de uma origem possível (função repetida, combinação F14, Fn com outra tecla, WASD trocado com as setas): todas ficam tracejadas, a mesa diz quais são e nenhuma ganha o visto. Nenhuma origem: a mesa diz isso. A camada Fn considerada é a de fábrica.
- O visto só entra ao soltar, porque até lá ainda pode chegar o resto de uma combinação. Vale o mapa de quando a tecla desceu.
- Nenhuma tecla ganha o visto enquanto as funções estão sendo lidas, durante uma troca de perfil, nem se alguma tecla do perfil tem macro: a macro pode acender teclas que ninguém apertou, e a mesa diz em quais teclas ela está.
- Se a subida não chegou ao app, uma tecla que faz parte de uma combinação não ganha o visto: o resto, como o Tab de Alt+Tab, pode ter ficado com o Windows. Com os dois Shifts embaixo, o Windows só avisa da última subida, e ela vale para os dois; a captura de macro segue a mesma regra.
- Ao fechar, as repetições e a subida das teclas ainda embaixo não chegam ao resto do app.
- Sem a leitura da troca de W com as setas, as duas teclas possíveis ficam tracejadas.
- "O que o teste não confirma" sai do mapa: Fn, Win, Print, Cal, mídia, mouse, macros, repetidas. Nunca fala em defeito.
- Com o teste aberto, nenhuma tecla chega ao resto do app; só Alt+F4 passa, e volume, mídia e programas continuam fazendo o que fazem. Saídas: o botão, uma aba, ou segurar só Esc por 2 segundos; um toque curto apenas testa o Esc.
- Perder o foco solta tudo. O que se aperta fica só na memória: nem log, nem disco. As marcas duram até "Limpar as testadas" ou fechar o app.

## Macros (F17 e F18)
- Quarto módulo. A aba só existe se `macrosLiberadas` tiver algum índice; o grupo "Macros" em Teclas e "Usar em uma tecla", só se também houver tipo liberado. Com tudo fechado, a palavra nem aparece nesses módulos.
- Única exceção a "sem Aplicar": a macro vai em várias páginas e não pode existir pela metade. Há um rascunho, só na memória, que sobrevive à troca de módulo e diz "Ainda não está no teclado". Descartar, ou abrir outra macro com ele aberto, pergunta antes. Ctrl+Z desfaz só o rascunho, nunca grava.
- O teclado é a tela: durante a captura, o desenho acende o que está embaixo.
- **Captura**: só nesta janela, e nenhum atalho do app age. Enter, Espaço, Tab e Esc entram na macro. Cliques nunca entram, por isso parar pelo botão não deixa rastro. Para também ao perder o foco, ao trocar de módulo e quando a macro enche. Uma tecla ainda embaixo, sem nada depois, não entra (é o Alt de Alt+Tab); se segurava outras, é solta no fim.
- Um apertar e o seu soltar entram e saem juntos: não há como montar uma macro que deixe tecla presa.
- Mouse, Win e o que o Windows toma para si entram por "Inserir", com Ctrl, Shift, Alt e Win segurados junto se a pessoa quiser.
- O aviso sobre senhas fica sempre ao lado do botão de capturar. Nada do conteúdo vai para log, rodapé ou mensagem de erro.
- **Gravando**: "Não tire o cabo", com andamento, na mesa e no rodapé de qualquer módulo. O aviso dos 10 s, que manda tirar o cabo, não vale enquanto uma macro é gravada; aos 40 s a mesa só diz que está demorando.
- **Interrompida**: ocupa o lugar do editor, explica em linguagem simples, pede para desligar o teclado pela chave e oferece só o que o backend aceita. Abre sozinha quando a leitura a encontra.
- Leitura de uns 10 s, com andamento e sem travar os outros módulos. Na releitura, o que estava na tela continua lá e pode ser editado; gravar espera.
- Em uso: não grava por cima. Diz quais teclas usam e, com outra macro livre, oferece continuar nela.
- Em uma tecla: "Usar em uma tecla" abre Teclas no grupo Macros. A pessoa escolhe a tecla e grava. Cada opção diz como a macro toca e como para.

Macros são contadas de 1 a 16 em toda a tela; o teclado e os arquivos contam de 0.

## Onde cada função mora
Só aparece no app quando funciona. Nada de item desativado "em breve".

| Lugar | Funções |
|---|---|
| Cabeçalho | F01, F02, F04, F05 (conexão, bateria), F06 (o desenho acompanha o Fn), F09 (perfil) |
| Teclado | F03 (resumo com atalhos), F10 (sono), F11 (WASD e setas), F24 (cópias), F25 (fábrica), F28 (atalhos Fn, mostrados no desenho), F26 (teste, acende no desenho), F32 |
| Luz | F07, F08; depois F19, F20, F21, F22, F23 como efeitos da mesma lista |
| Teclas | F12, F13, F14, F15; F16 (camada Fn, como alternador "Tecla / Fn + tecla"); F18 |
| Macros (4º módulo, só quando liberado) | F17; atribuir continua em Teclas |
| Ajustes do app | F27, F29, Sobre |
| Conta e comunidade | F30, F31: a decidir com o usuário; dependem do servidor da Akko |
| Fora da interface até prova no teclado | F33 a F37 |
| Só com autorização do usuário | F38, F39 |
| Não se aplica | F40, F41 |

**Regra de ordem**: F24 (cópia de segurança) antes de F12. Sem uma cópia que sirva, nenhuma tecla é gravada. A cópia não é automática: a tela explica, oferece criar ali mesmo e depois repete o pedido.

## Atalhos

| Atalho | Ação |
|---|---|
| Ctrl+1, 2, 3, 4 | Teclado, Luz, Teclas, Macros (na ordem das abas à vista) |
| Alt+1 a 4 | perfil |
| Ctrl+Z | Desfazer no módulo aberto; em Macros, só o rascunho |
| Delete num passo da macro | tirar o passo |
| Ctrl+F | buscar função de tecla, de qualquer módulo |
| Setas | andar no grupo; no desenho, andar pelas teclas |
| Enter numa tecla do desenho | ir para a busca de função |
| Segurar Espaço em "Segure para comparar" | comparar |

No teste de teclas nenhum atalho age; segurar Esc por 2 segundos sai. Na captura de macro também não; Esc entra na macro.

Tab passa uma vez por grupo. No Tauri, conferir se o WebView2 não captura Ctrl+F antes do app.
