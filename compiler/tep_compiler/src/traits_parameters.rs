//! A generic interface has one argument tuple per receiver. Normalize those
//! arguments to associated types before checking coherence, bounds and calls.
//! This retains a single solver and forbids overloads differing only in a trait
//! argument. Object safety still excludes all associated and generic members.
use crate::{World, data::type_params};
use std::collections::BTreeMap;
use tep_frontend::{DResult, Diagnostic, ast::*};

fn project(t: &mut Type, params: &[Name]) {
    match &mut t.kind {
        TypeKind::Path(path, args) => {
            if path.len() == 1 && params.iter().any(|n| n.kind == path[0].kind) {
                path.insert(0, Name::new("Self".into(), t.span));
            }
            for a in args {
                project(a, params);
            }
        }
        TypeKind::Tuple(args) => {
            for a in args {
                project(a, params);
            }
        }
        TypeKind::Binding(_, t)
        | TypeKind::Array(t, _)
        | TypeKind::Dyn(t)
        | TypeKind::Raw(_, t)
        | TypeKind::Ref(_, _, t) => project(t, params),
        TypeKind::Function(args, ret) => {
            for a in args {
                project(a, params);
            }
            project(ret, params);
        }
        TypeKind::Lifetime(_) | TypeKind::Never => {}
    }
}
fn member(name: Name, ty: Option<Type>) -> Item {
    Item {
        span: name.span,
        name,
        public: false,
        doc: String::new(),
        attrs: vec![],
        params: vec![],
        kind: ItemKind::Associated(ty),
    }
}

impl World {
    pub(crate) fn normalize_interfaces(&self, module: &mut Module) -> DResult<()> {
        let mut interfaces = BTreeMap::new();
        for item in &mut module.items {
            if !self.config.enabled(item)
                || item.params.is_empty()
                || !matches!(item.kind, ItemKind::Trait(_))
            {
                continue;
            }
            type_params(item)?;
            if item.params.iter().any(|p| {
                p.constant
                    || p.name.kind.starts_with('\'')
                    || !p.bounds.is_empty()
                    || p.name.kind == "Self"
            }) {
                return Err(Diagnostic::unsupported(
                    item.span,
                    "constrained or lifetime parameters on a trait",
                ));
            }
            let params = std::mem::take(&mut item.params)
                .into_iter()
                .map(|p| p.name)
                .collect::<Vec<_>>();
            let ItemKind::Trait(members) = &mut item.kind else {
                unreachable!()
            };
            for m in members.iter_mut() {
                if m.params
                    .iter()
                    .any(|p| params.iter().any(|n| n.kind == p.name.kind))
                {
                    return Err(Diagnostic::new(
                        "E0501",
                        m.span,
                        "method parameter shadows a trait parameter",
                    ));
                }
                match &mut m.kind {
                    ItemKind::Function(f) => {
                        if f.body.is_some() {
                            return Err(Diagnostic::unsupported(
                                m.span,
                                "default bodies on parameterized traits",
                            ));
                        }
                        for (_, ty) in &mut f.args {
                            project(ty, &params);
                        }
                        project(&mut f.output, &params);
                    }
                    ItemKind::Associated(Some(t)) => project(t, &params),
                    _ => {}
                }
            }
            members.splice(..0, params.iter().cloned().map(|n| member(n, None)));
            interfaces.insert(item.name.kind.clone(), params);
        }
        if interfaces.is_empty() {
            return Ok(());
        }
        let arguments = |ty: &Type| -> DResult<Option<&Vec<Name>>> {
            let TypeKind::Path(path, args) = &ty.kind else {
                return Ok(None);
            };
            let Some(params) = interfaces.get(&self.canonical(&dotted(path), ty.span)) else {
                return Ok(None);
            };
            if params.len() != args.len()
                || args
                    .iter()
                    .any(|a| matches!(a.kind, TypeKind::Binding(..) | TypeKind::Lifetime(_)))
            {
                return Err(Diagnostic::new(
                    "E0501",
                    ty.span,
                    format!(
                        "trait '{}' expects {} positional type arguments",
                        dotted(path),
                        params.len()
                    ),
                ));
            }
            Ok(Some(params))
        };
        let bounds = |item: &mut Item| -> DResult<()> {
            for g in &mut item.params {
                for b in &mut g.bounds {
                    if let Some(params) = arguments(b)?
                        && let TypeKind::Path(_, args) = &mut b.kind
                    {
                        for (n, arg) in params.iter().zip(args) {
                            arg.kind = TypeKind::Binding(n.clone(), Box::new(arg.clone()));
                        }
                    }
                }
            }
            Ok(())
        };
        for item in &mut module.items {
            if !self.config.enabled(item) {
                continue;
            }
            bounds(item)?;
            if let ItemKind::Impl {
                interface,
                target: _,
                members,
            } = &mut item.kind
            {
                for m in members.iter_mut() {
                    bounds(m)?;
                }
                if let Some(interface) = interface
                    && let Some(params) = arguments(interface)?
                    && let TypeKind::Path(_, args) = &mut interface.kind
                {
                    for (n, arg) in params.iter().zip(std::mem::take(args)) {
                        members.push(member(Name::new(n.kind.clone(), arg.span), Some(arg)));
                    }
                }
            }
        }
        Ok(())
    }
}
