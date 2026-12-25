# Akko Native

Aplicativo para Windows que configura o teclado **Akko 5087 V3** mecânico, sem o site e sem o IOT Manager.

![Tela principal do Akko Native](docs/imagens/teclado.png)

> Projeto não oficial, sem ligação com a Akko. As marcas pertencem aos seus donos. Use por sua conta e risco.

## O que ele faz

- Luz das teclas e luz lateral: efeito, cor, brilho e velocidade
- Troca de teclas, combinações e funções de mídia, por perfil
- Perfis 1 a 4, tempo até dormir e resposta das teclas (debounce)
- Teste de teclas e bateria
- Cópias de segurança da configuração do teclado (pelo cabo)

Funciona pelo cabo USB e pelo receptor 2,4 GHz. Toda mudança é gravada uma vez e lida de volta: "Gravado e conferido" só aparece depois disso.

## Limites

- **Só o 5087 V3 com ID 3095.** Qualquer outro modelo é reconhecido e deixado em paz.
- **Receptor em hub USB:** em alguns hubs, como o de certos monitores, o receptor se desconecta quando o app fala com ele. O app para de tentar nessa porta. Ligue o receptor direto no computador ou use o cabo.
- **Ainda faltam:** macros, atalhos com Fn, cor por tecla e restaurar uma cópia. A lista completa está em [docs/INVENTARIO.md](docs/INVENTARIO.md).
- O app não atualiza o firmware do teclado.

## Desenvolver

Precisa de Windows, [Node.js](https://nodejs.org), [Rust](https://rustup.rs) e dos [requisitos do Tauri](https://tauri.app/start/prerequisites/).

```powershell
npm install
npm run tauri dev
```

- `npm run dev`: só a interface no navegador, com um teclado simulado e um seletor de cenários
- `cargo test --manifest-path src-tauri/Cargo.toml`: testes
- `npm run tauri build`: instalador

Os programas em `src-tauri/examples` falam com o teclado de verdade, e vários gravam nele. Leia o começo do arquivo antes de rodar.

O protocolo do teclado está em [docs/PROTOCOLO.md](docs/PROTOCOLO.md).

A fonte Poppins é distribuída sob a [SIL Open Font License](src/fontes/OFL.txt).
