// One fresh Node instance per sample. Module reads and instantiation are
// separate from calls, and the host verifies the scalar result of every batch.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { hrtime } from "node:process";

const [file, name, size, input, duration, expected] = process.argv.slice(2);
const n = Number(size), seed = Number(input);
const checking = duration === "check";
const start = checking ? 0n : hrtime.bigint();
const bytes = readFileSync(file);
let observed;
const { instance } = await WebAssembly.instantiate(bytes, {
    env: { record_sum(value) { observed = value; } },
});
const { add, memory, count, escape } = instance.exports;
const setup = checking ? 0 : Number(hrtime.bigint() - start);
assert.equal(add(-17, 83), 66);
assert.equal(observed, 66);
assert.throws(() => add(2147483647, 1), WebAssembly.RuntimeError);
assert.equal(count(0, 0, 0), 0);
assert.equal(escape(0, 0, 0, 0), 96);
assert.equal(escape(3, 0, 0, 0), 0);

let run;
if (name === "wasm_count") {
    // A separate host-owned page range avoids module heaps and data segments.
    const p = memory.grow(Math.ceil(n / 65536)) * 65536;
    const data = new Uint8Array(memory.buffer, p, n);
    for (let i = 0; i < n; i++) data[i] = (i * 1103515245 + seed * 12345) >>> 11;
    run = () => count(p, n, seed & 255);
} else {
    assert.equal(name, "wasm_escape");
    const x = new Float64Array(n), y = new Float64Array(n);
    for (let i = 0; i < n; i++) {
        x[i] = ((37 * i + seed) % 1024 - 512) / 256;
        y[i] = ((19 * i + seed) % 1024 - 512) / 256;
    }
    run = () => {
        let total = 0;
        for (let i = 0; i < n; i++) total += (i + 1) * escape(x[i], y[i], -0.8, 0.156);
        return total;
    };
}
const want = Number(expected);
if (checking) {
    assert.equal(run(), want);
} else {
    function batch(reps) {
        let sum = 0;
        const before = hrtime.bigint();
        for (let i = 0; i < reps; i++) sum += run();
        const elapsed = Number(hrtime.bigint() - before);
        assert.equal(sum, want * reps);
        return elapsed;
    }
    // The module's ABI checks above precede these full-data warmups.
    const first = batch(1);
    batch(64);
    const pilot = batch(32);
    const reps = Math.max(1, Math.min(1000000, Math.ceil(32e6 * Number(duration) / pilot)));
    const elapsed = batch(reps);
    console.log(JSON.stringify({setup, first, elapsed, reps}));
}
