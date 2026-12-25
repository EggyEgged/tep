//! The portable C boundary accepts scalar arguments and pointers.
//! Record by-value classification is deliberately rejected until it is tested.
use crate::{World, resolve::Signature, types::Ty};
use std::fmt::Write;
use tep_frontend::{
    DResult, Diagnostic,
    ast::{Function, Item, ItemKind},
};

fn scalar(t: &Ty) -> bool {
    matches!(t,Ty::Int(i) if i.bits!=128) || matches!(t, Ty::Float(_))
}
fn c_keyword(name: &str) -> bool {
    matches!(
        name,
        "auto"
            | "break"
            | "case"
            | "char"
            | "const"
            | "continue"
            | "default"
            | "do"
            | "double"
            | "else"
            | "enum"
            | "extern"
            | "float"
            | "for"
            | "goto"
            | "if"
            | "inline"
            | "int"
            | "long"
            | "register"
            | "restrict"
            | "return"
            | "short"
            | "signed"
            | "sizeof"
            | "static"
            | "struct"
            | "switch"
            | "typedef"
            | "union"
            | "unsigned"
            | "void"
            | "volatile"
            | "while"
            | "_Bool"
            | "_Alignas"
            | "_Alignof"
            | "_Atomic"
            | "_Complex"
            | "_Generic"
            | "_Imaginary"
            | "_Noreturn"
            | "_Static_assert"
            | "_Thread_local"
    )
}

impl World {
    pub(crate) fn opaque(&self, ty: &Ty) -> bool {
        matches!(ty,Ty::Adt(name, _) if self.items.get(name).is_some_and(|i| i.attr("opaque").is_some()))
    }
    fn c_record(&self, ty: &Ty) -> bool {
        self.opaque(ty)
            || self
                .def(ty)
                .is_some_and(|(d, _)| d.repr.as_deref() == Some("C"))
    }
    fn compatible(&self, t: &Ty) -> bool {
        self.compatible_inner(t, 16)
    }
    fn compatible_inner(&self, t: &Ty, depth: usize) -> bool {
        scalar(t) || self.compatible_ptr(t, depth) || self.compatible_fn(t, depth)
    }
    fn compatible_ptr(&self, t: &Ty, depth: usize) -> bool {
        if depth == 0 {
            return false;
        }
        match t {
            Ty::Raw(_, inner) => {
                scalar(inner) || self.c_record(inner) || self.compatible_ptr(inner, depth - 1)
            }
            _ => false,
        }
    }
    fn compatible_fn(&self, t: &Ty, depth: usize) -> bool {
        if depth == 0 {
            return false;
        }
        match t {
            Ty::Fn(args, ret) => {
                args.iter().all(|a| self.compatible_inner(a, depth - 1))
                    && (**ret == Ty::Unit || self.compatible_inner(ret, depth - 1))
            }
            _ => false,
        }
    }
    pub(crate) fn validate_records(&self) -> DResult<()> {
        for (name, d) in &self.defs {
            if self.items[name].attr("opaque").is_some() {
                if d.repr.is_some() || d.storage.align.is_some() || c_keyword(name) {
                    return Err(Diagnostic::new(
                        "E0610",
                        d.span,
                        "an opaque C tag needs a valid C name and no layout attributes",
                    ));
                }
                continue;
            }
            if d.repr.as_deref() != Some("C") {
                continue;
            }
            if !self.items[name].params.is_empty()
                || d.destructor.is_some()
                || d.fields.is_empty()
                || c_keyword(name)
            {
                return Err(Diagnostic::new(
                    "E0610",
                    d.span,
                    "expected a non-empty, non-generic C record without a destructor",
                ));
            }
            for member in &d.fields {
                let mut t = &member.ty;
                while let Ty::Array(elem, len) = t {
                    if *len == 0 {
                        break;
                    }
                    t = elem;
                }
                if c_keyword(&member.name) || !(self.compatible(t) || self.c_record(t)) {
                    return Err(Diagnostic::new(
                        "E0610",
                        member.span,
                        format!(
                            "field '{}' cannot be represented in a C header",
                            member.name
                        ),
                    ));
                }
            }
            self.layout(&Ty::adt(name, vec![]), d.span)?;
        }
        Ok(())
    }

