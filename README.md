# Akko Native

Aplicativo para Windows que configura o teclado **Akko 5087 V3** mecânico, sem o site e sem o IOT Manager.

![Tela principal do Akko Native](docs/imagens/teclado.png)

> Projeto não oficial, sem ligação com a Akko. As marcas pertencem aos seus donos. Use por sua conta e risco.

## O que ele faz

- Luz das teclas e luz lateral: efeito, cor, brilho e velocidade
- Cor de cada tecla, em cinco padrões: pinte no desenho, clicando ou arrastando, e grave
- Guia dos atalhos da tecla Fn, no próprio desenho
- Troca de teclas, combinações e funções de mídia, por perfil
- Perfis 1 a 4, tempo até dormir e resposta das teclas (debounce)
- Teste de teclas ao vivo: a tecla apertada acende no desenho
- Bateria
- Destrava o receptor sozinho quando ele para de responder ao computador, o que também apaga o LED do Caps Lock
- Cópias de segurança da configuração do teclado (pelo cabo)

Funciona pelo cabo USB e pelo receptor 2,4 GHz. Toda mudança é gravada uma vez e lida de volta: "Gravado e conferido" só aparece depois disso.

## Instalar

Baixe o instalador na [página de versões](https://github.com/luismarcondesmed-art/akko-native/releases/latest). O instalador não tem certificado digital pago, então o Windows pode mostrar um aviso.

A partir da 0.8.0, o app fica em `C:\Program Files\Akko Native`, e a instalação pede permissão de administrador. Nessa pasta ficam o programa, a pasta `interface`, a lista `arquivos.json` e o `akko-ajudante.exe`: um serviço do Windows que reinicia a conexão do receptor quando ela trava. Desinstalar o app remove o serviço.

Se algo falhar, **Sobre › Copiar registros** copia as versões e o fim dos históricos do app e do serviço. Eles ficam no computador, e nada do que você digita entra neles.

O app avisa quando há versão nova e se atualiza quando você pede. Ele compara a lista de arquivos e baixa só os que mudaram; o Windows pede permissão para trocá-los. Ao abrir, ele consulta o GitHub; é a única conexão que ele faz.

## Limites

- **Só o 5087 V3 com ID 3095.** Qualquer outro modelo é reconhecido e deixado em paz.
- **Receptor em hub USB:** em alguns hubs, como o de certos monitores, o receptor se desconecta quando o app fala com ele. O app para de tentar nessa porta. Ligue o receptor direto no computador ou use o cabo.
- **Ainda faltam:** macros, mudar os atalhos com Fn e restaurar uma cópia. A lista completa está em [docs/INVENTARIO.md](docs/INVENTARIO.md).
- O app não atualiza o firmware do teclado.

## Desenvolver

Precisa de Windows, [Node.js](https://nodejs.org), [Rust](https://rustup.rs) e dos [requisitos do Tauri](https://tauri.app/start/prerequisites/).

```powershell
npm install
npm run tauri dev
```

- `npm run dev`: só a interface no navegador, com um teclado simulado e um seletor de cenários
- `cargo test --workspace --manifest-path src-tauri/Cargo.toml`: testes
- `node scripts/lancar.mjs "O que mudou"`: o app em pasta, o instalador e os arquivos da atualização, assinados com a chave do projeto

Os programas em `src-tauri/examples` falam com o teclado de verdade, e vários gravam nele. Leia o começo do arquivo antes de rodar.

O protocolo do teclado está em [docs/PROTOCOLO.md](docs/PROTOCOLO.md).

A fonte Poppins é distribuída sob a [SIL Open Font License](src/fontes/OFL.txt).
