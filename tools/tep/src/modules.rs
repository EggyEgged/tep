//! Resolve project imports before signature collection. Module and item identities
//! are private to the build graph. Only explicit public exports cross a file boundary.
use super::{package::Graph, *};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use tep_frontend::ast::*;
type Exports = BTreeMap<String, String>;

pub struct Unit {
    pub db: Sources,
    pub module: Module,
    pub config: Config,
    pub tests: Vec<(String, String)>,
}
struct Loader<'a> {
    graph: Option<&'a Graph>,
    unit: Unit,
    active: BTreeSet<PathBuf>,
    loaded: BTreeMap<PathBuf, Exports>,
    tests: bool,
}
pub fn load(
    file: &Path,
    graph: Option<&Graph>,
    tests: bool,
    options: &Common,
) -> Result<Option<Unit>> {
    let mut loader = Loader {
        graph,
        unit: Unit {
            db: Sources::default(),
            module: Module::default(),
            config: Config::default(),
            tests: vec![],
        },
        active: BTreeSet::new(),
        loaded: BTreeMap::new(),
        tests,
    };
    let root = graph.map(|g| g.root.clone()).unwrap_or_default();
    if let Some(g) = graph {
        loader.unit.config.layer = g.node().layer;
        loader.unit.config.executable = file == g.root.join("src/main.tep");
    }
    let path = file.canonicalize()?;
    match loader.visit(&root, &path, true) {
        Ok(_) => Ok(Some(loader.unit)),
        Err(errors) => {
            for d in errors {
                options.diagnostic(&loader.unit.db, &d)
            }
            Ok(None)
        }
    }
}
impl Loader<'_> {
    fn visit(&mut self, root: &Path, file: &Path, top: bool) -> Result<Exports, Vec<Diagnostic>> {
        if let Some(done) = self.loaded.get(file) {
            return Ok(done.clone());
        }
        let bytes = fs::read(file).map_err(|err| {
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
        let db = &mut self.unit.db;
        let id = db.add_bytes(file, bytes).map_err(|e| vec![e])?;
        let (module, errors) = tep_frontend::parser::frontend(&db[id]);
        if !errors.is_empty() {
            return Err(errors);
        }
        self.active.insert(file.into());
        let mut names = Exports::new();
        let mut exports = Exports::new();
        let mut seen = BTreeSet::new();
        for mut item in module.items {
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
                    if matches!(dotted(path).as_str(), "std.fs" | "core.ptr" | "core.slice") => {}
                ItemKind::Import(path) => {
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
                                target = Some(candidate)
                            } else if i == path.len() - 1 {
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
                    let target = target.canonicalize().map_err(|e| {
                        vec![Diagnostic::new(
                            "E0201",
                            span,
                            format!("cannot load module: {e}"),
                        )]
                    })?;
                    if self.active.contains(&target) || self.active.len() >= 64 {
                        return Err(vec![Diagnostic::new(
                            "E0201",
                            span,
                            "cyclic or too deep module import",
                        )]);
                    }
                    let public = self.visit(&dir, &target, false)?;
                    let imported = if let Some(member) = member {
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
                ItemKind::Test(body) if self.tests && top => {
                    let key = format!("__test{}", self.unit.tests.len());
                    if self.unit.tests.iter().any(|(label, _)| label == &n) {
                        return Err(vec![Diagnostic::new("E0202", span, "duplicate test label")]);
                    }
                    self.unit.tests.push((n, key.clone()));
                    item.name.kind = key;
                    item.kind = ItemKind::Function(Function {
                        args: vec![],
                        output: Type::unit(span),
                        body: Some(body.clone()),
                        unsafe_: false,
                        abi: None,
                    });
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
