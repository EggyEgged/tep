// A single-use WASI host. Only an input buffer and two output buffers are visible.
async function evaluate(bytes, mode, source) {
    const input = new TextEncoder().encode(mode + "\n" + source)
    if (input.length > 65535) throw Error("Source exceeds 64 KiB")
    let memory, cursor = 0, size = 0
    const output = [null, [], []]
    const view = () => new DataView(memory.buffer)
    function transfer(fd, vectors, count, result, read) {
        if (read ? fd !== 0 : fd !== 1 && fd !== 2) return 8
        let total = 0
        for (let i = 0; i < count; ++i) {
            const addr = view().getUint32(vectors + i * 8, true)
            const len = view().getUint32(vectors + i * 8 + 4, true)
            const buffer = new Uint8Array(memory.buffer, addr, len)
            if (read) {
                const piece = input.subarray(cursor, cursor + len)
                buffer.set(piece)
                cursor += piece.length
                total += piece.length
            } else {
                if ((size += len) > 1048576) throw Error("Output exceeds 1 MiB")
                output[fd].push(buffer.slice())
                total += len
            }
        }
        view().setUint32(result, total, true)
        return 0
    }
    const loaded = await WebAssembly.instantiate(bytes, {wasi_snapshot_preview1: {
        environ_sizes_get(a, b) { view().setUint32(a, 0, true); view().setUint32(b, 0, true); return 0 },
        environ_get() {return 0},
        clock_time_get(id, precision, result) {view().setBigUint64(result, 0n, true); return 0},
        fd_read: (...args) => transfer(...args, true),
        fd_write: (...args) => transfer(...args, false),
        proc_exit(code) {throw Error("Compiler exited with status " + code)}
    }})
    const instance = loaded.instance || loaded
    memory = instance.exports.memory
    instance.exports._start()
    return JSON.parse(await new Blob(output[1]).text())
}
if (typeof module !== "undefined") module.exports = evaluate
else self.onmessage = async ({data}) => {
    try {
        self.postMessage(await evaluate(data.compiler, data.mode, data.source))
    } catch (e) {self.postMessage({diagnostics: String(e)})}
}
