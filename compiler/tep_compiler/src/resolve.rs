//! Declaration collection and signature resolution happen before any body is checked.
use crate::{
    data::{Definition, type_params},
    types::*,
};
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

#[derive(Clone, Debug)]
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

#[derive(Clone, Debug)]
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
#[derive(Clone, Debug)]
pub struct World {
    pub config: Config,
    pub traits: crate::traits::Traits,
    pub items: BTreeMap<String, Item>,
    pub functions: BTreeMap<String, Signature>,
    pub intrinsics: BTreeMap<(usize, String), String>,

    pub defs: BTreeMap<String, Definition>,
    pub methods: BTreeMap<String, Ty>,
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
    pub fn collect(module: Module, config: Config) -> DResult<Self> {
        let mut world = Self {
            config,
            traits: Default::default(),
            items: BTreeMap::new(),
            functions: BTreeMap::new(),
            intrinsics: BTreeMap::new(),

            defs: BTreeMap::new(),
            methods: BTreeMap::new(),
        };
        let mut tests = BTreeMap::new();
        let mut impls = vec![];
        let prelude = tep_frontend::Source::new(
            0,
            "core/prelude.tep",
            include_str!("../../../library/core/prelude.tep"),
        );
        let (prelude, errors) = tep_frontend::parser::frontend(&prelude);
        assert!(errors.is_empty(), "invalid embedded prelude {errors:?}");
        for item in prelude.items {
            world.items.insert(item.name.kind.clone(), item);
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
            world.items.insert(item.name.kind.clone(), item);
        }
        if world.config.layer >= Layer::Alloc {
            let src = tep_frontend::Source::new(
                0,
                "core/strings.tep",
                include_str!("../../../library/core/strings.tep"),
            );
            let (strings, errors) = tep_frontend::parser::frontend(&src);
            assert!(errors.is_empty(), "invalid core string methods {errors:?}");
            for mut item in strings.items {
                item.name.kind = format!("__core.{}", item.name.kind);
                world.items.insert(item.name.kind.clone(), item);
            }
        }
        let outcomes = tep_frontend::Source::new(
            0,
            "core/outcomes.tep",
            include_str!("../../../library/core/outcomes.tep"),
        );
        let (outcomes, errors) = tep_frontend::parser::frontend(&outcomes);
        assert!(errors.is_empty(), "invalid core outcomes {errors:?}");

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
        world.collect_data()?;
        if world.config.layer >= Layer::Alloc {
            let source = tep_frontend::Source::new(
                0,
                "alloc/vec.tep",
                include_str!("../../../library/alloc/vec.tep"),
            );
            let (vec_impls, errors) = tep_frontend::parser::frontend(&source);
            assert!(errors.is_empty(), "invalid vector methods {errors:?}");
            world.collect_methods(vec_impls.items, true)?;
        }
        world.collect_methods(outcomes.items, true)?;
        world.collect_methods(impls, false)?;
        world.contracts()?;
        world.validate_records()?;
        for (name, item) in &world.items {
            let signature = match &item.kind {
                ItemKind::Function(f) => {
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
                ItemKind::Constant(..) => {
                    world.constant(name, item.span)?;
                    continue;
                }
                ItemKind::Alias(t) => {
                    type_params(item)?;
                    let mut env = Substitution::new();
                    let mut lengths = BTreeMap::new();
                    for g in &item.params {
                        let n = g.name.kind.clone();
                        if g.constant {
                            // Validate the template shape without choosing a concrete caller.
                            lengths.insert(n, 0);
                        } else if !n.starts_with('\'') {
                            env.insert(n.clone(), Ty::Param(n));
                        }
                    }
                    let mut expanded = t.clone();
                    substitute_lengths(&mut expanded, &lengths);
                    world.resolve_ty(&expanded, &env)?;
                    continue;
                }
                _ => return Err(Diagnostic::unsupported(item.name.span, "this declaration")),
            };
            world.functions.insert(name.clone(), signature);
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
    pub fn ty(&self, t: &Type) -> DResult<Ty> {
        self.resolve_ty(t, &Substitution::new())
    }
    pub fn resolve_ty(&self, t: &Type, params: &Substitution) -> DResult<Ty> {
        self.ty_inner(t, params, &mut vec![])
    }
    fn array_length(&self, n: &Name, stack: &mut Vec<String>) -> DResult<usize> {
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
                    let mut lengths = BTreeMap::new();
                    for (g, arg) in item
                        .params
                        .iter()
                        .filter(|p| !p.name.kind.starts_with('\''))
                        .zip(actuals)
                    {
                        if g.constant {
                            let TypeKind::Path(path, nested) = &arg.kind else {
                                return Err(Diagnostic::new(
                                    "E0301",
                                    arg.span,
                                    "expected a usize constant argument",
                                ));
                            };
                            if !nested.is_empty() {
                                return Err(Diagnostic::new(
                                    "E0301",
                                    arg.span,
                                    "expected a usize constant argument",
                                ));
                            }
                            let len =
                                self.array_length(&Name::new(dotted(path), arg.span), stack)?;
                            lengths.insert(g.name.kind.clone(), len);
                        } else {
                            let ty = self.ty_inner(arg, params, stack)?;
                            self.ensure_sized(&ty, arg.span)?;
                            env.insert(g.name.kind.clone(), ty);
                        }
                    }
                    let mut expanded = inner.clone();
                    substitute_lengths(&mut expanded, &lengths);
                    stack.push(name);
                    let ty = self.ty_inner(&expanded, &env, stack)?;
                    stack.pop();
                    return Ok(ty);
                }
                let mut actuals = vec![];
                for arg in args {
                    if matches!(&arg.kind, TypeKind::Lifetime(_)) {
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
                    let length = self.array_length(n, stack)?;
                    Ty::Array(Box::new(ty), length)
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
                if self.has_ref(&output) {
                    return Err(Diagnostic::unsupported(
                        result.span,
                        "borrowed function pointer results",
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
                if !args.is_empty() || !names.is_empty() {
                    return Err(Diagnostic::unsupported(
                        interface.as_ref().unwrap().span,
                        "generic Drop or Copy implementations",
                    ));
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
                    self.items.insert(key, member.clone());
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
            self.implement_inherent(&ty, target, members, &item.params, item.span)?;
        }
        for def in self.defs.values().filter(|d| d.copy) {
            if def.destructor.is_some()
                || def
                    .fields
                    .iter()
                    .map(|m| &m.ty)
                    .chain(def.variants.iter().flat_map(|v| &v.fields))
                    .any(|t| !self.copy(t))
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
        Ty::Ref(_, inner) | Ty::Raw(_, inner) | Ty::Array(inner, _) | Ty::Slice(inner) => {
            covered_local(inner, local)
        }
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

// Substitute before resolving the alias body so an outer length parameter
// can also be passed on to another alias. Only usize values enter this map.
fn substitute_lengths(ty: &mut Type, lengths: &BTreeMap<String, usize>) {
    if lengths.is_empty() {
        return;
    }
    let replace = |n: &mut Name| {
        if let Some(value) = lengths.get(&n.kind) {
            n.kind = value.to_string();
        }
    };
    match &mut ty.kind {
        TypeKind::Path(path, args) => {
            if let [n] = path.as_mut_slice() {
                replace(n);
            }
            for t in args {
                substitute_lengths(t, lengths);
            }
        }
        TypeKind::Array(t, size) => {
            if let Some(n) = size {
                replace(n);
            }
            substitute_lengths(t, lengths);
        }
        TypeKind::Tuple(ts) => {
            for t in ts {
                substitute_lengths(t, lengths);
            }
        }
        TypeKind::Function(args, out) => {
            for t in args {
                substitute_lengths(t, lengths);
            }
            substitute_lengths(out, lengths);
        }
        TypeKind::Binding(_, t)
        | TypeKind::Ref(_, _, t)
        | TypeKind::Raw(_, t)
        | TypeKind::Dyn(t) => substitute_lengths(t, lengths),
        TypeKind::Lifetime(_) | TypeKind::Never => {}
    }
}
