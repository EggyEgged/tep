//! Structural derives produce ordinary implementations before name resolution.
//! Only validated identifiers and escaped text enter templates. Generated tokens
//! inherit the attribute's source span. There is no special MIR or runtime path.
use super::*;
use std::collections::BTreeSet;
use std::fmt::Write;

pub(super) fn expand(module: &mut Module, errors: &mut Vec<Diagnostic>) {
    let mut generated = Vec::new();
    let mut budget = 1_048_576usize;
    let json = module.items.iter().find_map(|it| {
        matches!(&it.kind, ItemKind::Import(path) if dotted(path) == "std.json")
            .then_some(it.name.kind.as_str())
    });
    for item in &module.items {
        if let Err(err) = expand_item(item, json, &mut generated, &mut budget) {
            errors.push(err);
            if errors.len() == 50 {
                break;
            }
        }
    }
    module.items.extend(generated);
}

fn expand_item(
    item: &Item,
    json: Option<&str>,
    generated: &mut Vec<Item>,
    budget: &mut usize,
) -> DResult<()> {
    if !matches!(item.kind, ItemKind::Struct(_) | ItemKind::Enum(_)) {
        return Ok(());
    }
    let names = item
        .attr("derive")
        .unwrap_or_default()
        .split(',')
        .collect::<Vec<_>>();
    let has_codec = names
        .iter()
        .any(|n| matches!(*n, "Serialize" | "Deserialize"));
    if let ItemKind::Struct(fields) = &item.kind {
        let mut keys = BTreeSet::new();
        for f in fields {
            if !has_codec && (f.rename.is_some() || f.ignore) {
                return Err(Diagnostic::new(
                    "E0110",
                    f.name.span,
                    "field attributes require Serialize or Deserialize",
                ));
            }
            if has_codec && !f.ignore && !keys.insert(f.rename.as_ref().unwrap_or(&f.name.kind)) {
                return Err(Diagnostic::new(
                    "E0110",
                    f.name.span,
                    "duplicate serialized member name",
                ));
            }
        }
    }
    let Some(attr) = item.attrs.iter().find(|a| a.name.kind == "derive") else {
        return Ok(());
    };
    let span = attr.name.span;
    if item.attr("union").is_some() || item.attr("opaque").is_some() {
        return Err(Diagnostic::new(
            "E0110",
            span,
            "cannot derive for a union or opaque type",
        ));
    }
    if has_codec && json.is_none() {
        return Err(Diagnostic::new(
            "E0110",
            span,
            "JSON derivation requires 'import std.json'",
        ));
    }
    if item
        .params
        .iter()
        .any(|g| g.constant || g.name.kind.starts_with('\''))
    {
        return Err(Diagnostic::unsupported(
            span,
            "derive with lifetime or constant parameters",
        ));
    }
    let json = json.unwrap_or("json");
    let slots = match &item.kind {
        ItemKind::Struct(fields) => fields.len(),
        ItemKind::Enum(variants) => variants.iter().map(|v| v.fields.len() + 1).sum(),
        _ => unreachable!(),
    };
    // Bound multiplicative growth before copying an identifier once per slot.
    let cost = (item.name.kind.len() + json.len() + 32).saturating_mul(slots + item.params.len());
    if slots == 0 || slots > 1024 || cost > *budget {
        return Err(Diagnostic::new(
            "E0110",
            span,
            "derive expansion limit exceeded",
        ));
    }
    let mut seen = BTreeSet::new();
    for name in names {
        if !seen.insert(name) {
            return Err(Diagnostic::new(
                "E0110",
                span,
                format!("duplicate derive '{name}'"),
            ));
        }
        let interface = match name {
            "Serialize" | "Deserialize" => format!("{json}.{name}"),
            "Copy" | "Clone" | "Debug" | "Display" | "Eq" | "Ord" | "Hash" | "Default" => {
                name.to_owned()
            }
            _ => {
                return Err(Diagnostic::new(
                    "E0110",
                    span,
                    format!("unknown derive '{name}'"),
                ));
            }
        };
        let args = item
            .params
            .iter()
            .map(|g| g.name.kind.as_str())
            .collect::<Vec<_>>();
        let (params, target) = if args.is_empty() {
            (String::new(), item.name.kind.clone())
        } else {
            let bounds = args
                .iter()
                .map(|n| format!("{n}: {interface}"))
                .collect::<Vec<_>>();
            (
                format!("[{}]", bounds.join(", ")),
                format!("{}[{}]", item.name.kind, args.join(", ")),
            )
        };
        let mut source = format!("impl{params} {interface} for {target}:\n");
        emit(&mut source, item, name, json)?;
        *budget = budget
            .checked_sub(source.len())
            .ok_or_else(|| Diagnostic::new("E0110", span, "derive expansion limit exceeded"))?;
        let src = Source::new(span.file, "<derive>", source);
        let (mut tokens, failures) = lex(&src);
        if let Some(err) = failures.first() {
            return Err(Diagnostic::new(
                "E0110",
                span,
                format!("cannot derive {name}: {}", err.message),
            ));
        }
        for token in &mut tokens {
            token.span = span;
        }
        let mut parser = Parser {
            src: &src,
            tokens: tokens.iter().collect(),
            pos: 0,
            errors: vec![],
            depth: 0,
        };
        let mut implementation = parser.item(Context::Module)?;
        if !parser.is(Kind::Eof) || !parser.errors.is_empty() {
            return Err(Diagnostic::new(
                "E0110",
                span,
                format!("cannot expand derive {name}"),
            ));
        }
        // A span in the original file identifies the request, not the generated
        // signature. Preserve just the two headers for API docs and hover.
        let mut headers = src.text.lines().map(|line| Attribute {
            name: Name::new("__derived".into(), span),
            value: Some(line.trim().trim_end_matches(':').into()),
        });
        implementation.attrs.extend(headers.next());
        if let ItemKind::Impl { members, .. } = &mut implementation.kind {
            for member in members {
                member.attrs.extend(headers.next());
            }
        }
        implementation.attrs.extend(
            item.attrs
                .iter()
                .filter(|attr| matches!(attr.name.kind.as_str(), "cfg" | "cfg_not"))
                .cloned(),
        );
        generated.push(implementation);
    }
    Ok(())
}

