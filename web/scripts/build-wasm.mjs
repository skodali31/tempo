// Builds the tempo-web crate for WebAssembly and writes the JavaScript bindings into
// src/wasm, where the page imports them. Needs the wasm32-unknown-unknown Rust target
// and wasm-bindgen-cli at the same version as the crate's wasm-bindgen.
import { execFileSync } from "node:child_process";
import { statSync } from "node:fs";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../..", import.meta.url));
const out = fileURLToPath(new URL("../src/wasm", import.meta.url));
const run = (cmd, args) => execFileSync(cmd, args, { cwd: root, stdio: "inherit" });

run("cargo", ["build", "--release", "--target", "wasm32-unknown-unknown", "-p", "tempo-web"]);
const wasm = `${root}target/wasm32-unknown-unknown/release/tempo_web.wasm`;
run("wasm-bindgen", ["--target", "web", "--out-dir", out, wasm]);
const kb = (path) => (statSync(path).size / 1024).toFixed(0);
console.log(`tempo_web_bg.wasm: ${kb(`${out}/tempo_web_bg.wasm`)} KB`);