    fn emit_record(
        &self,
        ty: &Ty,
        seen: &mut std::collections::BTreeSet<String>,
        text: &mut String,
    ) {
        let mut ty = ty;
        loop {
            match ty {
                Ty::Raw(_, t) | Ty::Array(t, _) => ty = t,
                Ty::Fn(args, ret) => {
                    for arg in args {
                        self.emit_record(arg, seen, text);
                    }
                    self.emit_record(ret, seen, text);
                    return;
                }
                _ => break,
            }
        }
        let Ty::Adt(name, _) = ty else { return };
        if !seen.insert(name.clone()) {
            return;
        }
        let def = &self.defs[name];
        if self.opaque(ty) {
            return;
        }
        // Raw pointer fields may refer to incomplete struct tags. Complete all
        // by-value dependencies first, then follow pointers for their definitions.
        for m in &def.fields {
            let mut inner = &m.ty;
            while let Ty::Array(t, _) = inner {
                inner = t
            }
            if self.c_record(inner) {
                self.emit_record(inner, seen, text)
            }
        }
        let msvc = self.config.target.env == "msvc";
        if msvc && def.storage.packed {
            text.push_str("#pragma pack(push, 1)\n");
        }
        let spelling = self.spelling(ty);
        if msvc && let Some(align) = def.storage.align {
            let (tag, name) = spelling.split_once(' ').expect("C record tag");
            let _ = writeln!(text, "{tag} __declspec(align({align})) {name} {{");
        } else {
            let _ = writeln!(text, "{spelling} {{");
        }
        for (i, field) in def.fields.iter().enumerate() {
            let _ = write!(text, "    {}", self.declarator(&field.ty, &field.name));
            if let Some((_, width)) = def.storage.bits.get(i) {
                let _ = write!(text, " : {width}");
            }
            text.push_str(";\n");
        }
        text.push('}');
        if !msvc && def.storage.packed {
            text.push_str(" __attribute__((packed))");
        }
        if !msvc && let Some(align) = def.storage.align {
            let _ = write!(text, " __attribute__((aligned({align})))");
        }
        text.push_str(";\n");
        if msvc && def.storage.packed {
            text.push_str("#pragma pack(pop)\n");
        }
        // Guard against accidental header reuse across targets and non-default
        // packing flags. C does not allow offsetof on bitfield members.
        let layout = self.layout(ty, def.span).expect("validated C record");
        text.push_str("#if defined(__STDC_VERSION__) && __STDC_VERSION__ >= 201112L\n");
        let _ = writeln!(
            text,
            "_Static_assert(sizeof({spelling}) == {}, \"tep size mismatch for {spelling}\");",
            layout.size
        );
        let _ = writeln!(
            text,
            "_Static_assert(_Alignof({spelling}) == {}, \"tep alignment mismatch for {spelling}\");",
            layout.align
        );
        if def.storage.bits.is_empty() {
            for (field, offset) in def.fields.iter().zip(&layout.offsets) {
                let name = &field.name;
                let _ = writeln!(
                    text,
                    "_Static_assert(offsetof({spelling}, {name}) == {offset}, \"tep offset mismatch for {spelling}.{name}\");"
                );
            }
        }
        text.push_str("#endif\n\n");
    }