fn emit(out: &mut String, item: &Item, name: &str, json: &str) -> DResult<()> {
    let t = &item.name.kind;
    let signature = match name {
        "Copy" => {
            out.push_str("    pass\n");
            return Ok(());
        }
        "Clone" => "clone(&self) -> Self".to_string(),
        "Debug" => "debug(&self) -> String".into(),
        "Display" => "display(&self) -> String".into(),
        "Eq" => "equals(&self, other: &Self) -> bool".into(),
        "Ord" => "less(&self, other: &Self) -> bool".into(),
        "Hash" => "hash(&self) -> usize".into(),
        "Default" => "default() -> Self".into(),
        "Serialize" => format!("serialize(&self) -> Result[{json}.Value, {json}.Error]"),
        "Deserialize" => format!("deserialize(doc: &{json}.Value) -> Result[Self, {json}.Error]"),
        _ => unreachable!(),
    };
    writeln!(out, "    fn {signature}:").unwrap();
    match &item.kind {
        ItemKind::Struct(fields) => {
            let slots = fields
                .iter()
                .map(|f| Slot {
                    field: Some(f),
                    ty: &f.ty,
                    left: format!("&self.{}", f.name.kind),
                    right: format!("&other.{}", f.name.kind),
                })
                .collect::<Vec<_>>();
            body(out, name, t, None, &slots, "        ", json)?;
        }
        ItemKind::Enum(variants) => {
            if name == "Deserialize" {
                return decode_enum(out, t, variants, json);
            }
            if name == "Default" {
                let v = &variants[0];
                let defaults = v
                    .fields
                    .iter()
                    .map(|ty| default_value(ty, None))
                    .collect::<DResult<Vec<_>>>()?;
                writeln!(out, "        return {}", variant(t, v, defaults)).unwrap();
                return Ok(());
            }
            if name == "Ord" && variants.len() > 1 {
                out.push_str("        let rank: usize = match other:\n");
                for (i, v) in variants.iter().enumerate() {
                    writeln!(
                        out,
                        "            case {}:\n                {i}",
                        variant(t, v, vec!["_".into(); v.fields.len()])
                    )
                    .unwrap();
                }
            }
            out.push_str("        match self:\n");
            for (i, v) in variants.iter().enumerate() {
                let slots = v
                    .fields
                    .iter()
                    .enumerate()
                    .map(|(j, ty)| Slot {
                        field: None,
                        ty,
                        left: format!("a{j}"),
                        right: format!("b{j}"),
                    })
                    .collect::<Vec<_>>();
                let left = variant(t, v, slots.iter().map(|s| s.left.clone()).collect());
                writeln!(out, "            case {left}:").unwrap();
                let compare = matches!(name, "Eq" | "Ord");
                let pad = if compare {
                    let right = variant(t, v, slots.iter().map(|s| s.right.clone()).collect());
                    writeln!(
                        out,
                        "                match other:\n                    case {right}:"
                    )
                    .unwrap();
                    "                        "
                } else {
                    "                "
                };
                body(out, name, t, Some((v, i)), &slots, pad, json)?;
                if compare && variants.len() > 1 {
                    let result = if name == "Eq" {
                        "false".to_string()
                    } else {
                        format!("{i} < rank")
                    };
                    writeln!(
                        out,
                        "                    case _:\n                        return {result}"
                    )
                    .unwrap();
                }
            }
        }
        _ => unreachable!(),
    }
    Ok(())
}

