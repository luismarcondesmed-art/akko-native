// Gera o app em pasta, o instalador e o que o atualizador lê.
//   node scripts/lancar.mjs "O que mudou"            só gera, em instaladores/<versão>
//   node scripts/lancar.mjs "O que mudou" --publicar também publica no GitHub
// A versão vem do package.json. Se nada mudou em src-tauri desde a última versão gerada
// aqui, os executáveis dela são reaproveitados, e quem atualiza baixa só a interface.
// A chave fica em ~/.tauri/akko-native.key, fora do repositório. Sem ela, os
// apps instalados não aceitam mais atualizações: guarde uma cópia.
import { execFileSync, execSync } from "node:child_process";
import { createHash } from "node:crypto";
import { copyFileSync, cpSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join, resolve } from "node:path";
import { gzipSync } from "node:zlib";

const [notas, publicar] = process.argv.slice(2);
if (!notas || notas.startsWith("--")) throw new Error("Diga o que mudou.");
const { version } = JSON.parse(readFileSync("package.json", "utf8"));
const REPO = "luismarcondesmed-art/akko-native";
const EXECUTAVEIS = ["akko-native.exe", "akko-ajudante.exe"];
const PACOTE = "src-tauri/target/pacote";
const CHAVE = join(homedir(), ".tauri", "akko-native.key");
const saida = join("instaladores", version);
const pasta = join(saida, "pasta");

// Os caminhos deste computador, que têm o nome da pessoa, não vão no executável.
const trocas = [[process.env.CARGO_HOME ?? join(homedir(), ".cargo"), "cargo"], [resolve("."), "akko-native"], [homedir(), "casa"]];
const env = {
  ...process.env,
  CARGO_ENCODED_RUSTFLAGS: trocas.map(([de, para]) => `--remap-path-prefix=${de}=${para}`).join("\x1f"),
  TAURI_SIGNING_PRIVATE_KEY: CHAVE,
  TAURI_SIGNING_PRIVATE_KEY_PASSWORD: "",
};
const rodar = (comando) => execSync(comando, { stdio: "inherit", env });
const resumo = (b) => createHash("sha256").update(b).digest("hex");

/** Muda com qualquer arquivo de que os executáveis dependem. */
function motor() {
  const arquivos = execSync("git ls-files -co --exclude-standard src-tauri", { encoding: "utf8" }).trim().split("\n").sort();
  return resumo(arquivos.map((a) => `${a} ${resumo(readFileSync(a))}`).join("\n"));
}

rodar("npm run build");
const atual = motor();
const anterior = existsSync("instaladores") && readdirSync("instaladores")
  .map((v) => join("instaladores", v))
  .find((p) => existsSync(join(p, "motor.txt")) && readFileSync(join(p, "motor.txt"), "utf8") === atual);
rmSync(PACOTE, { recursive: true, force: true });
mkdirSync(PACOTE, { recursive: true });
if (anterior) {
  console.log(`Executáveis de ${anterior}`);
  for (const e of EXECUTAVEIS) copyFileSync(join(anterior, "pasta", e), join(PACOTE, e));
} else {
  rodar("cargo build --release --manifest-path src-tauri/Cargo.toml -p akko-ajudante");
  rodar("npm run tauri -- build --no-bundle --config src-tauri/tauri.pasta.conf.json");
  copyFileSync("src-tauri/target/release/akko-ajudante.exe", join(PACOTE, "akko-ajudante.exe"));
  // A mesma marca que o Tauri põe ao empacotar: a lista precisa do arquivo como é instalado.
  const app = readFileSync("src-tauri/target/release/akko-native.exe");
  const marca = app.indexOf("__TAURI_BUNDLE_TYPE_VAR_UNK");
  if (marca >= 0) app.write("NSS", marca + "__TAURI_BUNDLE_TYPE_VAR_".length, "latin1");
  writeFileSync(join(PACOTE, "akko-native.exe"), app);
}
cpSync("dist", join(PACOTE, "interface"), { recursive: true });

const usuario = homedir().split(/[\\/]/).pop();
for (const e of EXECUTAVEIS) if (readFileSync(join(PACOTE, e)).includes(`Users\\${usuario}`)) throw new Error(`${e} ainda cita a pasta da pessoa.`);

rmSync(saida, { recursive: true, force: true });
const partes = join(saida, "arquivos");
mkdirSync(partes, { recursive: true });
const nomes = readdirSync(PACOTE, { recursive: true, withFileTypes: true }).filter((e) => e.isFile())
  .map((e) => join(e.parentPath, e.name).replaceAll("\\", "/").slice(PACOTE.length + 1)).sort();
const arquivos = nomes.map((caminho) => {
  const conteudo = readFileSync(join(PACOTE, caminho));
  const comprimido = gzipSync(conteudo, { level: 9 });
  writeFileSync(join(partes, `${caminho.replaceAll("/", "_")}.gz`), comprimido);
  return { caminho, sha256: resumo(conteudo), tamanho: conteudo.length, baixar: comprimido.length };
});
writeFileSync(join(PACOTE, "arquivos.json"), JSON.stringify({ versao: version, arquivos }, null, 1));
execSync(`npm run tauri -- signer sign "${resolve(PACOTE, "arquivos.json")}"`, { env: { ...process.env, TAURI_SIGNING_PRIVATE_KEY_PATH: CHAVE, TAURI_SIGNING_PRIVATE_KEY_PASSWORD: "" } });
for (const a of ["arquivos.json", "arquivos.json.sig"]) copyFileSync(join(PACOTE, a), join(partes, a));

// O empacotador parte do executável desta pasta.
copyFileSync(join(PACOTE, "akko-native.exe"), "src-tauri/target/release/akko-native.exe");
rodar("npm run tauri -- bundle --bundles nsis --config src-tauri/tauri.pasta.conf.json --config src-tauri/tauri.instalador.conf.json");
cpSync(PACOTE, pasta, { recursive: true });

// O GitHub troca espaços no nome do arquivo.
const nome = `Akko-Native_${version}_x64-setup.exe`;
const gerado = `src-tauri/target/release/bundle/nsis/Akko Native_${version}_x64-setup.exe`;
copyFileSync(gerado, join(saida, nome));
// Os apps até a 0.7 só conhecem este, e baixam o instalador inteiro.
writeFileSync(join(saida, "latest.json"), JSON.stringify({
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
// Por último: só uma versão gerada até o fim serve de base para outra.
writeFileSync(join(saida, "motor.txt"), atual);
console.log(`Pronto em ${saida}`);

if (publicar === "--publicar") {
  const todos = [join(saida, nome), ...readdirSync(partes).map((a) => join(partes, a)), join(saida, "latest.json")];
  execFileSync("gh", ["release", "create", `v${version}`, ...todos, "--repo", REPO, "--title", `Akko Native ${version}`, "--notes", notas], { stdio: "inherit" });
}
