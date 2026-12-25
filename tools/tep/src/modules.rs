//! Resolve project imports before signature collection. Module and item identities
//! are private to the build graph. Only explicit public exports cross a file boundary.
use super::{package::Graph, *};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use tep_frontend::FileId;
use tep_frontend::ast::*;
type Exports = BTreeMap<String, String>;

fn cached_library(module: &str, source: &str) -> Result<Module, Vec<Diagnostic>> {
    let _phase = tep_frontend::profile::scope("library_syntax");
    static CACHE: OnceLock<Mutex<BTreeMap<String, Module>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(BTreeMap::new()));
    if let Ok(guard) = cache.lock()
        && let Some(parsed) = guard.get(module)
    {
        return Ok(parsed.clone());
    }
    let src = tep_frontend::Source::new(
        0,
        format!("library/{}.tep", module.replace('.', "/")),
        source,
    );
    let (parsed, errors) = tep_frontend::parser::frontend(&src);
    if !errors.is_empty() {
        return Err(errors);
    }
    if let Ok(mut guard) = cache.lock() {
        guard.insert(module.to_owned(), parsed.clone());
    }
    Ok(parsed)
}

fn remap_module(module: &mut Module, file: FileId) {
    for item in &mut module.items {
        remap_item(item, file);
    }
}
fn remap_item(item: &mut Item, file: FileId) {
    item.span.file = file;
    item.name.span.file = file;
    for attr in &mut item.attrs {
        attr.name.span.file = file;
    }
    for g in &mut item.params {
        g.name.span.file = file;
        for b in &mut g.bounds {
            remap_ty(b, file);
        }
    }
    match &mut item.kind {
        ItemKind::Import(path) => {
            for p in path {
                p.span.file = file;
            }
        }
        ItemKind::Constant(ty, expr) => {
            remap_ty(ty, file);
            remap_expr(expr, file);
        }
        ItemKind::Alias(ty) => remap_ty(ty, file),
        ItemKind::Struct(fields) => {
            for f in fields {
                f.name.span.file = file;
                remap_ty(&mut f.ty, file);
                if let Some(e) = &mut f.default {
                    remap_expr(e, file);
                }
            }
        }
        ItemKind::Enum(variants) => {
            for v in variants {
                v.name.span.file = file;
                for f in &mut v.fields {
                    remap_ty(f, file);
                }
            }
        }
        ItemKind::Function(func) => {
            for (n, t) in &mut func.args {
                n.span.file = file;
                remap_ty(t, file);
            }
            for default in func.defaults.iter_mut().flatten() {
                remap_expr(default, file);
            }
            remap_ty(&mut func.output, file);
            if let Some(body) = &mut func.body {
                remap_block(body.make_mut(), file);
            }
        }
        ItemKind::Test(block) => remap_block(block, file),
        ItemKind::Trait(items) => {
            for i in items {
                remap_item(i, file);
            }
        }
        ItemKind::Associated(ty) => {
            if let Some(ty) = ty {
                remap_ty(ty, file);
            }
        }
        ItemKind::Impl {
            interface,
            target,
            members,
        } => {
            if let Some(iface) = interface {
                remap_ty(iface, file);
            }
            remap_ty(target, file);
            for m in members {
                remap_item(m, file);
            }
        }
    }
}
fn remap_ty(ty: &mut Type, file: FileId) {
    ty.span.file = file;
    match &mut ty.kind {
        TypeKind::Path(path, args) => {
            for p in path {
                p.span.file = file;
            }
            for a in args {
                remap_ty(a, file);
            }
        }
        TypeKind::Binding(name, inner) => {
            name.span.file = file;
            remap_ty(inner, file);
        }
        TypeKind::Ref(_, _, inner) | TypeKind::Raw(_, inner) | TypeKind::Dyn(inner) => {
            remap_ty(inner, file);
        }
        TypeKind::Array(inner, len) => {
            remap_ty(inner, file);
            if let Some(n) = len {
                n.span.file = file;
            }
        }
        TypeKind::Tuple(ts) => {
            for t in ts {
                remap_ty(t, file);
            }
        }
        TypeKind::Function(args, ret) => {
            for a in args {
                remap_ty(a, file);
            }
            remap_ty(ret, file);
        }
        TypeKind::Lifetime(_) | TypeKind::Never => {}
    }
}
fn remap_block(block: &mut Block, file: FileId) {
    for stmt in block {
        stmt.span.file = file;
        match &mut stmt.kind {
            StmtKind::Bind { pat, ty, value, .. } => {
                remap_pat(pat, file);
                if let Some(ty) = ty {
                    remap_ty(ty, file);
                }
                remap_expr(value, file);
            }
            StmtKind::Assign(lhs, _, rhs) => {
                remap_expr(lhs, file);
                remap_expr(rhs, file);
            }
            StmtKind::Expr(e) | StmtKind::Return(Some(e)) => remap_expr(e, file),
            StmtKind::Return(None) | StmtKind::Break | StmtKind::Continue | StmtKind::Pass => {}
            StmtKind::If(branches, other) => {
                for (cond, body) in branches {
                    remap_expr(cond, file);
                    remap_block(body, file);
                }
                if let Some(body) = other {
                    remap_block(body, file);
                }
            }
            StmtKind::While(cond, body) => {
                remap_expr(cond, file);
                remap_block(body, file);
            }
            StmtKind::For(pat, iter, body) => {
                remap_pat(pat, file);
                remap_expr(iter, file);
                remap_block(body, file);
            }
            StmtKind::Match(expr, cases) => {
                remap_expr(expr, file);
                for c in cases {
                    remap_pat(&mut c.pat, file);
                    if let Some(g) = &mut c.guard {
                        remap_expr(g, file);
                    }
                    remap_block(&mut c.body, file);
                }
            }
            StmtKind::Unsafe(body) => remap_block(body, file),
        }
    }
}
fn remap_pat(pat: &mut Pattern, file: FileId) {
    pat.span.file = file;
    match &mut pat.kind {
        PatKind::Path(path, args) => {
            for p in path {
                p.span.file = file;
            }
            if let Some(args) = args {
                for a in args {
                    remap_pat(a, file);
                }
            }
        }
        PatKind::Record(path, fields, _) => {
            for p in path {
                p.span.file = file;
            }
            for (n, p) in fields {
                n.span.file = file;
                remap_pat(p, file);
            }
        }
        PatKind::Sequence(ps, _) | PatKind::Tuple(ps) | PatKind::Or(ps) => {
            for p in ps {
                remap_pat(p, file);
            }
        }
        PatKind::At(n, p) => {
            n.span.file = file;
            remap_pat(p, file);
        }
        PatKind::Range(..) | PatKind::Wild | PatKind::Bind(_) | PatKind::Lit(_) => {}
    }
}
fn remap_expr(expr: &mut Expr, file: FileId) {
    expr.span.file = file;
    match &mut expr.kind {
        ExprKind::List(xs) | ExprKind::Tuple(xs) => {
            for x in xs {
                remap_expr(x, file);
            }
        }
        ExprKind::Repeat(x, n) => {
            n.span.file = file;
            remap_expr(x, file);
        }
        ExprKind::Unary(_, x) | ExprKind::Try(x) | ExprKind::Await(x) => remap_expr(x, file),
        ExprKind::Match(subj, cases) => {
            remap_expr(subj, file);
            for c in cases {
                remap_pat(&mut c.pat, file);
                if let Some(g) = &mut c.guard {
                    remap_expr(g, file);
                }
                remap_block(&mut c.body, file);
            }
        }
        ExprKind::Format(items) => {
            for item in items {
                if let FormatItem::Expr(e, _) = item {
                    remap_expr(e, file);
                }
            }
        }
        ExprKind::Binary(_, a, b) | ExprKind::Index(a, b) => {
            remap_expr(a, file);
            remap_expr(b, file);
        }
        ExprKind::Call(callee, args) => {
            remap_expr(callee, file);
            for (n, a) in args {
                if let Some(n) = n {
                    n.span.file = file;
                }
                remap_expr(a, file);
            }
        }
        ExprKind::Field(base, name) => {
            remap_expr(base, file);
            name.span.file = file;
        }
        ExprKind::Closure(_, params, body) => {
            for p in params {
                p.span.file = file;
            }
            remap_expr(body, file);
        }
        ExprKind::Name(_) | ExprKind::Lit(_) => {}
    }
}

