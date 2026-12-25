import {strict as assert} from "node:assert";
import {readFile} from "node:fs/promises";
import {instantiate} from "./build/wasm32-unknown-unknown/release/bin/explorer.mjs";
const module = await readFile(new URL("./build/wasm32-unknown-unknown/release/bin/explorer.wasm",import.meta.url));
let observed;
const {exports: api, withBytes, withString, readBytes, readString} =
    await instantiate(module, {record_sum(n) { observed = n; }});
assert.equal(api.add(-17, 83), 66);
assert.equal(observed, 66);
assert.throws(() => api.add(2147483647, 1), WebAssembly.RuntimeError);
assert.equal(api.escape(0, 0, 0, 0), 96);
assert.equal(api.escape(1, 0, 2, 0), 1);
assert.equal(api.escape(3, 0, 0, 0), 0);
withString("λaλ", (p, n) => {
    assert.equal(n, 5);
    assert.equal(api.count(p, n, 0xce), 2);
    withBytes(new Uint8Array(2**20), (q, m) => assert.equal(api.count(q, m, 0), m));
    assert.equal(readString(p, n), "λaλ");
});
const bytes = new Uint8Array([0,255,0]);
assert.deepEqual(withBytes(bytes,readBytes),bytes);
assert.equal(api.tep_alloc(-1), 0);
const size = api.memory.buffer.byteLength;
for (let i = 0; i < 128; i++) withBytes(new Uint8Array(32768), () => {});
assert.equal(api.memory.buffer.byteLength,size);
console.log("Browser ABI, JS imports, traps, UTF-8, byte spans, growth and reuse passed");
