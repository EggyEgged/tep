const el = id => document.getElementById(id)
const source = el("source"), paint = el("paint"), examples = el("examples")
const snippets = new Map([
    ["Squares", 'fn square(n: i32) -> i32:\n    return n * n\n\nfn main():\n    for i in 1..=5:\n        print(f"{i} squared is {square(i)}")\n'],
    ["Ownership", 'fn main():\n    let title = String.from("Hello, tep!")\n    let greeting = title\n    print(greeting)\n    # Uncomment to see the move diagnostic\n    # print(title)\n'],
    ["Pattern matching", 'fn main():\n    let value: Option[i32] = Some(42)\n    match value:\n        case Some(n):\n            print(n)\n        case None:\n            print("empty")\n']
])
function add(name, code) {
    if (![...examples.options].some(o => o.value === name)) examples.add(new Option(name, name))
    snippets.set(name,code)
}
snippets.forEach((code,name) => add(name,code))
for (const key of Object.keys(localStorage)) if (key.startsWith("tep:")) add(key.slice(4), localStorage[key])
function highlight() {
    paint.replaceChildren()
    const pattern = /#[^\n]*|f?"(?:[^"\\]|\\.)*"|\b(?:fn|let|var|if|else|return|for|in|struct|enum|import|pub|match|case|true|false|while|async|await|impl|trait|mut|const|test|i32|bool|usize)\b|\b\d+\b/g
    let last = 0
    for (const m of source.value.matchAll(pattern)) {
        const tag = document.createElement(m[0][0] === "#" ? "i" : /["0-9]/.test(m[0]) ? "em" : "b")
        tag.textContent = m[0]
        paint.append(source.value.slice(last,m.index), tag)
        last = m.index + m[0].length
    }
    paint.append(source.value.slice(last) + "\n")
    source.onscroll()
}
source.onscroll = () => {paint.scrollTop = source.scrollTop; paint.scrollLeft = source.scrollLeft}
source.oninput = highlight
examples.onchange = () => {source.value = snippets.get(examples.value); highlight()}
examples.onchange()
el("save").onclick = () => {
    const name = prompt("Name this snippet")?.trim()
    if (name) {
        const label = "Saved · " + name
        localStorage.setItem("tep:" + label,source.value)
        add(label,source.value)
        examples.value = label
        el("status").textContent = "Saved"
    }
}
document.documentElement.classList.toggle("dark", matchMedia("(prefers-color-scheme: dark)").matches)
el("theme").onclick = () => document.documentElement.classList.toggle("dark")
let compiler
async function request(mode) {
    if (el("run").disabled) return
    const original = source.value
    el("run").disabled = el("format").disabled = true
    el("status").textContent = "Loading compiler…"
    try {
        compiler ||= await WebAssembly.compileStreaming(fetch("tep-playground.wasm"))
    } catch (err) {
        el("diagnostics").textContent = err.message
        el("status").textContent = "Load failed"
        el("run").disabled = el("format").disabled = false
        return
    }
    const worker = new Worker("worker.js")
    el("status").textContent = "Checking…"
    const timer = setTimeout(() => finish({diagnostics:"Time limit exceeded"}),5000)
    function finish(result) {
        clearTimeout(timer)
        worker.terminate()
        if (source.value !== original) result = {diagnostics:"Source changed. Run again."}
        if (result.formatted != null) {source.value = result.formatted; highlight()}
        for (const key of ["stdout","stderr","diagnostics"]) el(key).textContent = result[key] || ""
        el("status").textContent = result.status != null ? "Exit " + result.status : result.diagnostics ? "Check diagnostics" : "Formatted"
        el("run").disabled = el("format").disabled = false
    }
    worker.onmessage = event => finish(event.data)
    worker.onerror = e => finish({diagnostics:e.message})
    worker.postMessage({compiler,mode,source:original})
}
el("run").onclick = () => request("run")
el("format").onclick = () => request("format")
source.onkeydown = e => {
    if (e.key === "Tab") {e.preventDefault(); source.setRangeText("    ",source.selectionStart,source.selectionEnd,"end"); highlight()}
    if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {e.preventDefault(); request("run")}
}