pub struct Unit {
    // Keep lexical paths as well as the canonical source table. A symlink
    // may be retargeted, or a module may appear and shadow an imported item.
    pub probes: BTreeMap<PathBuf, Option<PathBuf>>,
    pub layouts: BTreeMap<FileId, String>,
    pub db: Sources,
    pub module: Module,
    pub config: Config,
    pub tests: Vec<(String, String, harness::Policy)>,
}
struct Loader<'a> {
    graph: Option<&'a Graph>,
    overlays: &'a BTreeMap<PathBuf, String>,
    unit: Unit,
    active: BTreeSet<PathBuf>,
    loaded: BTreeMap<PathBuf, Exports>,
    bundled: BTreeMap<String, Exports>,
    packages: BTreeMap<PathBuf, usize>,
    tests: bool,
}
pub fn load(
    file: &Path,
    graph: Option<&Graph>,
    tests: bool,
    options: &Common,
) -> Result<Option<Unit>> {
    let config = options.config()?;
    let (unit, errors) = configured_snapshot(file, graph, tests, &BTreeMap::new(), config)?;
    for d in &errors {
        options.diagnostic(&unit.db, d)
    }
    Ok(errors.is_empty().then_some(unit))
}

pub fn snapshot(
    file: &Path,
    graph: Option<&Graph>,
    tests: bool,
    overlays: &BTreeMap<PathBuf, String>,
) -> Result<(Unit, Vec<Diagnostic>)> {
    let mut config = Config::default();
    if let Some(g) = graph {
        let platform = package::settings(Some(&g.root), g.target)?;
        config = config
            .with_target(g.target)
            .with_cpu(platform.cpu.as_deref())
            .map_err(anyhow::Error::msg)?;
        config.cfg.extend(platform.cfg);
    }
    configured_snapshot(file, graph, tests, overlays, config)
}
fn configured_snapshot(
    file: &Path,
    graph: Option<&Graph>,
    tests: bool,
    overlays: &BTreeMap<PathBuf, String>,
    config: Config,
) -> Result<(Unit, Vec<Diagnostic>)> {
    let _phase = tep_frontend::profile::scope("modules");
    let board_heap = config.freestanding && config.layer == tep_compiler::Layer::Alloc;
    let mut loader = Loader {
        overlays,
        graph,
        unit: Unit {
            probes: BTreeMap::new(),
            layouts: BTreeMap::new(),
            db: Sources::default(),
            module: Module::default(),
            config,
            tests: vec![],
        },
        active: BTreeSet::new(),
        loaded: BTreeMap::new(),
        bundled: BTreeMap::new(),
        packages: BTreeMap::new(),
        tests,
    };
    let root = graph.map(|g| g.root.clone()).unwrap_or_default();
    if let Some(g) = graph {
        loader.unit.config.layer = g.node().layer;
        loader.unit.config.executable = file == g.root.join("src/main.tep");
    }
    if loader.unit.config.target.os == "unknown" {
        loader.unit.config.executable = false;
    }
    if loader.unit.config.freestanding {
        loader.unit.config.layer = if board_heap {
            tep_compiler::Layer::Alloc
        } else {
            tep_compiler::Layer::Core
        };
        loader.unit.config.executable = false;
    }
    let path = if overlays.contains_key(file) {
        file.to_path_buf()
    } else {
        file.canonicalize()?
    };
    if graph.is_some() {
        loader
            .unit
            .probes
            .insert(file.to_owned(), Some(path.clone()));
    }
    let errors = loader.visit(&root, &path, true).err().unwrap_or_default();
    Ok((loader.unit, errors))
}
impl Loader<'_> {
    // Bundled sources use ordinary ASTs, module-local identities and
    // visibility checks. Register real source snapshots for diagnostics.
    fn library(&mut self, module: &str, source: &str) -> Result<Exports, Vec<Diagnostic>> {
        if let Some(done) = self.bundled.get(module) {
            return Ok(done.clone());
        }
        let mut parsed = cached_library(module, source)?;
        let id = self
            .unit
            .db
            .add(format!("library/{}.tep", module.replace('.', "/")), source);
        remap_module(&mut parsed, id);
        let mut names = Exports::new();
        let mut exports = Exports::new();
        for mut item in parsed.items {
            if !self.unit.config.enabled(&item) {
                continue;
            }
            if !matches!(item.kind, ItemKind::Impl { .. } | ItemKind::Import(_)) {
                let n = item.name.kind.clone();
                // An imported C declaration names its external symbol verbatim.
                let key = if matches!(&item.kind,ItemKind::Function(f) if f.abi.is_some() && f.body.is_none())
                {
                    n.clone()
                } else {
                    format!("__lib{id}_{n}")
                };
                names.insert(n.clone(), key.clone());
                if item.public {
                    exports.insert(n, key.clone());
                }
                item.name.kind = key;
            }
            self.unit.module.items.push(item);
        }
        if matches!(module, "std.fs" | "std.io" | "std.path") {
            names.insert("host".into(), "__stream".into());
        }
        if module == "std.io" {
            let fs = self.library("std.fs", include_str!("../../../library/std/fs.tep"))?;
            for (n, key) in fs {
                names.insert(format!("fs.{n}"), key);
            }
        }
        if module == "std.json" {
            let codec =
                self.library("std.codec", include_str!("../../../library/std/codec.tep"))?;
            for (n, key) in codec {
                names.insert(format!("codec.{n}"), key);
            }
        }
        if module == "std.process" {
            names.insert("host".into(), "__process".into());
        }
        if module == "std.thread" {
            names.insert("host".into(), "__thread".into());
        }
        if module == "std.par" {
            names.insert("host".into(), "__par".into());
        }
        if module == "std.sync" {
            names.insert("host".into(), "__sync".into());
        }
        if module == "std.task" {
            names.insert("host".into(), "__task".into());
        }
        if module == "std.channel" {
            names.insert("host".into(), "__chan".into());
            let sync = self.library("std.sync", include_str!("../../../library/std/sync.tep"))?;
            for (n, key) in sync {
                names.insert(format!("sync.{n}"), key);
            }
        }
        if module == "std.net" {
            names.insert("host".into(), "__net".into());
        }
        if module == "std.tls" {
            names.insert("host".into(), "__tls".into());
        }
        if matches!(module, "std.net" | "std.tls" | "std.fs" | "std.process") {
            names.insert("aio".into(), "__async_io".into());
            let task = self.library("std.task", include_str!("../../../library/std/task.tep"))?;
            for (n, key) in task {
                names.insert(format!("task.{n}"), key);
            }
        }
        if module == "std.http" {
            let net = self.library("std.net", include_str!("../../../library/std/net.tep"))?;
            for (n, key) in net {
                names.insert(format!("net.{n}"), key);
            }
            let tls = self.library("std.tls", include_str!("../../../library/std/tls.tep"))?;
            for (n, key) in tls {
                names.insert(format!("tls.{n}"), key);
            }
            let task = self.library("std.task", include_str!("../../../library/std/task.tep"))?;
            for (n, key) in task {
                names.insert(format!("task.{n}"), key);
            }
            let sync = self.library("std.sync", include_str!("../../../library/std/sync.tep"))?;
            for (n, key) in sync {
                names.insert(format!("sync.{n}"), key);
            }
        }
        if module == "std.ffi" {
            let cffi = self.library("core.ffi", include_str!("../../../library/core/ffi.tep"))?;
            for (n, key) in cffi {
                names.insert(n, key);
            }
        }
        self.unit.config.names.insert(id, names);
        self.unit.config.library_files.insert(id);
        if module == "std.time" {
            self.unit
                .config
                .names
                .get_mut(&id)
                .unwrap()
                .insert("host".into(), "__time".into());
        }
        self.bundled.insert(module.into(), exports.clone());
        Ok(exports)
    }
    fn import_target(
        &mut self,
        root: &Path,
        path: &[Name],
        span: tep_frontend::Span,
    ) -> Result<(PathBuf, PathBuf, Option<String>), Vec<Diagnostic>> {
        let Some(graph) = self.graph else {
            return Err(vec![Diagnostic::new(
                "E0201",
                span,
                "unknown library import in file mode",
            )]);
        };
        let first = &path[0].kind;
        let mut member = None;
        let (dir, target) = if first == "package" {
            let mut base = root.join("src");
            let mut target = None;
            for (i, part) in path.iter().enumerate().skip(1) {
                base.push(&part.kind);
                let candidate = base.with_extension("tep");
                if candidate.is_file() {
                    if let Ok(actual) = candidate.canonicalize() {
                        self.unit.probes.insert(candidate.clone(), Some(actual));
                    }
                    target = Some(candidate)
                } else if i == path.len() - 1 {
                    self.unit.probes.insert(candidate, None);
                    member = Some(part.kind.clone())
                } else {
                    return Err(vec![Diagnostic::new(
                        "E0201",
                        span,
                        "missing intermediate module",
                    )]);
                }
            }
            (
                root.to_path_buf(),
                target.ok_or_else(|| {
                    vec![Diagnostic::new("E0201", span, "cannot find package module")]
                })?,
            )
        } else {
            let node = &graph.nodes[root];
            let dir = if first == &node.name {
                root.to_path_buf()
            } else {
                node.deps
                    .get(first)
                    .ok_or_else(|| {
                        vec![Diagnostic::new(
                            "E0201",
                            span,
                            format!("unknown dependency '{first}'"),
                        )]
                    })?
                    .clone()
            };
            if path.len() > 1 {
                member = Some(dotted(&path[1..].to_vec()))
            }
            let file = dir.join("src/lib.tep");
            (dir, file)
        };
        let requested = target;
        let target = requested.canonicalize().map_err(|e| {
            vec![Diagnostic::new(
                "E0201",
                span,
                format!("cannot load module: {e}"),
            )]
        })?;
        self.unit.probes.insert(requested, Some(target.clone()));
        if self.active.contains(&target) || self.active.len() >= 64 {
            return Err(vec![Diagnostic::new(
                "E0201",
                span,
                "cyclic or too deep module import",
            )]);
        }
        Ok((dir, target, member))
    }

    // Resolve the macro namespace before parsing ordinary declarations.
    // The normal module loader still owns cycle, visibility and target checks.
    fn parse_module(&mut self, root: &Path, id: FileId) -> Result<Module, Vec<Diagnostic>> {
        use tep_frontend::parser::{MacroScope, macro_imports, parse_recording};
        // A watch or LSP process can revisit one module many times. Reuse
        // only unexpanded syntax, before any cfg pruning or name resolution.
        // File IDs are part of the key because spans embed the ID.
        type Modules = BTreeMap<(FileId, PathBuf), (blake3::Hash, Module)>;
        static PARSED: OnceLock<Mutex<Modules>> = OnceLock::new();
        let cache = PARSED.get_or_init(Default::default);
        let src = &self.unit.db[id];
        let key = (id, src.path.clone());
        let digest = {
            let _phase = tep_frontend::profile::scope("source_hash");
            blake3::hash(src.text.as_bytes())
        };
        if let Ok(entries) = cache.lock()
            && let Some((hash, parsed)) = entries.get(&key)
            && *hash == digest
        {
            tep_frontend::profile::count("parse_hit", 1);
            return Ok(parsed.clone());
        }
        tep_frontend::profile::count("parse_miss", 1);
        let (tokens, errors) = lex(&self.unit.db[id]);
        if !errors.is_empty() {
            return Err(errors);
        }
        if let Some(key) = cache::layout_key(src, &tokens, digest) {
            self.unit.layouts.insert(id, key);
        }
        let mut scope = MacroScope::default();
        for mut item in macro_imports(&self.unit.db[id], &tokens) {
            if let Some(g) = self.graph
                && !g.nodes[root].select(&mut item)
            {
                continue;
            }
            if !self.unit.config.enabled(&item) {
                continue;
            }
            let ItemKind::Import(path) = &item.kind else {
                continue;
            };
            let (dir, target, member) = self.import_target(root, path, item.name.span)?;
            let Some(name) = member else { continue };
            self.visit(&dir, &target, false)?;
            let source = self
                .unit
                .db
                .0
                .iter()
                .find(|s| s.path == target)
                .expect("visited source");
            scope
                .import(source, &name, &item.name)
                .map_err(|e| vec![e])?;
        }
        let src = &mut self.unit.db.0[id];
        src.macros = scope;
        let (module, errors) = parse_recording(src, &tokens);
        if !errors.is_empty() {
            return Err(errors);
        }
        if src.text.len() <= 128 * 1024
            && !tokens
                .iter()
                .any(|t| matches!(t.raw.as_str(), "macro" | "!"))
            && let Ok(mut entries) = cache.lock()
        {
            if entries.len() >= 128 {
                entries.clear()
            }
            entries.insert(key, (digest, module.clone()));
        }
        Ok(module)
    }

    fn visit(&mut self, root: &Path, file: &Path, top: bool) -> Result<Exports, Vec<Diagnostic>> {
        if let Some(done) = self.loaded.get(file) {
            return Ok(done.clone());
        }
        let read = tep_frontend::profile::scope("read");
        let bytes = self
            .overlays
            .get(file)
            .map_or_else(|| fs::read(file), |s| Ok(s.as_bytes().to_vec()))
            .map_err(|err| {
                let file_id = self.unit.db.add(file, "");
                vec![Diagnostic::new(
                    "E0201",
                    tep_frontend::Span {
                        file: file_id,
                        ..Default::default()
                    },
                    format!("{}: {err}", file.display()),
                )]
            })?;
        drop(read);
        let db = &mut self.unit.db;
        let id = db.add_bytes(file, bytes).map_err(|e| vec![e])?;
        let next = self.packages.len();
        let package = *self.packages.entry(root.to_path_buf()).or_insert(next);
        self.unit.config.packages.insert(id, package);
        self.active.insert(file.into());
        let module = self.parse_module(root, id)?;
        let mut names = Exports::new();
        let mut exports = Exports::new();
        let mut seen = BTreeSet::new();
        for mut item in module.items {
            if let Some(g) = self.graph
                && !g.nodes[root].select(&mut item)
            {
                continue;
            }
            if !self.unit.config.enabled(&item) {
                continue;
            }
            let n = item.name.kind.clone();
            let span = item.name.span;
            if !matches!(item.kind, ItemKind::Impl { .. } | ItemKind::Test(_))
                && (!seen.insert(n.clone()) || tep_compiler::types::Ty::primitive(&n).is_some())
            {
                return Err(vec![Diagnostic::new(
                    "E0202",
                    span,
                    format!("duplicate or reserved name '{n}'"),
                )]);
            }
            match &item.kind {
                ItemKind::Import(path)
                    if matches!(
                        dotted(path).as_str(),
                        "std.fs"
                            | "std.io"
                            | "std.env"
                            | "core.ptr"
                            | "core.slice"
                            | "core.arch"
                            | "core.arch.x86_64"
                            | "core.bytes"
                            | "core.comptime"
                            | "core.reflect"
                            | "core.simd"
                    ) =>
                {
                    let module = dotted(path);
                    let source = match module.as_str() {
                        "core.reflect" => Some(include_str!("../../../library/core/reflect.tep")),
                        "core.simd" => Some(include_str!("../../../library/core/simd.tep")),
                        "std.fs" => Some(include_str!("../../../library/std/fs.tep")),
                        "std.io" => Some(include_str!("../../../library/std/io.tep")),
                        _ => None,
                    };
                    if let Some(src) = source {
                        for (member, key) in self.library(&module, src)? {
                            names.insert(format!("{n}.{member}"), key);
                        }
                    }
                }
                ItemKind::Import(path)
                    if matches!(
                        dotted(path).as_str(),
                        "core.ffi" | "core.mmio" | "core.buffer"
                    ) =>
                {
                    let module = dotted(path);
                    let source = match module.as_str() {
                        "core.mmio" => include_str!("../../../library/core/mmio.tep"),
                        "core.buffer" => include_str!("../../../library/core/buffer.tep"),
                        _ => include_str!("../../../library/core/ffi.tep"),
                    };
                    let public = self.library(&module, source)?;
                    for (member, key) in public {
                        let alias = format!("{n}.{member}");
                        if item.public {
                            exports.insert(alias.clone(), key.clone());
                        }
                        names.insert(alias, key);
                    }
                    continue;
                }
                ItemKind::Import(path) => {
                    let import = dotted(path);
                    let (module, member) = import.rsplit_once('.').unwrap_or(("", ""));
                    let hosted = match import.as_str() {
                        "std.dynamic" => {
                            if !matches!(self.unit.config.target.os, "linux" | "macos" | "windows")
                            {
                                return Err(vec![Diagnostic::new(
                                    "E0622",
                                    span,
                                    format!(
                                        "{} has no dynamic loader",
                                        self.unit.config.target.triple
                                    ),
                                )]);
                            }
                            Some(include_str!("../../../library/std/dynamic.tep"))
                        }
                        "std.memory" => Some(include_str!("../../../library/std/memory.tep")),
                        "std.path" => Some(include_str!("../../../library/std/path.tep")),
                        "std.ffi" => Some(include_str!("../../../library/std/ffi.tep")),
                        "std.process" => Some(include_str!("../../../library/std/process.tep")),
                        "std.thread" => Some(include_str!("../../../library/std/thread.tep")),
                        "std.par" => Some(include_str!("../../../library/std/par.tep")),
                        "std.sync" => Some(include_str!("../../../library/std/sync.tep")),
                        "std.task" => Some(include_str!("../../../library/std/task.tep")),
                        "std.channel" => Some(include_str!("../../../library/std/channel.tep")),
                        "std.net" => Some(include_str!("../../../library/std/net.tep")),
                        "std.tls" => Some(include_str!("../../../library/std/tls.tep")),
                        "std.http" => Some(include_str!("../../../library/std/http.tep")),
                        "std.codec" => Some(include_str!("../../../library/std/codec.tep")),
                        "std.json" => Some(include_str!("../../../library/std/json.tep")),
                        "std.csv" => Some(include_str!("../../../library/std/csv.tep")),
                        "std.time" => Some(include_str!("../../../library/std/time.tep")),
                        "std.math" => Some(include_str!("../../../library/std/math.tep")),
                        "std.random" => Some(include_str!("../../../library/std/random.tep")),
                        _ => None,
                    };
                    if let Some(source) = hosted {
                        if self.unit.config.layer < tep_compiler::Layer::Std {
                            return Err(vec![Diagnostic::new(
                                "E0701",
                                span,
                                format!("{import} requires std"),
                            )]);
                        }
                        let mut public = self.library(&import, source)?;
                        if import == "std.math" {
                            for &(method, symbol, _) in tep_compiler::mir::MATH {
                                public.insert(method.into(), format!("__libm.{symbol}"));
                            }
                        }
                        for (member, key) in public {
                            let alias = format!("{n}.{member}");
                            if item.public {
                                exports.insert(alias.clone(), key.clone());
                            }
                            names.insert(alias, key);
                        }
                        continue;
                    }
                    if module == "alloc.collections" {
                        if self.unit.config.layer < tep_compiler::Layer::Alloc {
                            return Err(vec![Diagnostic::new(
                                "E0701",
                                span,
                                "collections require alloc",
                            )]);
                        }
                        let public = self.library(
                            module,
                            include_str!("../../../library/alloc/collections.tep"),
                        )?;
                        let key = public.get(member).ok_or_else(|| {
                            vec![Diagnostic::new(
                                "E0210",
                                span,
                                format!("unknown collection '{member}'"),
                            )]
                        })?;
                        names.insert(n.clone(), key.clone());
                        if item.public {
                            exports.insert(n, key.clone());
                        }
                        continue;
                    }
                    let (dir, target, member) = self.import_target(root, path, span)?;
                    let public = self.visit(&dir, &target, false)?;
                    let imported = if let Some(member) = member {
                        if !public.contains_key(&member)
                            && self
                                .unit
                                .db
                                .0
                                .iter()
                                .any(|src| src.path == target && src.macros.exported(&member))
                        {
                            if item.public {
                                return Err(vec![Diagnostic::new(
                                    "E0111",
                                    span,
                                    "macro re-exports are not supported",
                                )]);
                            }
                            continue;
                        }
                        let key = public.get(&member).ok_or_else(|| {
                            vec![Diagnostic::new(
                                "E0210",
                                span,
                                format!("'{member}' is not exported"),
                            )]
                        })?;
                        BTreeMap::from([(n, key.clone())])
                    } else {
                        public
                            .into_iter()
                            .map(|(name, key)| (format!("{n}.{name}"), key))
                            .collect()
                    };
                    if item.public {
                        exports.extend(imported.clone())
                    }
                    names.extend(imported);
                    continue;
                }
                ItemKind::Test(body) if self.tests && package == 0 => {
                    let src_root = root.join("src");
                    let src_canon = src_root.canonicalize().unwrap_or(src_root);
                    let is_entry_target = !top
                        && file.strip_prefix(&src_canon).is_ok_and(|rel| {
                            rel == Path::new("lib.tep") || rel == Path::new("main.tep")
                        });
                    if is_entry_target {
                        continue;
                    }
                    let label = if top {
                        n.clone()
                    } else {
                        let rel = file
                            .strip_prefix(&src_canon)
                            .or_else(|_| {
                                let root_canon =
                                    root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
                                file.strip_prefix(root_canon)
                            })
                            .unwrap_or(file);
                        let module = rel
                            .with_extension("")
                            .components()
                            .map(|c| c.as_os_str().to_string_lossy().into_owned())
                            .collect::<Vec<_>>()
                            .join(".");
                        format!("{module}::{n}")
                    };
                    let policy = harness::Policy::parse(&item)?;
                    for (label, body) in harness::expand(&item, &label, body)? {
                        let key = format!("__test{}", self.unit.tests.len());
                        if self
                            .unit
                            .tests
                            .iter()
                            .any(|(existing, _, _)| existing == &label)
                        {
                            return Err(vec![Diagnostic::new(
                                "E0202",
                                span,
                                "duplicate test label",
                            )]);
                        }
                        self.unit.tests.push((label, key.clone(), policy));
                        let mut test = item.clone();
                        test.name.kind = key;
                        test.attrs.clear();
                        test.kind = ItemKind::Function(Function {
                            defaults: vec![],
                            rest: false,
                            args: vec![],
                            output: Type::unit(span),
                            body: Some(body.into()),
                            unsafe_: false,
                            async_: false,
                            abi: None,
                        });
                        self.unit.module.items.push(test);
                    }
                    continue;
                }
                ItemKind::Test(_) | ItemKind::Impl { .. } => {}
                _ => {
                    if self.graph.is_some()
                        && !(top && n == "main")
                        && !matches!(&item.kind,ItemKind::Function(f) if f.body.is_none())
                    {
                        let key = format!("__m{id}_{n}");
                        names.insert(n.clone(), key.clone());
                        item.name.kind = key;
                    }
                    if item.public {
                        exports.insert(n, item.name.kind.clone());
                    }
                }
            }
            self.unit.module.items.push(item);
        }
        self.unit.config.names.insert(id, names);
        self.loaded.insert(file.into(), exports.clone());
        self.active.remove(file);
        Ok(exports)
    }
}
