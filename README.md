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
- Cópias de segurança da configuração do teclado (pelo cabo)

Funciona pelo cabo USB e pelo receptor 2,4 GHz. Toda mudança é gravada uma vez e lida de volta: "Gravado e conferido" só aparece depois disso.

## Instalar

Baixe o instalador na [página de versões](https://github.com/luismarcondesmed-art/akko-native/releases/latest). O instalador não tem certificado digital pago, então o Windows pode mostrar um aviso.

A partir da 0.6.0, o app avisa quando há versão nova e se atualiza quando você pede. Ao abrir, ele consulta o GitHub; é a única conexão que ele faz.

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
- `cargo test --manifest-path src-tauri/Cargo.toml`: testes
- `npm run tauri build -- --config "{\"bundle\":{\"createUpdaterArtifacts\":false}}"`: instalador sem assinatura
- `node scripts/lancar.mjs "O que mudou"`: instalador assinado e `latest.json`

Os programas em `src-tauri/examples` falam com o teclado de verdade, e vários gravam nele. Leia o começo do arquivo antes de rodar.

O protocolo do teclado está em [docs/PROTOCOLO.md](docs/PROTOCOLO.md).

A fonte Poppins é distribuída sob a [SIL Open Font License](src/fontes/OFL.txt).
