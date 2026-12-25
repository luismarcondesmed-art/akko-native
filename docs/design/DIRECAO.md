# Direção de design

**Ideia: o teclado é a tela.** O app inteiro é uma foto de produto viva: o 5087 V3 "Black Gradient" sobre a mesa, com a parede frisada das artes da Akko atrás. Tudo se escolhe nele ou logo abaixo dele. Não há painel lateral, cartões nem página inicial.

Referência funcional: `prototipo/index.html` (abre direto do arquivo). O rigor é de Apple (uma ação por gesto, resposta imediata, nada que não funcione); a aparência é da Akko.

## O que é próprio da Akko
Observado em en.akkogear.com e nas artes do 5087 V3 em 2026-12-22.

| Na Akko | No app |
|---|---|
| O teclado de frente ocupa a cena inteira; cada modelo traz as cores dele | O teclado manda na janela e dá a paleta |
| Arte do Black Gradient: parede de frisos diagonais e tampo liso de ardósia | Parede atrás do teclado, mesa sob os controles; a linha entre as duas passa por trás dele |
| Plaquetas pretas de canto curto com o texto ("Black Gradient") | Tudo que se aciona é uma plaqueta preta |
| Pílula mel do switch Bittersweet | Marca só o que a pessoa mudou |
| Letras em caixa normal, peso médio, sem serifa | Idem |

O roxo do site é da loja, não deste teclado: fica fora. O driver web não foi observado de perto: ele fala com o teclado, e esta etapa não podia. O que evitamos nele vem do inventário: funções em páginas separadas, itens que não servem a este modelo e dependência de outro programa.

## Cor
Uma única escala, medida na foto do teclado: fileiras `#D4D4D4 #C5C6C1 #B3B3B1 #979692 #808080 #5F5F5D`, carcaça `#282828`.

- **Cor viva é só luz que o teclado emite** (desenho, amostras de cor, trilho do brilho). Nunca em botão, título ou estado.
- **Mel `#E2B35C` = você mudou isto**: legenda da tecla alterada e a marca "era 4". Sempre como fundo, com texto `#2A1F08`. Nada mais usa mel.
- Falha: `#FFB3A1` no escuro, `#9A2410` no claro, sempre com frase.
- Escuro: parede `#1D1D1D`, mesa `#333332`. Claro: parede `#DCDCDA`, mesa `#F1F1EF`. O teclado é igual nos dois.

## Tipografia
**Poppins**, escolhida pelo usuário: é a fonte da Akko e tem licença aberta (OFL). Vai embutida em `src/fontes/`, só nos pesos 400 e 600, com o texto da licença em Sobre; Segoe UI fica de reserva. 600 em 16–23 px para títulos e nas legendas das teclas, 400 em 14 px (16 px em janelas grandes) para textos. O protótipo ainda mostra Segoe UI Variable.

## Desenho do teclado
- Proporções de `dados/matriz-3095.json`. Topo da tecla no tom da fileira e **letra na face frontal**, como no real.
- A frente é um pouco mais alta que na foto, para a letra ser legível a 960 px.
- A luz sai das frestas e tinge só a lateral das teclas; o topo mantém o degradê.
- No módulo Teclas a luz do desenho apaga: a escolha é de legenda, não de cor.
- A animação dos efeitos é aproximada. O texto nunca promete que é idêntica.

## Espaço e forma
Margem de 24 a 56 px. O teclado cresce até a altura permitir; os controles ficam com 218 a 290 px. Cantos: 22 centésimos de tecla na carcaça, 6 px nas plaquetas, 5 px nos itens. Sombra só no teclado. Agrupar por espaço, não por caixa.

## Movimento
Só o da luz do teclado. A interface troca de estado na hora, sem entrada, sem deslizar. Com "reduzir movimento" no Windows, o desenho mostra um quadro parado.

## Voz
Frases curtas, em caixa normal, com o nome que está na tecla. Dizer o que aconteceu no teclado: "Luz das teclas: brilho 2. Gravado e conferido." Falha diz o que ficou e o que fazer. Sem desculpas, sem "ops", sem termo técnico.

## Proibido
Cartões iguais com borda arredondada; gradiente decorativo; brilho fora do teclado; emoji; rótulo pequeno em maiúsculas sobre título; números de enfeite; ícone sem texto; item "em breve"; logotipo da Akko; dizer ou sugerir que o app é oficial. Em Sobre: "Akko Native, aplicativo não oficial".
