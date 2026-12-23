//! Declaration collection and signature resolution happen before any body is checked.
use crate::{
    data::{Definition, type_params},
    types::*,
};
mod regions;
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
    pub layer: Layer,
    pub pointer_width: u8,
    pub executable: bool,
    pub tests: bool,
    pub packages: BTreeMap<usize, usize>,
    pub library_files: std::collections::BTreeSet<usize>,
    pub names: BTreeMap<usize, BTreeMap<String, String>>,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            layer: Layer::Std,
            pointer_width: 64,
            executable: true,
            tests: false,
            packages: BTreeMap::new(),
            library_files: Default::default(),
            names: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Signature {
    pub args: Vec<Ty>,
    pub output: Ty,
    pub span: Span,
    pub unsafe_: bool,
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
            let name = item.name.kind.clone();
            if let ItemKind::Import(path) = &item.kind
                && matches!(dotted(path).as_str(), "core.ptr" | "core.slice")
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
                || matches!(name.as_str(), "String" | "Vec" | "Box" | "IoError")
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
                        if let Some(assoc) = world.traits.method_types.get(name) {
                            for (field, ty) in assoc {
                                params.insert(format!("Self.{field}"), ty.substitute(&params));
                            }
                        }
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
                    let env = type_params(item)?
                        .into_iter()
                        .map(|n| (n.clone(), Ty::Param(n)))
                        .collect();
                    world.resolve_ty(t, &env)?;
                    continue;
                }
                _ => return Err(Diagnostic::unsupported(item.name.span, "this declaration")),
            };
            world.functions.insert(name.clone(), signature);
        }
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
    pub fn ensure_sized(&self, ty: &Ty, span: Span) -> DResult<()> {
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
                    && matches!(name.as_str(), "Vec" | "String" | "Box")
                {
                    return Err(Diagnostic::new(
                        "E0701",
                        t.span,
                        format!("'{name}' requires the alloc layer"),
                    ));
                }
                let mut actuals = vec![];
                for arg in args {
                    if matches!(&arg.kind, TypeKind::Lifetime(_)) {
                        continue;
                    }
                    let ty = self.ty_inner(arg, params, stack)?;
                    self.ensure_sized(&ty, arg.span)?;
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
                } else if matches!(name.as_str(), "String" | "Vec" | "Box") {
                    count(usize::from(name != "String"))?;
                    Ty::Adt(name, actuals)
                } else if let Some(def) = self.defs.get(&name) {
                    count(def.params.len())?;
                    Ty::Adt(name, actuals)
                } else if let Some(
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
                    count(formal.len())?;
                    let env = formal.into_iter().zip(actuals).collect();
                    stack.push(name);
                    let ty = self.ty_inner(inner, &env, stack)?;
                    stack.pop();
                    ty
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
                if *m && inner == Ty::Str {
                    return Err(Diagnostic::unsupported(t.span, "mutable str references"));
                }
                inner.reference(*m)
            }
            TypeKind::Raw(m, inner) => {
                let ty = self.ty_inner(inner, params, stack)?;
                self.ensure_sized(&ty, inner.span)?;
                Ty::Raw(*m, Box::new(ty))
            }
            TypeKind::Array(inner, size) => {
                let ty = self.ty_inner(inner, params, stack)?;
                self.ensure_sized(&ty, inner.span)?;
                if let Some(n) = size {
                    let length = if let Some(value) = parse_uint(&n.kind) {
                        value
                    } else {
                        let key = self.canonical(&n.kind, n.span);
                        let (ty, value) = self.constant_in(&key, n.span, stack)?;
                        let crate::constants::Value::Scalar(crate::mir::Constant::Int(value)) =
                            value
                        else {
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
                    Ty::Array(Box::new(ty), length as usize)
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
            let ItemKind::Impl {
                interface,
                target,
                members,
            } = &item.kind
            else {
                unreachable!()
            };
            let names = type_params(&item)?;
            let params = names
                .iter()
                .map(|n| (n.clone(), Ty::Param(n.clone())))
                .collect();
            let ty = self.value_with(target, &params)?;
            if self.config.library_files.contains(&item.span.file)
                && (ty.is_adt("String") || matches!(ty, Ty::Int(_)))
                && let Some(interface) = interface
            {
                self.implement(interface, &ty, members, &item.params)?;
                continue;
            }
            let Ty::Adt(n, _) = &ty else {
                return Err(Diagnostic::new(
                    "E0501",
                    target.span,
                    "expected a nominal implementing type",
                ));
            };
            if !self.defs.contains_key(n) && !(builtin && n == "Vec" && interface.is_none()) {
                return Err(unknown(n, target.span));
            }
            let Ty::Adt(_, args) = &ty else {
                unreachable!()
            };
            if let Some(interface) = interface
                && let TypeKind::Path(path, _) = &interface.kind
            {
                let trait_name = self.canonical(&dotted(path), interface.span);
                if let Some(old) = self
                    .traits
                    .implementations
                    .get(&(trait_name.clone(), n.clone()))
                {
                    return Err(Diagnostic::new(
                        "E0502",
                        interface.span,
                        format!("overlapping implementations of {trait_name} for {n}"),
                    )
                    .label(*old, "previous implementation"));
                }
            }
            if !builtin && let Some(package) = self.config.packages.get(&item.span.file) {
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
                let local_trait=interface.as_ref().is_some_and(|t|matches!(&t.kind,TypeKind::Path(path,_) if local(&self.canonical(&dotted(path),t.span))));
                if !local(n) && !local_trait {
                    return Err(Diagnostic::new(
                        "E0502",
                        target.span,
                        "implementation must belong to the package defining the type or trait",
                    ));
                }
            }
            // A permutation of distinct variables still covers the entire
            // nominal head. Index its bounds by receiver slot, not spelling.
            let mut ordered = vec![];
            let mut remaining: BTreeMap<_, _> =
                item.params.iter().map(|g| (&g.name.kind, g)).collect();
            for arg in args {
                if let Ty::Param(key) = arg
                    && let Some(g) = remaining.remove(key)
                {
                    ordered.push(g.clone());
                }
            }
            if !remaining.is_empty() || ordered.len() != args.len() || ordered.len() != names.len()
            {
                return Err(Diagnostic::unsupported(
                    target.span,
                    "specialized or repeated implementation parameters",
                ));
            }
            if !args.is_empty()
                && let Some(interface) = interface
                && let TypeKind::Path(path, _) = &interface.kind
                && matches!(dotted(path).as_str(), "Drop" | "Copy")
            {
                return Err(Diagnostic::unsupported(
                    interface.span,
                    "generic Drop or Copy implementations",
                ));
            }
            if let Some(interface) = interface {
                if let TypeKind::Path(path, args) = &interface.kind
                    && dotted(path) == "Drop"
                    && args.is_empty()
                {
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
                        || !matches!(&f.output.kind,TypeKind::Tuple(ts) if ts.is_empty())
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
                            interface.span,
                            "duplicate Drop implementation",
                        ));
                    }
                    let key = format!("{n}.__drop");
                    def.destructor = Some(key.clone());
                    self.methods.insert(key.clone(), ty.clone());
                    self.items.insert(key, member.clone());
                    continue;
                }

                if let TypeKind::Path(path, args) = &interface.kind
                    && dotted(path) == "Copy"
                    && args.is_empty()
                    && members.is_empty()
                {
                    let def = self.defs.get_mut(n).unwrap();
                    if def.copy {
                        return Err(Diagnostic::new(
                            "E0502",
                            interface.span,
                            "duplicate Copy implementation",
                        ));
                    }
                    def.copy = true;
                    continue;
                }
                self.implement(interface, &ty, members, &ordered)?;
                continue;
            }
            if members.is_empty() {
                return Err(Diagnostic::new(
                    "E0501",
                    item.span,
                    "only marker traits accept an empty implementation",
                ));
            }
            for member in members {
                let key = format!("{n}.{}", member.name.kind);
                if let Some(old) = self.items.get(&key) {
                    return Err(duplicate(&member.name, old.name.span));
                }
                if !matches!(member.kind, ItemKind::Function(_)) {
                    return Err(Diagnostic::new(
                        "E0501",
                        member.span,
                        "associated types require a trait",
                    ));
                }
                let mut method = member.clone();
                method.params.splice(..0, item.params.clone());
                self.methods.insert(key.clone(), ty.clone());
                self.items.insert(key, method);
            }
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