struct Slot<'a> {
    field: Option<&'a Field>,
    ty: &'a Type,
    left: String,
    right: String,
}

fn variant(t: &str, v: &Variant, args: Vec<String>) -> String {
    let suffix = if args.is_empty() {
        String::new()
    } else {
        format!("({})", args.join(", "))
    };
    format!("{t}.{}{suffix}", v.name.kind)
}

fn head(ty: &Type) -> String {
    if let TypeKind::Path(path, _) = &ty.kind {
        dotted(path)
    } else {
        String::new()
    }
}

fn default_value(ty: &Type, expr: Option<&Expr>) -> DResult<String> {
    if let Some(expr) = expr {
        return Ok(match &expr.kind {
            ExprKind::Lit(Literal::Int(n) | Literal::Float(n)) => n.clone(),
            ExprKind::Lit(Literal::Text(s)) => format!("{s:?}"),
            ExprKind::Lit(Literal::Bool(b)) => b.to_string(),
            ExprKind::Lit(Literal::Char(c)) => format!("{c:?}"),
            ExprKind::Unary(op, value)
                if op == "-"
                    && matches!(
                        value.kind,
                        ExprKind::Lit(Literal::Int(_) | Literal::Float(_))
                    ) =>
            {
                format!("-{}", default_value(ty, Some(value))?)
            }
            ExprKind::List(items) | ExprKind::Tuple(items) => {
                let args = items
                    .iter()
                    .map(|item| default_value(ty, Some(item)))
                    .collect::<DResult<Vec<_>>>()?
                    .join(", ");
                if matches!(expr.kind, ExprKind::List(_)) {
                    format!("[{args}]")
                } else if items.is_empty() {
                    "()".into()
                } else {
                    format!("({args},)")
                }
            }
            _ => {
                return Err(Diagnostic::unsupported(
                    expr.span,
                    "nonliteral defaults in derive",
                ));
            }
        });
    }
    Ok(match head(ty).as_str() {
        "String" => "String.new()".into(),
        "Vec" => "[]".into(),
        "Option" => "None".into(),
        "bool" => "false".into(),
        "char" => "'\\0'".into(),
        "i8" | "i16" | "i32" | "i64" | "i128" | "isize" | "u8" | "u16" | "u32" | "u64" | "u128"
        | "usize" => "0".into(),
        "f32" | "f64" => "0.0".into(),
        "" => {
            return Err(Diagnostic::unsupported(
                ty.span,
                "default for this field type",
            ));
        }
        other => format!("{other}.default()"),
    })
}

