//! Declaration collection and signature resolution happen before any body is checked.
use crate::{
    data::{Definition, type_params},
    types::*,
};
mod alias;
mod associated;
mod regions;
pub(crate) use regions::DEREF_STEP;
pub type Regions = BTreeMap<Vec<usize>, String>;
use std::collections::BTreeMap;
use tep_frontend::{DResult, Diagnostic, Span, ast::*};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Layer {
    Core,
    Alloc,
    #[default]
    Std,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    pub cfg: std::collections::BTreeSet<String>,
    pub layer: Layer,
    pub target: crate::target::Target,
    pub cpu: Option<String>,
    pub pointer_width: u8,
    pub executable: bool,
    pub freestanding: bool,
    pub tests: bool,
    pub packages: BTreeMap<usize, usize>,
    pub library_files: std::collections::BTreeSet<usize>,
    pub names: BTreeMap<usize, BTreeMap<String, String>>,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            cfg: Default::default(),
            layer: Layer::Std,
            target: crate::target::TARGETS[0],
            cpu: None,
            pointer_width: crate::target::TARGETS[0].pointer_width,
            executable: true,
            freestanding: false,
            tests: false,
            packages: BTreeMap::new(),
            library_files: Default::default(),
            names: BTreeMap::new(),
        }
    }
}

impl Config {
    pub fn with_target(mut self, target: crate::target::Target) -> Self {
        self.target = target;
        self.cpu = None;
        self.pointer_width = target.pointer_width;
        self.freestanding = target.os == "none";
        self
    }

    pub fn with_cpu(mut self, cpu: Option<&str>) -> Result<Self, String> {
        if let Some(cpu) = cpu
            && !self.target.supports_cpu(cpu)
        {
            return Err(format!(
                "unsupported target CPU '{cpu}' for '{}'",
                self.target.triple
            ));
        }
        self.cpu = cpu.map(str::to_owned);
        Ok(self)
    }

    pub fn flag(&self, key: &str) -> bool {
        if let (Some(cpu), Some(feature)) =
            (self.cpu.as_deref(), key.strip_prefix("target_feature="))
            && self.target.cpu_feature(cpu, feature)
        {
            return true;
        }
        if key.starts_with("target_") {
            self.target.flag(key)
        } else {
            self.cfg.contains(key)
        }
    }