    pub(crate) fn validate_abi(
        &self,
        item: &Item,
        f: &Function,
        sig: &mut Signature,
    ) -> DResult<()> {
        if f.abi.is_none() {
            return Ok(());
        }
        let err = |message: &str| Diagnostic::new("E0610", item.name.span, message);
        if f.abi.as_deref() != Some("C") || !item.params.is_empty() {
            return Err(err("expected a non-generic C declaration"));
        }
        for ((name, _), ty) in f.args.iter().zip(&sig.args) {
            if !self.compatible(ty) {
                return Err(Diagnostic::new(
                    "E0610",
                    name.span,
                    format!("'{ty}' is not a supported C parameter type"),
                ));
            }
        }
        if sig.output != Ty::Unit && !self.compatible(&sig.output) {
            return Err(err("unsupported C return type"));
        }
        if let Some(lib) = item.attr("link")
            && (!tep_frontend::lexer::valid_name(lib) || lib.starts_with('_'))
        {
            return Err(err("expected a logical library name"));
        }
        let symbol = if f.body.is_some() {
            if !item.public {
                return Err(err("a C export must be public"));
            }
            item.attr("export")
                .ok_or_else(|| err("a C export requires @export(\"symbol\")"))?
        } else {
            item.name.kind.as_str()
        };
        let target = self.config.target;
        if target.arch == "wasm32" && target.os == "unknown" {
            if item.attr("variadic").is_some() {
                return Err(err("WebAssembly host imports require a fixed signature"));
            }
            if matches!(symbol, "tep_alloc" | "tep_free" | "memory") {
                return Err(err("symbol reserved for the WebAssembly memory interface"));
            }
        }
        if c_keyword(symbol)
            || symbol == "main"
            || symbol.starts_with("tep_rt_")
            || !tep_frontend::lexer::valid_name(symbol)
        {
            return Err(err("invalid or reserved C symbol"));
        }
        if let Some(existing) = self
            .functions
            .values()
            .find(|s| s.export.as_deref().or(s.import.as_deref()) == Some(symbol))
        {
            return Err(err("duplicate C symbol").label(existing.span, "first declared here"));
        }
        if f.body.is_none() {
            sig.import = Some(symbol.into());
            sig.unsafe_ = true
        } else {
            sig.export = Some(symbol.into())
        }
        Ok(())
    }
    pub fn libraries(&self) -> Vec<String> {
        let mut libs = vec![];
        for item in self.items.values() {
            if let Some(lib) = item.attr("link")
                && !libs.iter().any(|s| s == lib)
            {
                libs.push(lib.to_owned())
            }
        }
        libs
    }
    pub fn header(&self) -> String {
        let mut text = String::new();
        let mut seen = std::collections::BTreeSet::new();
        for sig in self.functions.values().filter(|s| s.export.is_some()) {
            for ty in sig.args.iter().chain([&sig.output]) {
                self.emit_record(ty, &mut seen, &mut text);
            }
        }
        // Follow pointer-only edges after the by-value declaration order is fixed.
        let mut pending = seen.iter().cloned().collect::<Vec<_>>();
        let mut expanded = std::collections::BTreeSet::new();
        while let Some(name) = pending.pop() {
            if !expanded.insert(name.clone()) {
                continue;
            }
            for m in &self.defs[&name].fields {
                let mut stack = vec![&m.ty];
                while let Some(ty) = stack.pop() {
                    match ty {
                        Ty::Array(t, _) | Ty::Raw(_, t) => stack.push(t),
                        Ty::Fn(args, ret) => {
                            stack.extend(args);
                            stack.push(ret);
                        }
                        _ if self.c_record(ty) => {
                            let before = seen.len();
                            self.emit_record(ty, &mut seen, &mut text);
                            if seen.len() > before {
                                pending.extend(seen.difference(&expanded).cloned());
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        // Tags first encountered in callback prototypes have prototype scope in C.
        // Declare every reachable tag at file scope before defining any fields.
        let mut header = String::from("#pragma once\n#include <stdint.h>\n#include <stddef.h>\n\n");
        let _ = writeln!(
            header,
            "#if UINTPTR_MAX != UINT{}_MAX\n#error \"tep header requires a {}-bit target\"\n#endif",
            self.config.pointer_width, self.config.pointer_width
        );
        for tag in seen {
            let _ = writeln!(header, "{};", self.spelling(&Ty::adt(&tag, vec![])));
        }
        header.push_str(&text);
        let mut text = header;
        for (key, sig) in &self.functions {
            let Some(symbol) = &sig.export else { continue };
            let item = &self.items[key];
            let ItemKind::Function(f) = &item.kind else {
                unreachable!()
            };
            if !item.doc.is_empty() {
                let _ = writeln!(text, "/* {} */", item.doc.replace("*/", "* /"));
            }
            let mut params = sig
                .args
                .iter()
                .zip(&f.args)
                .map(|(ty, (n, _))| {
                    if c_keyword(&n.kind) {
                        self.declarator(ty, "")
                    } else {
                        self.declarator(ty, &n.kind)
                    }
                })
                .collect::<Vec<_>>()
                .join(", ");
            if params.is_empty() {
                params.push_str("void")
            }
            let _ = writeln!(
                text,
                "{};",
                self.declarator(&sig.output, &format!("{symbol}({params})"))
            );
        }
        text
    }
    fn declarator(&self, ty: &Ty, name: &str) -> String {
        match ty {
            Ty::Array(..) => {
                let mut dims = String::new();
                let mut inner = ty;
                while let Ty::Array(t, n) = inner {
                    let _ = write!(dims, "[{n}]");
                    inner = t;
                }
                self.declarator(inner, &format!("{name}{dims}"))
            }
            Ty::Fn(args, ret) => {
                let params = if args.is_empty() {
                    "void".into()
                } else {
                    args.iter()
                        .map(|a| self.declarator(a, ""))
                        .collect::<Vec<_>>()
                        .join(", ")
                };
                let inner = if name.is_empty() {
                    "(*)".into()
                } else {
                    format!("(*{name})")
                };
                self.declarator(ret, &format!("{inner}({params})"))
            }
            _ => {
                if name.is_empty() {
                    self.spelling(ty)
                } else {
                    format!("{} {name}", self.spelling(ty))
                }
            }
        }
    }

    fn spelling(&self, ty: &Ty) -> String {
        match ty {
            Ty::Unit => "void".into(),
            Ty::Float(32) => "float".into(),
            Ty::Float(64) => "double".into(),
            Ty::Int(i) if i.bits == 0 => {
                if i.signed {
                    "ptrdiff_t".into()
                } else {
                    "size_t".into()
                }
            }
            Ty::Int(i) => format!("{}int{}_t", if i.signed { "" } else { "u" }, i.bits),
            Ty::Adt(n, _) => {
                let kind = if self.defs[n].storage.union {
                    "union"
                } else {
                    "struct"
                };
                if let Some(rest) = n.strip_prefix("__") {
                    format!("{kind} tep_{rest}")
                } else {
                    format!("{kind} {n}")
                }
            }
            Ty::Raw(m, t) => match t.as_ref() {
                Ty::Raw(..) => {
                    if *m {
                        format!("{}*", self.spelling(t))
                    } else {
                        format!("{} const *", self.spelling(t))
                    }
                }
                _ => format!("{}{} *", if *m { "" } else { "const " }, self.spelling(t)),
            },
            _ => unreachable!("validated C header type"),
        }
    }
}
