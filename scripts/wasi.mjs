// Run a WASI Preview 1 command. Only expose a directory if explicitly granted.
import {readFile} from "node:fs/promises";
import {WASI} from "node:wasi";

const args = process.argv.slice(2);
const preopens = {};
if (args[0] === "--dir") {
    args.shift();
    preopens["."] = args.shift();
}
if (!args.length) throw new Error("usage: node scripts/wasi.mjs [--dir DIR] FILE.wasm [ARGS...]");
const wasi = new WASI({version: "preview1", args, env: {}, preopens});
const {instance} = await WebAssembly.instantiate(await readFile(args[0]), wasi.getImportObject());
process.exitCode = wasi.start(instance);