    pub fn enabled(&self, item: &Item) -> bool {
        item.attr("cfg").is_none_or(|key| self.flag(key))
            && item.attr("cfg_not").is_none_or(|key| !self.flag(key))
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct Signature {
    pub args: Vec<Ty>,
    pub output: Ty,
    pub span: Span,
    pub unsafe_: bool,
    pub async_: bool,
    pub export: Option<String>,
    pub import: Option<String>,
    pub inputs: Vec<Regions>,
    pub result_life: Regions,
    pub params: Substitution,
}
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct World {
    #[serde(skip)]
    pub config: Config,
    #[serde(skip)]
    pub(crate) prevalidated: bool,
    pub traits: crate::traits::Traits,
    pub items: BTreeMap<String, Item>,
    pub functions: BTreeMap<String, Signature>,
    pub intrinsics: BTreeMap<(usize, String), String>,

    pub defs: BTreeMap<String, Definition>,
    pub methods: BTreeMap<String, Ty>,
    /// Populated only by specialization of compiler-supplied Vec methods.
    #[serde(skip)]
    pub integer_vectors: BTreeMap<String, (&'static str, crate::types::Int)>,
    pub(crate) builtin_methods: std::collections::BTreeSet<String>,
    data_ready: bool,
    pub(crate) signatures_ready: bool,
}
impl World {
    pub fn canonical(&self, name: &str, span: Span) -> String {
        if let Some(names) = self.config.names.get(&span.file) {
            let mut end = name.len();
            loop {
                if let Some(resolved) = names.get(&name[..end]) {
                    return format!("{resolved}{}", &name[end..]);
                }
                let Some(dot) = name[..end].rfind('.') else {
                    break;
                };
                end = dot;
            }
        }
        name.to_owned()
    }
    pub fn collect(mut module: Module, config: Config) -> DResult<Self> {
        let _phase = tep_frontend::profile::scope("resolution");
        let mut world = if let Some(mut base) = super::prelude::load(&module, &config) {
            base.config = config;
            base.prevalidated = true;
            base.signatures_ready = false;
            base.data_ready = false;
            base
        } else {
            Self {
                prevalidated: false,
                config,
                traits: Default::default(),
                items: BTreeMap::new(),
                functions: BTreeMap::new(),
                intrinsics: BTreeMap::new(),

                defs: BTreeMap::new(),
                methods: BTreeMap::new(),
                integer_vectors: BTreeMap::new(),
                builtin_methods: Default::default(),
                data_ready: false,
                signatures_ready: false,
            }
        };
        world.normalize_interfaces(&mut module)?;
        let mut tests = BTreeMap::new();
        let mut impls = vec![];
        // Earlier checkpoints allowed local factory traits named Default.
        // Don't attach any implicit implementations to a user declaration.
        let shadows_default = module
            .items
            .iter()
            .any(|candidate| candidate.name.kind == "Default" && world.config.enabled(candidate));
        let outcomes = if world.prevalidated {
            None
        } else {
            Some(world.prelude_items(shadows_default))
        };
        for item in module.items {
            if !world.config.enabled(&item) {
                continue;
            }
            let name = item.name.kind.clone();
            if let ItemKind::Import(path) = &item.kind
                && matches!(
                    dotted(path).as_str(),
                    "core.ptr"
                        | "core.slice"
                        | "core.arch"
                        | "core.arch.x86_64"
                        | "core.bytes"
                        | "core.comptime"
                        | "core.reflect"
                        | "core.simd"
                )
            {
                world
                    .intrinsics
                    .insert((item.span.file, name), dotted(path));
                continue;
            }
            if let ItemKind::Import(path) = &item.kind
                && matches!(dotted(path).as_str(), "std.fs" | "std.io" | "std.env")
            {
                let module = dotted(path);
                world.require(Layer::Std, item.span, &module)?;
                if module == "std.io" {
                    world
                        .config
                        .names
                        .entry(item.span.file)
                        .or_default()
                        .insert(format!("{name}.Error"), "IoError".into());
                }
                if world
                    .intrinsics
                    .insert((item.span.file, name), module)
                    .is_some()
                {
                    return Err(Diagnostic::new(
                        "E0202",
                        item.span,
                        "duplicate standard library import",
                    ));
                }
                continue;
            }
            if matches!(item.kind, ItemKind::Impl { .. }) {
                impls.push(item);
                continue;
            }
            if let ItemKind::Test(_) = &item.kind {
                if let Some(previous) = tests.insert(name.clone(), item.name.span) {
                    return Err(
                        Diagnostic::new("E0202", item.name.span, "duplicate test label")
                            .label(previous, "previous test here"),
                    );
                }
                if !world.config.tests {
                    continue;
                }
            }
            if Ty::primitive(&name).is_some()
                || matches!(
                    name.as_str(),
                    "String" | "Vec" | "Box" | "VecIntoIter" | "IoError"
                )
            {
                return Err(Diagnostic::new(
                    "E0202",
                    item.name.span,
                    "cannot redefine a primitive type",
                ));
            }
            if let Some(old) = world.items.get(&name) {
                return Err(duplicate(&item.name, old.name.span));
            }
            world.items.insert(name, item);
        }
        world.alias_bounds()?;
        world.associated_constants(&mut impls)?;
        world.collect_data()?;
        world.data_ready = true;
        if let Some(outcomes) = outcomes {
            world.prelude_methods(shadows_default, outcomes)?;
        }
        world.collect_methods(impls, false)?;
        world.contracts()?;
        world.validate_records()?;
        for (name, item) in &world.items {
            if world.prevalidated && world.functions.contains_key(name) {
                continue;
            }
            let signature = match &item.kind {
                ItemKind::Function(f) => {
                    if item.attr("const").is_some()
                        && (f.rest || f.defaults.iter().any(Option::is_some))
                    {
                        return Err(Diagnostic::unsupported(
                            item.span,
                            "defaults or rest parameters on const functions",
                        ));
                    }
                    let mut params = Substitution::new();
                    for p in type_params(item)? {
                        if p == "Self" || name == "main" {
                            return Err(Diagnostic::new(
                                "E0301",
                                item.name.span,
                                "invalid type parameter on this declaration",
                            ));
                        }
                        params.insert(p.clone(), Ty::Param(format!("{name}::{p}")));
                    }
                    if let Some(target) = world.methods.get(name) {
                        params.insert("Self".into(), target.substitute(&params));
                    }
                    for (key, ty) in params.clone() {
                        if let Ty::Param(p) = ty
                            && let Some(fields) = world.traits.projections.get(&p)
                        {
                            for (field, ty) in fields {
                                params.insert(format!("{key}.{field}"), ty.clone());
                            }
                        }
                    }
                    if let Some(assoc) = world.traits.method_types.get(name) {
                        for (field, ty) in assoc {
                            params.insert(format!("Self.{field}"), ty.substitute(&params));
                        }
                    }
                    let args = f
                        .args
                        .iter()
                        .map(|(_, t)| world.value_with(t, &params))
                        .collect::<DResult<Vec<_>>>()?;
                    let output = world.value_with(&f.output, &params)?;
                    let (inputs, result_life) = world.regions(item, f, &args, &output)?;
                    let mut sig = Signature {
                        args,
                        output,
                        span: item.name.span,
                        unsafe_: f.unsafe_,
                        async_: f.async_,
                        export: None,
                        import: None,
                        inputs,
                        result_life,
                        params,
                    };
                    world.validate_abi(item, f, &mut sig)?;
                    sig
                }
                ItemKind::Trait(_) | ItemKind::Enum(_) | ItemKind::Struct(_) => continue,
                ItemKind::Constant(..) => continue,
                ItemKind::Alias(t) => {
                    let mut env = Substitution::new();
                    for n in type_params(item)? {
                        env.insert(n.clone(), Ty::Param(format!("{name}::{n}")));
                    }
                    world.resolve_ty(t, &env)?;
                    continue;
                }
                _ => return Err(Diagnostic::unsupported(item.name.span, "this declaration")),
            };
            world.functions.insert(name.clone(), signature);
        }
        world.signatures_ready = true;
        for (name, item) in &world.items {
            if matches!(item.kind, ItemKind::Constant(..)) {
                world.constant(name, item.span)?;
            }
        }
        world.validate_platform()?;
        if world.config.executable {
            let Some(sig) = world.functions.get("main") else {
                let span = world
                    .items
                    .values()
                    .next()
                    .map(|i| i.name.span)
                    .unwrap_or_default();
                return Err(
                    Diagnostic::new("E0201", span, "missing root function 'main'")
                        .help("add 'fn main():' and an indented body"),
                );
            };
            if !sig.args.is_empty()
                || (!matches!(sig.output, Ty::Unit | Ty::I32)
                    && sig.output != Ty::result(Ty::Unit, Ty::adt("IoError", vec![])))
                || sig.unsafe_
                || sig.export.is_some()
            {
                return Err(Diagnostic::new(
                    "E0301",
                    sig.span,
                    "invalid entry point, expected main returning (), i32 or Result[(), io.Error]",
                ));
            }
        }
        Ok(world)
    }
    fn prelude_items(&mut self, shadows_default: bool) -> Module {
        let _phase = tep_frontend::profile::scope("prelude_items");
        let prelude = tep_frontend::Source::new(
            0,
            "core/prelude.tep",
            include_str!("../../../library/core/prelude.tep"),
        );
        let (prelude, errors) = tep_frontend::parser::frontend(&prelude);
        assert!(errors.is_empty(), "invalid embedded prelude {errors:?}");
        for item in prelude.items {
            if item.name.kind == "Default" && shadows_default {
                continue;
            }
            if self.config.layer == Layer::Core
                && matches!(item.name.kind.as_str(), "Display" | "Debug")
            {
                continue;
            }
            self.items.insert(item.name.kind.clone(), item);
        }
        let core = tep_frontend::Source::new(
            0,
            "core/text.tep",
            include_str!("../../../library/core/text.tep"),
        );
        let (core, errors) = tep_frontend::parser::frontend(&core);
        assert!(
            errors.is_empty(),
            "invalid embedded core text module {errors:?}"
        );
        for mut item in core.items {
            item.name.kind = format!("__core.{}", item.name.kind);
            self.items.insert(item.name.kind.clone(), item);
        }
        if self.config.layer >= Layer::Alloc {
            let src = tep_frontend::Source::new(
                0,
                "core/strings.tep",
                include_str!("../../../library/core/strings.tep"),
            );
            let (strings, errors) = tep_frontend::parser::frontend(&src);
            assert!(errors.is_empty(), "invalid core string methods {errors:?}");
            for mut item in strings.items {
                item.name.kind = format!("__core.{}", item.name.kind);
                self.items.insert(item.name.kind.clone(), item);
            }
        }
        let outcomes = tep_frontend::Source::new(
            0,
            "core/outcomes.tep",
            include_str!("../../../library/core/outcomes.tep"),
        );
        let (outcomes, errors) = tep_frontend::parser::frontend(&outcomes);
        assert!(errors.is_empty(), "invalid core outcomes {errors:?}");

        outcomes
    }
    fn prelude_methods(&mut self, shadows_default: bool, outcomes: Module) -> DResult<()> {
        let _phase = tep_frontend::profile::scope("prelude_methods");
        let source = tep_frontend::Source::new(
            0,
            "core/scalar.tep",
            include_str!("../../../library/core/scalar.tep"),
        );
        let (mut scalar, errors) = tep_frontend::parser::frontend(&source);
        assert!(errors.is_empty(), "invalid scalar methods {errors:?}");
        if shadows_default {
            scalar.items.retain(|item| {
                !matches!(&item.kind,
                ItemKind::Impl { interface: Some(t), .. }
                    if matches!(&t.kind, TypeKind::Path(p, _) if dotted(p) == "Default"))
            });
        }
        self.collect_methods(scalar.items, true)?;
        if self.config.layer >= Layer::Alloc {
            let source = tep_frontend::Source::new(
                0,
                "alloc/vec.tep",
                include_str!("../../../library/alloc/vec.tep"),
            );
            let (vec_impls, errors) = tep_frontend::parser::frontend(&source);
            assert!(errors.is_empty(), "invalid vector methods {errors:?}");
            self.collect_methods(vec_impls.items, true)?;
        }
        self.collect_methods(outcomes.items, true)?;
        self.builtin_methods.extend(self.methods.keys().cloned());
        Ok(())
    }
    fn validate_platform(&self) -> DResult<()> {
        let mut symbols = std::collections::BTreeSet::new();
        for (name, sig) in &self.functions {
            let Some(item) = self.items.get(name) else {
                continue;
            };
            if item.attr("section").is_some() && (!self.config.freestanding || !sig.unsafe_) {
                return Err(Diagnostic::new(
                    "E0611",
                    sig.span,
                    "linker section placement requires a freestanding target and an unsafe function",
                ));
            }
            if let Some(section) = item.attr("section")
                && (!section.starts_with('.')
                    || section.len() < 2
                    || !section
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)))
            {
                return Err(Diagnostic::new(
                    "E0611",
                    sig.span,
                    "expected a section such as '.text.start'",
                ));
            }
            if let Some(symbol) = item.attr("interrupt") {
                if !self.config.freestanding || !sig.args.is_empty() || sig.output != Ty::Unit {
                    return Err(Diagnostic::new(
                        "E0611",
                        sig.span,
                        "interrupt handlers require a freestanding target and 'pub unsafe fn name()'",
                    ));
                }
                if !matches!(self.config.target.arch, "x86_64" | "arm" | "riscv64") {
                    return Err(Diagnostic::new(
                        "E0611",
                        sig.span,
                        "this target requires an assembly exception entry stub",
                    )
                    .help(
                        "save the exception context in startup code and call an exported C handler",
                    ));
                }
                if !tep_frontend::lexer::valid_name(symbol)
                    || symbol.starts_with("tep_rt_")
                    || !symbols.insert(symbol)
                    || self
                        .functions
                        .values()
                        .any(|f| f.export.as_deref().or(f.import.as_deref()) == Some(symbol))
                {
                    return Err(Diagnostic::new(
                        "E0611",
                        sig.span,
                        "invalid or duplicate interrupt symbol",
                    ));
                }
            }
        }
        Ok(())
    }
    pub fn ensure_sized(&self, ty: &Ty, span: Span) -> DResult<()> {
        if self.opaque(ty) {
            return Err(Diagnostic::new(
                "E0610",
                span,
                format!("opaque C type '{ty}' requires a raw pointer"),
            )
            .help("use *const or *mut and delegate access to the foreign library"));
        }
        if !ty.sized() {
            return Err(Diagnostic::new(
                "E0301",
                span,
                format!("unsized value '{ty}' needs indirection"),
            )
            .help(format!("try '&{ty}'")));
        }
        Ok(())
    }
    pub fn value_with(&self, t: &Type, params: &Substitution) -> DResult<Ty> {
        let ty = self.resolve_ty(t, params)?;
        self.ensure_sized(&ty, t.span)?;
        Ok(ty)
    }
    pub fn value_ty(&self, t: &Type) -> DResult<Ty> {
        self.value_with(t, &Substitution::new())
    }
    /// Elided shared callable results retain every possible input loan.
    /// Neither side may have deeper, independently stored regions.
    pub(crate) fn shared_fn_result(&self, inputs: &[Ty], output: &Ty) -> bool {
        let shared = |t: &Ty| matches!(t, Ty::Ref(false, inner) if !self.has_ref(inner));
        shared(output)
            && inputs.iter().any(shared)
            && inputs.iter().all(|t| shared(t) || !self.has_ref(t))
    }

    pub fn ty(&self, t: &Type) -> DResult<Ty> {
        self.resolve_ty(t, &Substitution::new())
    }
    pub fn resolve_ty(&self, t: &Type, params: &Substitution) -> DResult<Ty> {
        self.ty_inner(t, params, &mut vec![])
    }
    pub(crate) fn array_length(&self, n: &Name, stack: &mut Vec<String>) -> DResult<usize> {
        let length = if let Some(value) = parse_uint(&n.kind) {
            value
        } else {
            let key = self.canonical(&n.kind, n.span);
            let (ty, value) = self.constant_in(&key, n.span, stack)?;
            let crate::constants::Value::Scalar(crate::mir::Constant::Int(value)) = value else {
                return Err(Diagnostic::new("E0301", n.span, "invalid array length"));
            };
            if ty != Ty::USIZE {
                return Err(Diagnostic::new(
                    "E0301",
                    n.span,
                    "an array length constant must have type usize",
                ));
            }
            value
        };
        if length > 16_777_216 {
            return Err(Diagnostic::new(
                "E0301",
                n.span,
                "expected an array length from 0 to 16777216",
            ));
        }
        Ok(length as usize)
    }
    pub(crate) fn length_argument(
        &self,
        n: &Name,
        params: &Substitution,
        stack: &mut Vec<String>,
    ) -> DResult<Ty> {
        if let Some(length) = params.get(&format!("#{}", n.kind)) {
            return Ok(length.clone());
        }
        if params.contains_key(&n.kind) {
            return Err(Diagnostic::new(
                "E0301",
                n.span,
                format!(
                    "expected a usize constant, found type parameter '{}'",
                    n.kind
                ),
            ));
        }
        self.array_length(n, stack).map(Ty::Const)
    }
    fn const_argument(
        &self,
        arg: &Type,
        params: &Substitution,
        stack: &mut Vec<String>,
    ) -> DResult<Ty> {
        if let TypeKind::Path(path, nested) = &arg.kind
            && nested.is_empty()
        {
            return self.length_argument(&Name::new(dotted(path), arg.span), params, stack);
        }
        Err(Diagnostic::new(
            "E0301",
            arg.span,
            "expected a usize constant argument",
        ))
    }
    pub(crate) fn ty_inner(
        &self,
        t: &Type,
        params: &Substitution,
        stack: &mut Vec<String>,
    ) -> DResult<Ty> {
        if stack.len() > 48 {
            return Err(Diagnostic::new(
                "E0301",
                t.span,
                "type alias expansion limit exceeded",
            ));
        }
        let ty = match &t.kind {
            TypeKind::Path(path, args) => {
                // A lexical type parameter wins over a module declaration
                // with the same spelling, including in prelude templates.
                let raw = dotted(path);
                if params.contains_key(&format!("#{raw}")) {
                    return Err(Diagnostic::new(
                        "E0301",
                        t.span,
                        format!("expected a type, found const parameter '{raw}'"),
                    ));
                }
                let name = if params.contains_key(&raw) {
                    raw
                } else {
                    self.canonical(&raw, t.span)
                };
                if self.config.layer == Layer::Core
                    && matches!(name.as_str(), "Vec" | "String" | "Box" | "VecIntoIter")
                {
                    return Err(Diagnostic::new(
                        "E0701",
                        t.span,
                        format!("'{name}' requires the alloc layer"),
                    ));
                }
                if !params.contains_key(&name)
                    && let Some(
                        item @ Item {
                            kind: ItemKind::Alias(inner),
                            ..
                        },
                    ) = self.items.get(&name)
                {
                    if stack.contains(&name) {
                        return Err(Diagnostic::new(
                            "E0301",
                            t.span,
                            format!("cyclic type alias '{name}'"),
                        ));
                    }
                    let formal = type_params(item)?;
                    let actuals = args
                        .iter()
                        .filter(|t| !matches!(t.kind, TypeKind::Lifetime(_)))
                        .collect::<Vec<_>>();
                    if formal.len() != actuals.len() {
                        return Err(Diagnostic::new(
                            "E0301",
                            t.span,
                            format!(
                                "'{name}' expects {} type arguments, found {}",
                                formal.len(),
                                actuals.len()
                            ),
                        ));
                    }
                    let mut env = Substitution::new();
                    for (g, arg) in item
                        .params
                        .iter()
                        .filter(|p| !p.name.kind.starts_with('\''))
                        .zip(actuals)
                    {
                        if g.constant {
                            let length = self.const_argument(arg, params, stack)?;
                            env.insert(format!("#{}", g.name.kind), length);
                        } else {
                            let ty = self.ty_inner(arg, params, stack)?;
                            self.ensure_sized(&ty, arg.span)?;
                            self.check_alias_argument(&name, g, &ty, arg.span)?;
                            env.insert(g.name.kind.clone(), ty);
                        }
                    }
                    stack.push(name);
                    let ty = self.ty_inner(inner, &env, stack)?;
                    stack.pop();
                    return Ok(ty);
                }
                let mut actuals = vec![];
                for arg in args {
                    if matches!(&arg.kind, TypeKind::Lifetime(_)) {
                        continue;
                    }
                    if self
                        .defs
                        .get(&name)
                        .and_then(|def| def.params.get(actuals.len()))
                        .is_some_and(|p| p.starts_with('#'))
                    {
                        actuals.push(self.const_argument(arg, params, stack)?);
                        continue;
                    }
                    let ty = self.ty_inner(arg, params, stack)?;
                    if !(name == "Box" && args.len() == 1 && matches!(ty, Ty::Dyn(_))) {
                        self.ensure_sized(&ty, arg.span)?;
                    }
                    actuals.push(ty);
                }
                let count = |want: usize| -> DResult<()> {
                    if want == actuals.len() {
                        Ok(())
                    } else {
                        Err(Diagnostic::new(
                            "E0301",
                            t.span,
                            format!(
                                "'{name}' expects {want} type arguments, found {}",
                                actuals.len()
                            ),
                        ))
                    }
                };
                if let Some(ty) = Ty::primitive(&name).or_else(|| params.get(&name).cloned()) {
                    count(0)?;
                    ty
                } else if name == "IoError" {
                    self.require(Layer::Std, t.span, "IoError")?;
                    count(0)?;
                    Ty::adt("IoError", vec![])
                } else if matches!(name.as_str(), "String" | "Vec" | "Box" | "VecIntoIter") {
                    count(usize::from(name != "String"))?;
                    Ty::Adt(name, actuals)
                } else if let Some(def) = self.defs.get(&name) {
                    count(def.params.len())?;
                    Ty::Adt(name, actuals)
                } else {
                    return Err(unknown(&name, t.span));
                }
            }
            TypeKind::Tuple(ts) => {
                let mut fields = vec![];
                for field in ts {
                    let ty = self.ty_inner(field, params, stack)?;
                    self.ensure_sized(&ty, field.span)?;
                    fields.push(ty);
                }
                Ty::tuple(fields)
            }
            TypeKind::Ref(_, m, inner) => {
                let inner = self.ty_inner(inner, params, stack)?;
                if self.opaque(&inner) {
                    self.ensure_sized(&inner, t.span)?;
                }
                if *m && inner == Ty::Str {
                    return Err(Diagnostic::unsupported(t.span, "mutable str references"));
                }
                inner.reference(*m)
            }
            TypeKind::Raw(m, inner) => {
                let ty = self.ty_inner(inner, params, stack)?;
                if !self.opaque(&ty) {
                    self.ensure_sized(&ty, inner.span)?;
                }
                Ty::Raw(*m, Box::new(ty))
            }
            TypeKind::Array(inner, size) => {
                let ty = self.ty_inner(inner, params, stack)?;
                self.ensure_sized(&ty, inner.span)?;
                if let Some(n) = size {
                    let length = self.length_argument(n, params, stack)?;
                    Ty::array(ty, length)
                } else {
                    Ty::Slice(Box::new(ty))
                }
            }
            TypeKind::Function(args, result) => {
                let mut inputs = vec![];
                for arg in args {
                    let ty = self.ty_inner(arg, params, stack)?;
                    self.ensure_sized(&ty, arg.span)?;
                    inputs.push(ty);
                }
                let output = self.ty_inner(result, params, stack)?;
                self.ensure_sized(&output, result.span)?;
                if self.has_ref(&output)
                    && !(self.shared_fn_result(&inputs, &output)
                        && args.iter().zip(&inputs).all(|(syntax, ty)| {
                            !self.has_ref(ty)
                                || matches!(syntax.kind, TypeKind::Ref(None, false, _))
                        })
                        && matches!(result.kind, TypeKind::Ref(None, false, _)))
                {
                    return Err(Diagnostic::unsupported(
                        result.span,
                        "borrowed function pointer results except shared references with elided lifetimes, shared inputs and no nested borrows",
                    ));
                }
                Ty::Fn(inputs, Box::new(output))
            }
            TypeKind::Dyn(t) => {
                let TypeKind::Path(path, args) = &t.kind else {
                    unreachable!()
                };
                if !args.is_empty() {
                    return Err(Diagnostic::unsupported(
                        t.span,
                        "associated bindings on trait objects",
                    ));
                }
                let name = self.canonical(&dotted(path), t.span);
                self.object_methods(&name, t.span)?;
                Ty::Dyn(name)
            }
            TypeKind::Never => Ty::Never,
            _ => return Err(Diagnostic::unsupported(t.span, "this type")),
        };
        ty.check_complexity(t.span)?;
        Ok(ty)
    }
    fn collect_methods(&mut self, impls: Vec<Item>, builtin: bool) -> DResult<()> {
        for item in impls {
            if !self.config.enabled(&item) {
                continue;
            }
            let ItemKind::Impl {
                interface,
                target,
                members,
            } = &item.kind
            else {
                unreachable!()
            };
            let names = type_params(&item)?;
            let params: Substitution = names
                .iter()
                .map(|n| (n.clone(), Ty::Param(n.clone())))
                .collect();
            let ty = self.value_with(target, &params)?;
            for g in item.params.iter().filter(|g| g.constant) {
                let expected = Ty::Param(crate::data::parameter_key(g));
                let mut remaining = vec![&ty];
                while let Some(current) = remaining.pop() {
                    if current == &expected {
                        break;
                    }
                    remaining.extend(current.children());
                    if remaining.is_empty() {
                        return Err(Diagnostic::new(
                            "E0501",
                            g.name.span,
                            format!(
                                "constant parameter '{}' must appear in the impl target",
                                g.name.kind
                            ),
                        ));
                    }
                }
            }
            let is_lib = builtin || self.config.library_files.contains(&item.span.file);
            if !is_lib && let Some(package) = self.config.packages.get(&item.span.file) {
                let local = |key: &str| {
                    !matches!(
                        key,
                        "Option"
                            | "Result"
                            | "RangeError"
                            | "Ordering"
                            | "ParseIntError"
                            | "Iterator"
                            | "IntoIterator"
                            | "AllocError"
                    ) && self
                        .items
                        .get(key)
                        .is_some_and(|it| self.config.packages.get(&it.span.file) == Some(package))
                };
                let local_trait = interface.as_ref().is_some_and(|t| {
                    matches!(&t.kind, TypeKind::Path(path, _) if local(&self.canonical(&dotted(path), t.span)))
                });
                let local_target = if interface.is_some() {
                    covered_local(&ty, &local)
                } else {
                    matches!(&ty, Ty::Adt(n, _) if local(n))
                };
                if !local_target && !local_trait {
                    return Err(Diagnostic::new(
                        "E0502",
                        target.span,
                        "implementation must belong to the package defining the type or trait",
                    ));
                }
            }
            if interface.is_none()
                && !is_lib
                && let Ty::Adt(n, _) = &ty
                && !self.defs.contains_key(n)
            {
                return Err(unknown(n, target.span));
            }
            if interface.is_none() && !is_lib && !matches!(&ty, Ty::Adt(..)) {
                return Err(Diagnostic::new(
                    "E0501",
                    target.span,
                    "expected a nominal implementing type",
                ));
            }
            let is_drop = interface.as_ref().is_some_and(|iface| {
                matches!(&iface.kind, TypeKind::Path(path, args) if dotted(path) == "Drop" && args.is_empty())
            });
            let is_copy = interface.as_ref().is_some_and(|iface| {
                matches!(&iface.kind, TypeKind::Path(path, args) if dotted(path) == "Copy" && args.is_empty())
            });
            if is_drop || is_copy {
                let Ty::Adt(n, args) = &ty else {
                    return Err(Diagnostic::new(
                        "E0501",
                        target.span,
                        "expected a nominal implementing type",
                    ));
                };
                if !self.defs.contains_key(n) {
                    return Err(unknown(n, target.span));
                }
                // A destructor must exist for every instance, with no additional
                // obligations. Copy is conditional on every type argument being Copy.
                if !args.iter().eq(names.iter().cloned().map(Ty::Param).collect::<Vec<_>>().iter())
                    || item.params.iter().any(|p|p.name.kind.starts_with('\'') || p.bounds.iter().any(|b|
                        !is_copy || !matches!(&b.kind,TypeKind::Path(p,a) if dotted(p)=="Copy" && a.is_empty()))) {
                    return Err(Diagnostic::new("E0501",target.span,
                        "Drop and Copy require all type parameters in order, only Copy accepts Copy bounds"));
                }
                let iface = interface.as_ref().unwrap();
                if is_drop {
                    let [member] = members.as_slice() else {
                        return Err(Diagnostic::new(
                            "E0501",
                            item.span,
                            "Drop requires fn drop(&mut self)",
                        ));
                    };
                    let ItemKind::Function(f) = &member.kind else {
                        return Err(Diagnostic::new("E0501", member.span, "expected destructor"));
                    };
                    if member.name.kind != "drop"
                        || member.public
                        || !member.params.is_empty()
                        || f.unsafe_
                        || f.args.len() != 1
                        || f.args[0].0.kind != "self"
                        || !matches!(f.args[0].1.kind, TypeKind::Ref(_, true, _))
                        || !matches!(&f.output.kind, TypeKind::Tuple(ts) if ts.is_empty())
                    {
                        return Err(Diagnostic::new(
                            "E0501",
                            member.span,
                            "expected fn drop(&mut self)",
                        ));
                    }
                    let def = self.defs.get_mut(n).unwrap();
                    if def.destructor.is_some() {
                        return Err(Diagnostic::new(
                            "E0502",
                            iface.span,
                            "duplicate Drop implementation",
                        ));
                    }
                    let key = format!("{n}.__drop");
                    def.destructor = Some(key.clone());
                    self.methods.insert(key.clone(), ty.clone());
                    let mut method = member.clone();
                    method.params = item.params.clone();
                    self.items.insert(key, method);
                    continue;
                }
                if !members.is_empty() {
                    return Err(Diagnostic::new(
                        "E0501",
                        item.span,
                        "Copy accepts an empty implementation",
                    ));
                }
                let def = self.defs.get_mut(n).unwrap();
                if def.copy {
                    return Err(Diagnostic::new(
                        "E0502",
                        iface.span,
                        "duplicate Copy implementation",
                    ));
                }
                def.copy = true;
                continue;
            }
            if let Some(interface) = interface {
                self.implement(interface, &ty, target, members, &item.params)?;
                continue;
            }
            if members.is_empty() {
                return Err(Diagnostic::new(
                    "E0501",
                    item.span,
                    "only marker traits accept an empty implementation",
                ));
            }
            if let Ty::Adt(owner, _) = &ty {
                for member in members {
                    if let Some(previous) = self.items.get(&format!("{owner}.{}", member.name.kind))
                        && matches!(previous.kind, ItemKind::Constant(..))
                    {
                        return Err(duplicate(&member.name, previous.name.span));
                    }
                }
            }
            self.implement_inherent(&ty, target, members, &item.params, item.span)?;
        }
        for def in self.defs.values().filter(|d| d.copy) {
            // Check the structural condition assuming every parameter is Copy.
            // At each use copy() additionally checks the actual type arguments.
            let copy_args = def.subst(&vec![Ty::Unit; def.params.len()]);
            if def.destructor.is_some()
                || def
                    .fields
                    .iter()
                    .map(|m| &m.ty)
                    .chain(def.variants.iter().flat_map(|v| &v.fields))
                    .any(|t| !self.copy(&t.substitute(&copy_args)))
            {
                return Err(Diagnostic::new(
                    "E0501",
                    def.span,
                    "Copy requires copyable fields and no destructor",
                ));
            }
        }
        Ok(())
    }
    pub fn require(&self, layer: Layer, span: Span, facility: &str) -> DResult<()> {
        if self.config.layer < layer {
            return Err(Diagnostic::new(
                "E0701",
                span,
                format!("'{facility}' requires the {layer:?} layer"),
            ));
        }
        Ok(())
    }
}
pub fn duplicate(name: &Name, previous: Span) -> Diagnostic {
    Diagnostic::new(
        "E0202",
        name.span,
        format!("'{}' is already declared here", name.kind),
    )
    .label(previous, "first declaration")
}
pub fn unknown(name: &str, span: Span) -> Diagnostic {
    Diagnostic::new("E0201", span, format!("cannot find '{name}' in this scope"))
}
fn covered_local(ty: &Ty, local: &impl Fn(&str) -> bool) -> bool {
    match ty {
        Ty::Adt(n, _) if local(n) => true,
        Ty::Param(_) => false,
        Ty::Ref(_, inner)
        | Ty::Raw(_, inner)
        | Ty::Array(inner, _)
        | Ty::BoundArray(inner, _)
        | Ty::Slice(inner) => covered_local(inner, local),
        Ty::Adt(_, args) | Ty::Tuple(args) => {
            for arg in args {
                if matches!(arg, Ty::Param(_)) {
                    return false;
                }
                if covered_local(arg, local) {
                    return true;
                }
            }
            false
        }
        _ => false,
    }
}
