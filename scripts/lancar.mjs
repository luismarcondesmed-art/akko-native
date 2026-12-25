// Gera o instalador assinado e o `latest.json` que o atualizador lê.
//   node scripts/lancar.mjs "O que mudou"            só gera, em instaladores/<versão>
//   node scripts/lancar.mjs "O que mudou" --publicar também publica no GitHub
// A chave fica em ~/.tauri/akko-native.key, fora do repositório. Sem ela, os
// apps instalados não aceitam mais atualizações: guarde uma cópia.
import { execFileSync, execSync } from "node:child_process";
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join, resolve } from "node:path";

const [notas, publicar] = process.argv.slice(2);
if (!notas || notas.startsWith("--")) throw new Error("Diga o que mudou.");
const { version } = JSON.parse(readFileSync("package.json", "utf8"));
const REPO = "luismarcondesmed-art/akko-native";

// Os caminhos deste computador, que têm o nome da pessoa, não vão no executável.
const trocas = [[process.env.CARGO_HOME ?? join(homedir(), ".cargo"), "cargo"], [resolve("."), "akko-native"], [homedir(), "casa"]];
execSync("npm run tauri build", {
  stdio: "inherit",
  env: {
    ...process.env,
    CARGO_ENCODED_RUSTFLAGS: trocas.map(([de, para]) => `--remap-path-prefix=${de}=${para}`).join("\x1f"),
    TAURI_SIGNING_PRIVATE_KEY_PATH: join(homedir(), ".tauri", "akko-native.key"),
    TAURI_SIGNING_PRIVATE_KEY: join(homedir(), ".tauri", "akko-native.key"),
    TAURI_SIGNING_PRIVATE_KEY_PASSWORD: "",
  },
});

const usuario = homedir().split(/[\\/]/).pop();
if (readFileSync("src-tauri/target/release/akko-native.exe").includes(`Users\\${usuario}`)) throw new Error("O executável ainda cita a pasta da pessoa.");

const pasta = join("instaladores", version);
mkdirSync(pasta, { recursive: true });
// O GitHub troca espaços no nome do arquivo.
const nome = `Akko-Native_${version}_x64-setup.exe`;
const gerado = `src-tauri/target/release/bundle/nsis/Akko Native_${version}_x64-setup.exe`;
copyFileSync(gerado, join(pasta, nome));
writeFileSync(join(pasta, "latest.json"), JSON.stringify({
  version,
  notes: notas,
  pub_date: new Date().toISOString(),
  platforms: {
    "windows-x86_64": {
      signature: readFileSync(`${gerado}.sig`, "utf8"),
      url: `https://github.com/${REPO}/releases/download/v${version}/${nome}`,
    },
  },
}, null, 2));
console.log(`Pronto em ${pasta}`);

if (publicar === "--publicar") {
  execFileSync("gh", ["release", "create", `v${version}`, join(pasta, nome), join(pasta, "latest.json"), "--repo", REPO, "--title", `Akko Native ${version}`, "--notes", notas], { stdio: "inherit" });
}
