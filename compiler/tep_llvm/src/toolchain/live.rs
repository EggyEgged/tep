//! A sufficient condition for GlobalDCE to have nothing to prune. Recognize
//! only the emitter's one-line definitions, direct calls and byte strings.
//! Unrecognized globals or references keep the normal LLVM pass.
use std::collections::BTreeMap;

pub(super) fn all_live(ir: &str) -> bool {
    // Bound speculative work on large modules, which often bundle dead code.
    ir.len() <= 512 * 1024 && prove(ir).is_some()
}

fn prove(ir: &str) -> Option<()> {
    let mut lines = ir.strip_prefix("; tep native module\n")?.lines();
    let mut graph = BTreeMap::new();
    while let Some(line) = lines.next() {
        if line.starts_with("target ") || line.starts_with("declare ") || line.starts_with('!') {
            continue;
        }
        let mut edges = Vec::new();
        let name = if let Some(global) = line.strip_prefix('@') {
            let (name, _) = global.split_once(" = private unnamed_addr constant [")?;
            name.strip_prefix('s')?.parse::<usize>().ok()?;
            name
        } else {
            let header = line.strip_prefix("define ")?.strip_suffix(" {")?;
            let (_, symbol) = header.split_once(" @")?;
            let (name, _) = symbol.split_once('(')?;
            if !(header.starts_with("i32 @main(")
                || header.starts_with("internal ") && name.starts_with("tep."))
            {
                return None;
            }
            loop {
                let instruction = lines.next()?;
                if instruction == "}" {
                    break;
                }
                if instruction.contains([';', '"']) || instruction.starts_with("define ") {
                    return None;
                }
                let mut refs = instruction.split('@');
                let prefix = refs.next()?;
                if prefix.starts_with("  call ")
                    || prefix.starts_with("  %") && prefix.contains(" = call ")
                {
                    // An indirect call can mention a symbol in its arguments.
                    if prefix.contains('(') {
                        return None;
                    }
                    edges.push(refs.next()?.split_once('(')?.0);
                }
                for reference in refs {
                    let string = reference.split([',', ' ', ')']).next()?;
                    string.strip_prefix('s')?.parse::<usize>().ok()?;
                    edges.push(string);
                }
            }
            name
        };
        if graph.insert(name, edges).is_some() {
            return None;
        }
    }
    let mut pending = graph.remove("main")?;
    while let Some(name) = pending.pop() {
        if let Some(edges) = graph.remove(name) {
            pending.extend(edges);
        }
    }
    graph.is_empty().then_some(())
}

#[cfg(test)]
mod tests {
    use super::all_live;

    fn module(body: &str, extra: &str) -> String {
        format!(
            "; tep native module\n{extra}define internal i32 @tep.main() {{\n{body}\n  ret i32 0\n}}\n\
             define i32 @main(i32 %argc, ptr %argv) !dbg !1 {{\n  %status = call i32 @tep.main()\n  ret i32 %status\n}}\n"
        )
    }

    #[test]
    fn reachable_definitions_include_strings_and_recursive_calls() {
        let extra = "@s0 = private unnamed_addr constant [1 x i8] c\"\\00\", align 1\n\
                     define internal void @tep.f() {\n  call void @tep.f()\n  ret void\n}\n";
        let body = "  call void @tep_rt_text(i32 0, ptr @s0, i64 0)\n  call void @tep.f()";
        assert!(all_live(&module(body, extra)));
        assert!(!all_live(&module("  call void @tep.f()", extra)));
    }

    #[test]
    fn dead_cycles_callbacks_and_other_globals_require_llvm() {
        let cycle = "define internal void @tep.f() {\n  call void @tep.g()\n  ret void\n}\n\
                     define internal void @tep.g() {\n  call void @tep.f()\n  ret void\n}\n";
        for body in [
            "",
            "  ; call void @tep.f()",
            "  call void %callback(ptr @tep.f())",
            "  call void @external(ptr @tep.f)",
        ] {
            assert!(!all_live(&module(body, cycle)));
        }
        assert!(!all_live(&module("", "@v = private constant i32 0\n")));
        assert!(!all_live("; tep native module\n"));
    }
}
