// The instance owns memory. All byte and string results below are copies.
// Never cache a view across a call that might grow the module's memory.
export async function instantiate(source, env = {}) {
    const bytes = source instanceof URL || typeof source === "string"
        ? await (await fetch(source)).arrayBuffer() : source;
    const result = await WebAssembly.instantiate(bytes, {env});
    const instance = result.instance ?? result;
    const {memory, tep_alloc, tep_free} = instance.exports;
    const encoder = new TextEncoder();
    const decoder = new TextDecoder("utf-8", {fatal: true});
    function readBytes(pointer, length) {
        return new Uint8Array(memory.buffer, pointer >>> 0, length).slice();
    }
    function withBytes(input, call) {
        const data = new Uint8Array(input).slice();
        const pointer = tep_alloc(data.byteLength) >>> 0;
        if (!pointer) throw new RangeError("WebAssembly allocation failed");
        try {
            new Uint8Array(memory.buffer, pointer, data.length).set(data);
            return call(pointer, data.length);
        } finally {
            tep_free(pointer);
        }
    }
    return {
        instance, exports: instance.exports, readBytes, withBytes,
        readString: (p, n) => decoder.decode(readBytes(p, n)),
        withString: (s, call) => withBytes(encoder.encode(s), call),
    };
}
