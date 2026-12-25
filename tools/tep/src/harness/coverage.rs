//! Function coverage of the actual native test binary. Each emitted user
//! function writes its ordinal to stderr once, even with concurrent callers.
use super::*;
use std::collections::BTreeSet;
#[derive(Default)]
pub struct Coverage {
    names: Vec<String>,
    hits: BTreeSet<usize>,
}
impl Coverage {
    pub fn instrument(
        &mut self,
        ir: &str,
        program: &tep_compiler::Program,
        db: &Sources,
    ) -> String {
        let mut out = String::new();
        let mut pending = None;
        let mut storage = String::new();
        for line in ir.lines() {
            if line.starts_with("define ")
                && let Some((_, call)) = line.split_once("@tep.")
                && let Some((name, _)) = call.split_once('(')
                && let Some(sig) = program.world.functions.get(name)
                && !name.starts_with("__test")
                && !program.world.config.library_files.contains(&sig.span.file)
                && program.world.config.packages.get(&sig.span.file) == Some(&0)
            {
                let src = &db[sig.span.file];
                let key = format!(
                    "{}:{} {name}",
                    src.path.display(),
                    src.line(sig.span.start) + 1
                );
                let n = self.names.len();
                self.names.push(key);
                pending = Some(n);
            }
            out.push_str(line);
            out.push('\n');
            if line == "entry:"
                && let Some(n) = pending.take()
            {
                let msg = format!("tep-coverage-{n}");
                let len = msg.len();
                storage.push_str(&format!("@hit{n} = internal global i8 0\n@msg{n} = private constant [{len} x i8] c\"{msg}\"\n"));
                out.push_str(&format!("  %was = atomicrmw xchg ptr @hit{n}, i8 1 monotonic\n  %first = icmp eq i8 %was, 0\n  br i1 %first, label %report, label %resume\nreport:\n  call void @tep_rt_text(i32 1, ptr @msg{n}, i64 {len})\n  br label %resume\nresume:\n"));
            }
        }
        if !ir.contains("declare void @tep_rt_text(") {
            out.push_str("declare void @tep_rt_text(i32, ptr, i64)\n")
        }
        out.push_str(&storage);
        out
    }
    pub fn collect(&mut self, stderr: &str) {
        for line in stderr.lines() {
            if let Some(id) = line
                .strip_prefix("tep-coverage-")
                .and_then(|s| s.parse::<usize>().ok())
                && id < self.names.len()
            {
                self.hits.insert(id);
            }
        }
    }
    pub fn report(&self) -> serde_json::Value {
        let all: BTreeSet<_> = self.names.iter().collect();
        let hit: BTreeSet<_> = self.hits.iter().map(|&id| &self.names[id]).collect();
        serde_json::json!({"covered":hit.len(),"total":all.len(),"missed":all.difference(&hit).collect::<Vec<_>>()})
    }
}
