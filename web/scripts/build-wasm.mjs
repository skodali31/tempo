// Builds the tempo-web crate for WebAssembly and writes the JavaScript bindings into
// src/wasm, where the page imports them. Needs the wasm32-unknown-unknown Rust target
// and wasm-bindgen-cli at the same version as the crate's wasm-bindgen.
import { execFileSync } from "node:child_process";
import { existsSync, statSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../..", import.meta.url));
const out = fileURLToPath(new URL("../src/wasm", import.meta.url));
const run = (cmd, args) => execFileSync(cmd, args, { cwd: root, stdio: "inherit" });

// `cargo install` puts programs in ~/.cargo/bin, which isn't always on the PATH.
const cargoBin = join(process.env.CARGO_HOME ?? join(homedir(), ".cargo"), "bin");
const tool = (name) => (existsSync(join(cargoBin, name)) ? join(cargoBin, name) : name);

run(tool("cargo"), ["build", "--release", "--target", "wasm32-unknown-unknown", "-p", "tempo-web"]);
const wasm = `${root}target/wasm32-unknown-unknown/release/tempo_web.wasm`;
try {
  run(tool("wasm-bindgen"), ["--target", "web", "--out-dir", out, wasm]);
} catch (e) {
  if (e.code !== "ENOENT") throw e;
  console.error("wasm-bindgen isn't installed. Install it with:");
  console.error("  cargo install wasm-bindgen-cli --version 0.2.130");
  process.exit(1);
}
const kb = (path) => (statSync(path).size / 1024).toFixed(0);
console.log(`tempo_web_bg.wasm: ${kb(`${out}/tempo_web_bg.wasm`)} KB`);
