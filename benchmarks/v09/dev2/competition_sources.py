"""Matched compiler inputs. Each generator supplies an independent expected stdout."""
from pathlib import Path

SUITE = Path(__file__).resolve().parents[1]
ROOT = SUITE.parents[1]
APPS = ("search", "calc", "wordfreq", "parstats", "jsonfmt")
CASES = ("hello", "arithmetic", "scale", "flow", "generics", "modules", "packages", *APPS)


def arithmetic(lang, edits):
    """A private implementation, a public function and its caller."""
    bias = 2 if "private" in edits else 1
    changed = "signature" in edits
    factor = "factor" if changed else "2"
    args = "20, 3" if changed else "20"
    if lang == "tep":
        src = f"""fn bias() -> i32:
    return {bias}

pub fn compute(x: i32{', factor: i32' if changed else ''}) -> i32:
    return x * {factor} + bias()

fn main():
    print(compute({args}))
"""
    elif lang == "rs":
        src = f"""fn bias() -> i32 {{ {bias} }}
pub fn compute(x: i32{', factor: i32' if changed else ''}) -> i32 {{
    x * {factor} + bias()
}}
fn main() {{ println!("{{}}", compute({args})); }}
"""
    else:
        src = f"""#include <stdio.h>
static int bias(void) {{ return {bias}; }}
int compute(int x{', int factor' if changed else ''}) {{
    return x * {factor} + bias();
}}
int main(void) {{ printf("%d\\n", compute({args})); }}
"""
    return src, (60 if changed else 40) + bias


def scale(lang, n):
    """Bounded-width functions avoid making stack depth the scaling variable."""
    defs, calls = [], []
    value = 7
    for start in range(0, n, 256):
        name = f"step{start}"
        if lang == "tep":
            defs.append(f"fn {name}(x: usize) -> usize:\n    var y: usize = x")
        elif lang == "rs":
            defs.append(f"fn {name}(x: usize) -> usize {{\n    let mut y = x;")
        else:
            defs.append(f"static size_t {name}(size_t x) {{\n    size_t y = x;")
        end = "" if lang == "tep" else ";"
        for i in range(start, min(start + 256, n)):
            defs.append(f"    y = (y * 33 + {i}) % 65521{end}")
            value = (value * 33 + i) % 65521
        defs.append({"tep": "    return y\n", "rs": "    y\n}", "c": "    return y;\n}"}[lang])
        calls.append(f"    x = {name}(x){end}")
    return numeric_program(lang, defs, calls, initial=7), value


def numeric_program(lang, defs, calls, initial=0):
    header, footer = {
        "tep": (f"fn main():\n    var x: usize = {initial}", "    print(x)"),
        "rs": (f"fn main() {{\n    let mut x: usize = {initial};", '    println!("{}", x);\n}'),
        "c": (f"int main(void) {{\n    size_t x = {initial};", '    printf("%zu\\n", x);\n}'),
    }[lang]
    prefix = "#include <stdio.h>\n" if lang == "c" else ""
    return prefix + "\n".join([*defs, header, *calls, footer, ""])


def generics(lang, n, edits):
    """Return one nominal type and a bonus per instantiation. C uses macro expansion."""
    bonus = 2 if "generic" in edits else 1
    prelude = {
        "tep": f"fn pair[T](v: T) -> (T, usize):\n    return (v, {bonus})\n",
        "rs": f"fn pair<T>(v: T) -> (T, usize) {{ (v, {bonus}) }}",
        "c": "#define PAIR(T) typedef struct { T v; size_t bonus; } Pair##T; "
             "static Pair##T pair##T(T v) { return (Pair##T){v, " + str(bonus) + "}; }",
    }
    defs, calls = [prelude[lang]], []
    for i in range(n):
        t = f"Item{i}"
        if lang == "tep":
            defs.append(f"struct {t}:\n    value: usize\n")
            calls.append(f"    let (a{i}, b{i}) = pair({t}(value={i}))\n    x += a{i}.value + b{i}")
        elif lang == "rs":
            defs.append(f"struct {t} {{ value: usize }}")
            calls.append(f"    let (a{i}, b{i}) = pair({t} {{ value: {i} }});\n    x += a{i}.value + b{i};")
        else:
            defs.append(f"typedef struct {{ size_t value; }} {t};\nPAIR({t})")
            calls.append(f"    Pair{t} p{i} = pair{t}(({t}){{{i}}});\n    x += p{i}.v.value + p{i}.bonus;")
    return numeric_program(lang, defs, calls), sum(range(n)) + n * bonus


