import { readFile } from "node:fs/promises";
import assert from "node:assert/strict";

const bytes = await readFile(process.argv[2] ?? "target/demo/wasm.wasm");
const { instance } = await WebAssembly.instantiate(bytes);
for (let value = 0; value < 256; value++) {
    assert.equal(instance.exports.quantize(value), Math.floor(value / 64) * 85);
}
console.log("256 grayscale inputs passed");
