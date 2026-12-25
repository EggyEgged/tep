use super::*;

impl Parser<'_> {
    pub(super) fn item(&mut self, context: Context) -> DResult<Item> {
        let start = self.span();
        let doc = self.doc();
        let mut attrs: Vec<Attribute> = vec![];
        while self.eat("@") {
            let name = self.name()?;
            if attrs.iter().any(|a| a.name.kind == name.kind) {
                return Err(Diagnostic::new("E0103", name.span, "duplicate attribute"));
            }
            let value = match name.kind.as_str() {
                "derive" => {
                    self.require("(")?;
                    let traits = self.comma_list(")", Self::name)?;
                    if traits.is_empty() {
                        return Err(Diagnostic::new("E0110", name.span, "empty derive list"));
                    }
                    Some(
                        traits
                            .into_iter()
                            .map(|n| n.kind)
                            .collect::<Vec<_>>()
                            .join(","),
                    )
                }
                "repr" => {
                    self.require("(")?;
                    let value = self.name()?;
                    if !matches!(value.kind.as_str(), "C" | "u8" | "u16" | "u32" | "u64") {
                        return Err(Diagnostic::new(
                            "E0103",
                            value.span,
                            "unknown representation",
                        ));
                    }
                    self.require(")")?;
                    Some(value.kind)
                }
                "cases" | "fixture" | "property" | "link" | "export" | "cfg" | "cfg_not"
                | "interrupt" | "section" => {
                    self.require("(")?;
                    let value = self.take(Kind::Text, "a string")?.value().to_string();
                    self.require(")")?;
                    Some(value)
                }
                "align" => {
                    self.require("(")?;
                    let n = self.take(Kind::Integer, "an alignment in bytes")?;
                    self.require(")")?;
                    Some(n.raw.clone())
                }
                "should_panic" | "should_fail" | "snapshot" | "packed" | "non_exhaustive"
                | "variadic" => None,
                _ => return Err(Diagnostic::new("E0103", name.span, "unknown attribute")),
            };
            self.nl()?;
            attrs.push(Attribute { name, value });
        }
        let public = self.eat("pub");
        let mut params = vec![];
        let name;
        let kind = if context == Context::Module && self.eat("import") {
            let path = self.path()?;
            name = if self.eat("as") {
                self.name()?
            } else {
                path.last().unwrap().clone()
            };
            self.nl()?;
            ItemKind::Import(path)
        } else if context == Context::Module && !public && self.eat("test") {
            let t = self.take(Kind::Text, "a test label")?;
            name = Name::new(t.value().into(), t.span);
            ItemKind::Test(self.block()?)
        } else if context == Context::Module && !public && self.eat("const_assert") {
            name = Name::new(format!("assert@{}", start.start), start);
            self.require("(")?;
            let condition = self.expr()?;
            if self.eat(",") {
                let msg = self.take(Kind::Text, "a constant assertion message")?;
                attrs.push(Attribute {
                    name: Name::new("assertion_message".into(), msg.span),
                    value: Some(msg.value().to_owned()),
                });
            }
            self.require(")")?;
            let callee = Expr::new(ExprKind::Name("core.mem.assert".into()), start);
            let value = Expr::new(
                ExprKind::Call(Box::new(callee), vec![(None, condition)]),
                self.since(start),
            );
            self.nl()?;
            ItemKind::Constant(Type::unit(start), value)
        } else if matches!(context, Context::Module | Context::Impl)
            && self.look(1).raw != "fn"
            && self.eat("const")
        {
            name = self.name()?;
            self.require(":")?;
            let ty = self.ty()?;
            self.require("=")?;
            let value = self.expr()?;
            self.nl()?;
            ItemKind::Constant(ty, value)
        } else if self.eat("type") {
            name = self.name()?;
            let kind = match context {
                Context::Module => {
                    params = self.params()?;
                    self.require("=")?;
                    ItemKind::Alias(self.ty()?)
                }
                Context::Trait => ItemKind::Associated(if self.eat("=") {
                    Some(self.ty()?)
                } else {
                    None
                }),
                Context::Impl => {
                    self.require("=")?;
                    ItemKind::Associated(Some(self.ty()?))
                }
            };
            self.nl()?;
            kind
        } else if context == Context::Module && self.eat("opaque") {
            self.require("struct")?;
            name = self.name()?;
            self.nl()?;
            attrs.push(Attribute {
                name: Name::new("opaque".into(), start),
                value: None,
            });
            ItemKind::Struct(Vec::new())
        } else if context == Context::Module && (self.at("struct") || self.at("union")) {
            // A union has record syntax but a different storage and access contract.
            let keyword = self.bump();
            if keyword.raw == "union" {
                attrs.push(Attribute {
                    name: Name::new("union".into(), keyword.span),
                    value: None,
                });
            }
            name = self.name()?;
            params = self.params()?;
            self.start_suite()?;
            let mut fields = vec![];
            while !self.done() {
                let doc = self.doc();
                let mut rename = None;
                let mut ignore = false;
                while self.eat("@") {
                    let attr = self.name()?;
                    match attr.kind.as_str() {
                        "rename" if rename.is_none() && !ignore => {
                            self.require("(")?;
                            rename = Some(
                                self.take(Kind::Text, "a JSON member name")?
                                    .value()
                                    .to_string(),
                            );
                            self.require(")")?;
                        }
                        "ignore" if !ignore && rename.is_none() => ignore = true,
                        _ => {
                            return Err(Diagnostic::new(
                                "E0110",
                                attr.span,
                                "expected one field attribute, @rename or @ignore",
                            ));
                        }
                    }
                    self.nl()?;
                }
                let public = self.eat("pub");
                let name = self.name()?;
                self.require(":")?;
                let ty = self.ty()?;
                let bits = if self.eat(":") {
                    let n = self.take(Kind::Integer, "a bitfield width")?;
                    Some(Name::new(n.raw.clone(), n.span))
                } else {
                    None
                };
                let default = if self.eat("=") {
                    Some(self.expr()?)
                } else {
                    None
                };
                self.nl()?;
                fields.push(Field {
                    default,
                    rename,
                    ignore,
                    bits,
                    name,
                    ty,
                    public,
                    doc,
                });
            }
            self.end_suite()?;
            ItemKind::Struct(fields)
        } else if context == Context::Module && self.eat("enum") {
            name = self.name()?;
            params = self.params()?;
            self.start_suite()?;
            let mut variants = vec![];
            while !self.done() {
                let doc = self.doc();
                let name = self.name()?;
                let fields = if self.eat("(") {
                    if self.at(")") {
                        return Err(self.expected("a payload type"));
                    }
                    self.comma_list(")", Self::ty)?
                } else {
                    vec![]
                };
                let discriminant = if self.eat("=") {
                    let n = self.take(Kind::Integer, "an unsigned discriminant")?;
                    Some(Name::new(n.raw.clone(), n.span))
                } else {
                    None
                };
                self.nl()?;
                variants.push(Variant {
                    name,
                    fields,
                    doc,
                    discriminant,
                });
            }
            self.end_suite()?;
            ItemKind::Enum(variants)
        } else if context == Context::Module && self.eat("trait") {
            name = self.name()?;
            params = self.params()?;
            self.start_suite()?;
            let mut members = vec![];
            while !self.done() {
                members.push(self.item(Context::Trait)?);
            }
            self.end_suite()?;
            ItemKind::Trait(members)
        } else if context == Context::Module && !public && self.eat("impl") {
            params = self.params()?;
            let first = self.ty()?;
            let (interface, target) = if self.eat("for") {
                (Some(first), self.ty()?)
            } else {
                (None, first)
            };
            name = Name::new(format!("impl@{}", start.start), target.span);
            self.start_suite()?;
            let mut members = vec![];
            if self.eat("pass") {
                self.nl()?
            } else {
                while !self.done() {
                    members.push(self.item(Context::Impl)?);
                }
            }
            self.end_suite()?;
            ItemKind::Impl {
                interface,
                target,
                members,
            }
        } else {
            if context == Context::Module && self.eat("const") {
                attrs.push(Attribute {
                    name: Name::new("const".into(), start),
                    value: None,
                });
                if !self.at("fn") {
                    return Err(self.expected("fn"));
                }
            }
            let unsafe_ = context != Context::Trait && self.eat("unsafe");
            let async_ = context != Context::Trait && self.eat("async");
            let abi = if context == Context::Module && self.eat("extern") {
                Some(
                    self.take(Kind::Text, "a calling convention")?
                        .value()
                        .to_owned(),
                )
            } else {
                None
            };
            if async_ && (unsafe_ || abi.is_some()) {
                return Err(Diagnostic::new(
                    "E0103",
                    start,
                    "async functions cannot be unsafe or extern",
                ));
            }
            if !self.eat("fn") {
                return Err(self.expected("a declaration"));
            }
            name = self.name()?;
            params = self.params()?;
            self.require("(")?;
            let mut first = true;
            let mut defaults = Vec::new();
            let mut rest = false;
            let args = self.comma_list(")", |p| {
                if rest { return Err(p.expected("the end of the typed rest parameter list")); }
                let receiver = std::mem::take(&mut first) && context != Context::Module;
                if receiver && (p.at("self") || p.at("&")) {
                    let start = p.span();
                    let by_ref = p.eat("&");
                    let life = if by_ref && p.is(Kind::Life) {
                        Some(p.bump().raw.clone())
                    } else {
                        None
                    };
                    let mutable = by_ref && p.eat("mut");
                    let span = p.span();
                    p.require("self")?;
                    let mut ty = Type::named(Name::new("Self".into(), span));
                    if by_ref {
                        ty = Type::new(TypeKind::Ref(life, mutable, Box::new(ty)), p.since(start))
                    }
                    defaults.push(None);
                    Ok((Name::new("self".into(), span), ty))
                } else {
                    rest = p.eat("..");
                    let name = p.name()?;
                    p.require(":")?;
                    let mut ty = p.ty()?;
                    if rest {
                        let span = ty.span;
                        ty = Type::new(TypeKind::Path(vec![Name::new("Vec".into(),span)],vec![ty]),span);
                    }
                    let default = if !rest && p.eat("=") {
                        Some(p.expr()?)
                    } else {
                        if !rest && defaults.iter().any(Option::is_some) {
                            return Err(Diagnostic::new("E0103", name.span, "required parameters must precede defaults"));
                        }
                        None
                    };
                    if (rest || default.is_some()) && (context == Context::Trait || abi.is_some() || attrs.iter().any(|a|a.name.kind=="const")) {
                        return Err(Diagnostic::unsupported(name.span,"defaults and typed rest parameters on trait, const or foreign signatures"));
                    }
                    defaults.push(default);
                    Ok((name, ty))
                }
            })?;
            let output = if self.eat("->") {
                self.ty()?
            } else {
                Type::unit(self.span())
            };
            let body = if (abi.is_some() || context == Context::Trait) && self.is(Kind::Nl) {
                self.nl()?;
                None
            } else {
                Some(self.block()?.into())
            };
            ItemKind::Function(Function {
                defaults,
                rest,
                args,
                output,
                body,
                unsafe_,
                async_,
                abi,
            })
        };
        for attr in &attrs {
            let ok = match attr.name.kind.as_str() {
                "cases" | "fixture" | "property" | "snapshot" | "should_fail" | "should_panic" => {
                    matches!(kind, ItemKind::Test(_))
                }
                "derive" => matches!(&kind, ItemKind::Struct(_) | ItemKind::Enum(_)),
                "cfg" | "cfg_not" => context == Context::Module,
                "const" => {
                    matches!(&kind, ItemKind::Function(_)) && params.iter().all(|p| p.constant)
                }
                "assertion_message" => matches!(&kind, ItemKind::Constant(..)),
                "opaque" => matches!(&kind,ItemKind::Struct(fields) if fields.is_empty()),
                "union" | "packed" | "align" => matches!(kind, ItemKind::Struct(_)),
                "repr" if attr.value.as_deref() == Some("C") => matches!(kind, ItemKind::Struct(_)),
                "repr" | "non_exhaustive" => matches!(kind, ItemKind::Enum(_)),
                "interrupt" => {
                    context == Context::Module
                        && public
                        && params.is_empty()
                        && matches!(&kind, ItemKind::Function(f) if f.unsafe_ && f.abi.is_none() && f.body.is_some())
                }
                "section" => {
                    context == Context::Module
                        && params.is_empty()
                        && matches!(&kind, ItemKind::Function(f) if !f.async_ && f.body.is_some())
                }
                "variadic" => {
                    matches!(&kind, ItemKind::Function(f) if f.abi.as_deref()==Some("C") && f.body.is_none() && !f.args.is_empty())
                }
                "link" => {
                    matches!(&kind,ItemKind::Function(f) if f.abi.is_some()&&f.body.is_none())
                }
                "export" => {
                    matches!(&kind,ItemKind::Function(f) if f.abi.is_some()&&f.body.is_some())
                }
                _ => false,
            };
            if !ok {
                return Err(Diagnostic::new(
                    "E0103",
                    attr.name.span,
                    "attribute does not apply to this declaration",
                ));
            }
        }
        if params.iter().any(|p| p.constant)
            && !(context == Context::Module
                && (matches!(
                    kind,
                    ItemKind::Alias(_)
                        | ItemKind::Struct(_)
                        | ItemKind::Enum(_)
                        | ItemKind::Impl { .. }
                ) || matches!(&kind, ItemKind::Function(f) if f.abi.is_none())))
        {
            return Err(Diagnostic::new(
                "E0103",
                start,
                "const parameters require a module function, record, enum, type alias or impl",
            ));
        }
        Ok(Item {
            name,
            public,
            doc,
            attrs,
            params,
            kind,
            span: self.since(start),
        })
    }
    fn params(&mut self) -> DResult<Vec<Generic>> {
        if !self.eat("[") {
            return Ok(vec![]);
        }
        if self.at("]") {
            return Err(self.expected("a generic parameter"));
        }
        let mut types = false;
        self.comma_list("]", |p| {
            if p.eat("const") {
                types = true;
                let name = p.name()?;
                p.require(":")?;
                p.require("usize")?;
                return Ok(Generic {
                    constant: true,
                    name,
                    bounds: vec![],
                });
            }
            let mut bounds = vec![];
            let name = if p.is(Kind::Life) && !types {
                let t = p.bump();
                Name::new(t.raw.clone(), t.span)
            } else {
                types = true;
                let name = p.name()?;
                if p.eat(":") {
                    loop {
                        if p.is(Kind::Life) {
                            let t = p.bump();
                            bounds.push(Type::new(TypeKind::Lifetime(t.raw.clone()), t.span));
                        } else {
                            bounds.push(p.ty_path()?);
                        }
                        if !p.eat("+") {
                            break;
                        }
                    }
                }
                name
            };
            Ok(Generic {
                constant: false,
                name,
                bounds,
            })
        })
    }
    fn ty_path(&mut self) -> DResult<Type> {
        let start = self.span();
        let path = self.path()?;
        let args = if self.eat("[") {
            if self.at("]") {
                return Err(self.expected("a type argument"));
            }
            let mut types = false;
            self.comma_list("]", |p| {
                let start = p.span();
                if p.is(Kind::Life) && !types {
                    return Ok(Type::new(TypeKind::Lifetime(p.bump().raw.clone()), start));
                }
                types = true;
                if p.is(Kind::Integer) {
                    return Ok(Type::named(Name::new(p.bump().raw.clone(), start)));
                }
                if p.is(Kind::Name) && p.look(1).raw == "=" {
                    let name = p.name()?;
                    p.require("=")?;
                    let ty = p.ty()?;
                    return Ok(Type::new(
                        TypeKind::Binding(name, Box::new(ty)),
                        p.since(start),
                    ));
                }
                p.ty()
            })?
        } else {
            vec![]
        };
        Ok(Type::new(TypeKind::Path(path, args), self.since(start)))
    }
    pub(super) fn ty(&mut self) -> DResult<Type> {
        self.nested(Self::ty_inner)
    }
    fn ty_inner(&mut self) -> DResult<Type> {
        let start = self.span();
        let kind = if self.eat("&") {
            let life = if self.is(Kind::Life) {
                Some(self.bump().raw.clone())
            } else {
                None
            };
            TypeKind::Ref(life, self.eat("mut"), Box::new(self.ty()?))
        } else if self.eat("*") {
            let mutable = self.eat("mut");
            if !mutable {
                self.require("const")?;
            }
            TypeKind::Raw(mutable, Box::new(self.ty()?))
        } else if self.eat("[") {
            let inner = Box::new(self.ty()?);
            let size = if self.eat(";") {
                let start = self.span();
                let s = if self.is(Kind::Integer) {
                    self.bump().raw.clone()
                } else {
                    dotted(&self.path()?)
                };
                Some(Name::new(s, self.since(start)))
            } else {
                None
            };
            self.require("]")?;
            TypeKind::Array(inner, size)
        } else if self.eat("(") {
            let mut tys = vec![];
            if !self.eat(")") {
                tys.push(self.ty()?);
                self.require(",")?;
                tys.extend(self.comma_list(")", Self::ty)?);
            }
            TypeKind::Tuple(tys)
        } else if self.eat("fn") {
            self.require("(")?;
            let args = self.comma_list(")", Self::ty)?;
            self.require("->")?;
            TypeKind::Function(args, Box::new(self.ty()?))
        } else if self.eat("!") {
            TypeKind::Never
        } else if self.eat("dyn") {
            TypeKind::Dyn(Box::new(self.ty_path()?))
        } else {
            return self.ty_path();
        };
        Ok(Type::new(kind, self.since(start)))
    }
}