def flow(lang):
    body = {
        "tep": """    for i in 0..128:
        for j in 0..64:
            if j == 43:
                break
            if (i + j) % 5 == 0:
                continue
            if i % 3 == 1:
                x += j
            else:
                x += i""",
        "rs": """    for i in 0..128 {
        for j in 0..64 {
            if j == 43 { break; }
            if (i + j) % 5 == 0 { continue; }
            if i % 3 == 1 { x += j; } else { x += i; }
        }
    }""",
        "c": """    for (size_t i = 0; i < 128; ++i) {
        for (size_t j = 0; j < 64; ++j) {
            if (j == 43) break;
            if ((i + j) % 5 == 0) continue;
            if (i % 3 == 1) x += j; else x += i;
        }
    }""",
    }
    value = sum(j if i % 3 == 1 else i for i in range(128) for j in range(43) if (i + j) % 5)
    return numeric_program(lang, [], [body[lang]]), value


def fanout(lang, n, packages, edits):
    files, imports, calls = {}, [], []
    for i in range(n):
        name = f"helper{i}"
        delta = i + int(i == 0 and "dependency" in edits)
        path = f"{name}/src/lib" if packages else f"src/{name}"
        if lang == "tep":
            imports.append("import " + ("" if packages else "package.") + name)
            calls.append(f"    x += {name}.term({i})")
            text = f"pub fn term(v: usize) -> usize:\n    return v + {delta}\n"
        elif lang == "rs":
            if not packages:
                imports.append(f"mod {name};")
            calls.append(f"    x += {name}::term({i});")
            text = f"pub fn term(v: usize) -> usize {{ v + {delta} }}\n"
        else:
            imports.append(f"size_t {name}(size_t);")
            calls.append(f"    x += {name}({i});")
            text = f"#include <stddef.h>\nsize_t {name}(size_t v) {{ return v + {delta}; }}\n"
        files[f"{path}.{lang}"] = text
    return numeric_program(lang, imports, calls), files, n * (n - 1) + int("dependency" in edits)


def sources(case, lang, n, edits=()):
    """The package graph shape and runtime result are independent of driver choice."""
    extra = {}
    if case == "hello":
        src = {
            "tep": (ROOT / "examples/hello.tep").read_text(),
            "rs": 'fn main() { println!("Hello, world!"); }\n',
            "c": '#include <stdio.h>\nint main(void) { puts("Hello, world!"); }\n',
        }[lang]
        answer = "Hello, world!"
    elif case == "arithmetic":
        src, answer = arithmetic(lang, edits)
    elif case == "flow":
        src, answer = flow(lang)
    elif case == "generics":
        src, answer = generics(lang, n, edits)
    elif case == "scale":
        src, answer = scale(lang, n)
    elif case in ("modules", "packages"):
        src, extra, answer = fanout(lang, n, case == "packages", edits)
    elif case in APPS:
        path = ROOT / f"examples/apps/{case}/src/main.tep" if lang == "tep" else (
            SUITE / ("c" if lang == "c" else "rust") / "apps" / f"{case}.{lang}")
        src, answer = path.read_text(), None  # exercised by harness/apps.py
    else:
        raise ValueError(case)
    if "comment" in edits:
        src += "\n" + ("#" if lang == "tep" else "//") + " trailing comment λ\n"
    if "diagnostic" in edits:
        src += {"tep": "\nfn broken() -> i32:\n    return missing_value\n",
                "rs": "\nfn broken() -> i32 { missing_value }\n",
                "c": "\nint broken(void) { return missing_value; }\n"}[lang]
    root = "app/" if case == "packages" else ""
    files = {f"{root}src/main.{lang}": src, **extra}
    return files, None if answer is None else f"{answer}\n".encode()
