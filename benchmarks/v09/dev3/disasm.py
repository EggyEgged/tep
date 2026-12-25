"""Static loop excerpts from the final linked x86-64 compute binaries."""
import re
import subprocess


def inspect_function(binary, symbol, start, size):
    text = subprocess.check_output(["objdump", "-d", "-M", "intel", "--no-show-raw-insn",
                                    "--disassemble=" + symbol, binary], text=True)
    instructions = [(int(a, 16), code.strip()) for a, code in
                    re.findall(r"^\s*([a-f0-9]+):\s+(.+)$", text, re.MULTILINE)]
    offsets = {pc: i for i, (pc, _) in enumerate(instructions)}
    # Static changes before the first control transfer, excluding the return address.
    pushes, subtract = 0, 0
    for _, code in instructions:
        if code.startswith(("j", "call", "ret")):
            break
        if code.startswith("push "):
            pushes += 1
        match = re.fullmatch(r"sub\s+rsp,(0x[\da-f]+)", code)
        if match:
            subtract += int(match[1], 16)
    info = dict(symbol=symbol, address=start, size=size, prologue_bytes=8*pushes+subtract)
    loops = []
    for i, (pc, code) in enumerate(instructions):
        jump = re.match(r"j\w+\s+([a-f0-9]+)\b", code)
        if not jump:
            continue
        target = int(jump[1], 16)
        if target not in offsets or not 0 < i - offsets[target] <= 64:
            continue
        part = instructions[offsets[target]:i+1]
        end = instructions[i+1][0] if i+1 < len(instructions) else start+size
        lines = "\n".join(f"{addr:5x}  {op}" for addr, op in part)
        loops.append(dict(**info, begin=target, bytes=end-target, instructions=len(part), code=lines))
    return loops


def capture(binary):
    """Find compact backwards branches with characteristic packed operations."""
    symbols = subprocess.check_output(["nm", "-nS", "--defined-only", binary], text=True)
    excerpts = {}
    for line in symbols.splitlines():
        parts = line.split()
        if len(parts) != 4 or parts[3] not in ("compute", "tep.doubles"):
            continue
        symbol = parts[3]
        loops = inspect_function(binary, symbol, int(parts[0], 16), int(parts[1], 16))
        for loop in loops:
            code = loop["code"]
            if symbol == "tep.doubles":
                if re.search(r"\bv?cvtdq2pd\b", code):
                    excerpts["construction"] = loop
                    break
                if re.search(r"\bv?cvtsi2sd\b", code):
                    excerpts.setdefault("construction", loop)
            elif re.search(r"\bv?addpd\b", code) and re.search(r"\bv?movup[ds]\s+[XYZ]MMWORD", code):
                excerpts.setdefault("vector_add", loop)
            elif (re.search(r"\bv?pshufd\s+.+,0x39", code) and
                  re.search(r"\bv?pmul(udq|ld)\b", code) and re.search(r"\bv?paddd\b", code)):
                excerpts.setdefault("simd_u32x4", loop)
    return excerpts