fn body(
    out: &mut String,
    name: &str,
    t: &str,
    variant_info: Option<(&Variant, usize)>,
    slots: &[Slot<'_>],
    pad: &str,
    json: &str,
) -> DResult<()> {
    match name {
        "Default" | "Clone" | "Deserialize" => {
            let mut args = Vec::new();
            if name == "Deserialize" {
                writeln!(out,"{pad}if not doc.is_object():\n{pad}    return Err({json}.invalid(\"expected object for {t}\"))").unwrap();
            }
            for (i, s) in slots.iter().enumerate() {
                let value = if name == "Clone" {
                    format!("(*{}).clone()", s.left)
                } else {
                    let f = s.field.unwrap();
                    if name == "Default" || f.ignore {
                        default_value(s.ty, f.default.as_ref())?
                    } else {
                        let key = f.rename.as_ref().unwrap_or(&f.name.kind);
                        let absent = if f.default.is_some() || head(s.ty) == "Option" {
                            default_value(s.ty, f.default.as_ref())?
                        } else {
                            let msg = format!("missing field '{key}'");
                            format!("return Err({json}.invalid({msg:?}))")
                        };
                        writeln!(
                            out,
                            "{pad}let field{i} = match doc.get_value({key:?}):
{pad}    case Some(raw):
{pad}        {json}.from_value(&raw).map_err(|e| {json}.context({key:?}, e))?
{pad}    case None:
{pad}        {absent}"
                        )
                        .unwrap();
                        format!("field{i}")
                    }
                };
                args.push(if let Some(f) = s.field {
                    format!("{}={value}", f.name.kind)
                } else {
                    value
                });
            }
            let ctor = if let Some((v, _)) = variant_info {
                variant(t, v, args)
            } else {
                format!("{t}({})", args.join(", "))
            };
            if name == "Deserialize" {
                writeln!(out, "{pad}return Ok({ctor})").unwrap();
            } else {
                writeln!(out, "{pad}return {ctor}").unwrap();
            }
        }
        "Eq" | "Ord" => {
            for s in slots {
                let (a, b) = (&s.left, &s.right);
                if name == "Eq" {
                    writeln!(
                        out,
                        "{pad}if not Eq.equals({a}, {b}):\n{pad}    return false"
                    )
                    .unwrap();
                } else {
                    writeln!(out,"{pad}if Ord.less({a}, {b}):\n{pad}    return true\n{pad}if Ord.less({b}, {a}):\n{pad}    return false").unwrap();
                }
            }
            writeln!(out, "{pad}return {}", name == "Eq").unwrap();
        }
        "Hash" => {
            let tag = variant_info.map_or(0, |(_, tag)| tag);
            writeln!(out, "{pad}var hash: usize = {tag}").unwrap();
            for s in slots {
                writeln!(
                    out,
                    "{pad}hash = hash.wrapping_mul(16777619) ^ Hash.hash({})",
                    s.left
                )
                .unwrap();
            }
            writeln!(out, "{pad}return hash").unwrap();
        }
        "Debug" | "Display" => {
            let label =
                variant_info.map_or_else(|| t.to_string(), |(v, _)| format!("{t}.{}", v.name.kind));
            if slots.is_empty() {
                writeln!(out, "{pad}return String.from({label:?})").unwrap();
                return Ok(());
            }
            writeln!(out, "{pad}var text = String.from(\"{label}(\")").unwrap();
            for (i, s) in slots.iter().enumerate() {
                let sep = if i == 0 { "" } else { ", " };
                let field = s
                    .field
                    .map_or(String::new(), |f| format!("{}=", f.name.kind));
                if !sep.is_empty() || !field.is_empty() {
                    writeln!(out, "{pad}text.push_str(\"{sep}{field}\")").unwrap();
                }
                if name == "Debug" {
                    writeln!(out, "{pad}text.push_str(&Debug.debug({}))", s.left).unwrap();
                } else {
                    writeln!(out, "{pad}text.push_str(&f\"{{{}}}\")", s.left).unwrap();
                }
            }
            writeln!(out, "{pad}text.push(')')\n{pad}return text").unwrap();
        }
        "Serialize" => {
            if let Some((v, _)) = variant_info {
                let args = slots
                    .iter()
                    .map(|s| format!("{json}.Serialize.serialize({})?", s.left))
                    .collect::<Vec<_>>();
                writeln!(
                    out,
                    "{pad}let payload: Vec[{json}.Value] = [{}]",
                    args.join(", ")
                )
                .unwrap();
                writeln!(
                    out,
                    "{pad}return {json}.object(&[(String.from({:?}), {json}.array(&payload)?)])",
                    v.name.kind
                )
                .unwrap();
            } else {
                writeln!(out, "{pad}var entries: Vec[(String, {json}.Value)] = []").unwrap();
                for f in slots.iter().filter_map(|s| s.field).filter(|f| !f.ignore) {
                    let key = f.rename.as_ref().unwrap_or(&f.name.kind);
                    writeln!(out,"{pad}entries.push((String.from({key:?}), {json}.Serialize.serialize(&self.{}).map_err(|e| {json}.context({key:?}, e))?))",f.name.kind).unwrap();
                }
                writeln!(out, "{pad}return {json}.object(&entries)").unwrap();
            }
        }
        _ => unreachable!(),
    }
    Ok(())
}

fn decode_enum(out: &mut String, t: &str, variants: &[Variant], json: &str) -> DResult<()> {
    writeln!(out,"        if not doc.is_object() or doc.len() != 1:\n            return Err({json}.invalid(\"expected one variant of {t}\"))").unwrap();
    for variant_decl in variants {
        let v = &variant_decl.name.kind;
        let count = variant_decl.fields.len();
        writeln!(
            out,
            "        match doc.get_value({v:?}):
            case Some(payload):
                if not payload.is_array() or payload.len() != {count}:
                    return Err({json}.invalid(\"expected {count} payload values for {v}\"))"
        )
        .unwrap();
        let mut args = Vec::new();
        for i in 0..count {
            writeln!(out,"                let raw{i} = payload.at_value({i}).expect(\"validated payload length\")").unwrap();
            args.push(format!(
                "{json}.from_value(&raw{i}).map_err(|e| {json}.context(\"{v}[{i}]\", e))?"
            ));
        }
        writeln!(
            out,
            "                return Ok({})\n            case None:\n                pass",
            variant(t, variant_decl, args)
        )
        .unwrap();
    }
    writeln!(
        out,
        "        return Err({json}.invalid(\"unknown variant of {t}\"))"
    )
    .unwrap();
    Ok(())
}
