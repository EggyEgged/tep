//! Collection builders are expression scopes. Reuse the regular loop, call,
//! move and cleanup paths, including on early returns from the element code.
use super::*;

#[derive(Clone, Copy, PartialEq)]
enum Builder {
    List,
    Map,
    Set,
}

fn call(receiver: &str, method: &str, args: Vec<Expr>, span: Span) -> Expr {
    let receiver = Expr::new(ExprKind::Name(receiver.into()), span);
    let method = ExprKind::Field(Box::new(receiver), Name::new(method.into(), span));
    Expr::new(
        ExprKind::Call(
            Box::new(Expr::new(method, span)),
            args.into_iter().map(|v| (None, v)).collect(),
        ),
        span,
    )
}

impl Parser<'_> {
    pub(super) fn list_expression(&mut self, start: Span) -> DResult<ExprKind> {
        self.collection(start, true)
    }

    pub(super) fn brace_expression(&mut self, start: Span) -> DResult<ExprKind> {
        self.collection(start, false)
    }

    fn collection(&mut self, start: Span, list: bool) -> DResult<ExprKind> {
        let close = if list { "]" } else { "}" };
        let mut builder = list.then_some(Builder::List);
        // Names beginning with '__' cannot originate in user source.
        let output = format!("__collection_{}", self.pos);
        let mut entries = vec![];
        let mut clauses = vec![];
        let mut has_spread = false;
        while !self.at(close) {
            let spread = self.eat("..");
            let key = self.expr()?;
            if list && entries.is_empty() && !spread && self.eat(";") {
                let count = if self.is(Kind::Integer) {
                    let t = self.bump();
                    Name::new(t.raw.clone(), t.span)
                } else {
                    self.name()?
                };
                self.require("]")?;
                return Ok(ExprKind::Repeat(Box::new(key), count));
            }
            let mut args = vec![key];
            if !spread && !list {
                let kind = if self.eat(":") {
                    args.push(self.expr()?);
                    Builder::Map
                } else {
                    Builder::Set
                };
                if *builder.get_or_insert(kind) != kind {
                    return Err(Diagnostic::new(
                        "E0103",
                        args[0].span,
                        "cannot mix set elements and dictionary entries",
                    ));
                }
            }
            entries.push((args, spread));
            has_spread |= spread;
            if self.at("for") {
                if entries.len() != 1 || spread {
                    return Err(Diagnostic::new(
                        "E0103",
                        self.span(),
                        "a comprehension needs one element or key-value pair before 'for'",
                    ));
                }
                while matches!(self.raw(), "for" | "if") {
                    if self.depth + clauses.len() >= 64 {
                        return Err(Diagnostic::new(
                            "E0103",
                            self.span(),
                            "too many nested comprehension clauses",
                        ));
                    }
                    let pat = if self.bump().raw == "for" {
                        let pat = self.pattern()?;
                        self.require("in")?;
                        Some(pat)
                    } else {
                        None
                    };
                    clauses.push((pat, self.expr()?));
                }
                break;
            }
            if !self.eat(",") {
                break;
            }
        }
        self.require(close)?;
        if list && clauses.is_empty() && !has_spread {
            return Ok(ExprKind::List(
                entries.into_iter().flat_map(|(args, _)| args).collect(),
            ));
        }
        let span = self.since(start);
        let builder = builder.unwrap_or(Builder::Map);
        let init = match builder {
            Builder::List => Expr::new(ExprKind::List(vec![]), start),
            Builder::Map => call("HashMap", "new", vec![], start),
            Builder::Set => call("HashSet", "new", vec![], start),
        };
        let mut body = vec![Stmt::new(
            StmtKind::Bind {
                mutable: true,
                pat: Pattern::new(PatKind::Bind(output.clone()), start),
                ty: None,
                value: init,
            },
            start,
        )];
        let insert = |mut args: Vec<Expr>, s| {
            // A static call lets the key constrain K before Eq and Hash
            // obligations are checked, including when insertion is in a loop.
            let value = if list {
                call(&output, "push", args, s)
            } else {
                let owner = if builder == Builder::Map {
                    "HashMap"
                } else {
                    "HashSet"
                };
                let dest = Expr::new(ExprKind::Name(output.clone()), s);
                args.insert(
                    0,
                    Expr::new(ExprKind::Unary("&mut".into(), Box::new(dest)), s),
                );
                call(owner, "insert", args, s)
            };
            // Discard a replaced value at the end of this statement.
            Stmt::new(
                StmtKind::Bind {
                    mutable: false,
                    pat: Pattern::new(PatKind::Wild, s),
                    ty: None,
                    value,
                },
                s,
            )
        };
        for (mut args, spread) in entries {
            let s = args[0].span;
            if spread {
                let source = args.remove(0);
                let mut pats = vec![];
                for i in 0..if builder == Builder::Map { 2 } else { 1 } {
                    let name = format!("{output}_{i}");
                    pats.push(Pattern::new(PatKind::Bind(name.clone()), s));
                    args.push(Expr::new(ExprKind::Name(name), s));
                }
                let pat = if builder == Builder::Map {
                    Pattern::new(PatKind::Tuple(pats), s)
                } else {
                    pats.remove(0)
                };
                body.push(Stmt::new(
                    StmtKind::For(pat, source, vec![insert(args, s)]),
                    s,
                ));
            } else {
                // Hash tables own literal string keys. Values keep normal
                // literal inference and no existing owner is ever cloned.
                if !list && matches!(args[0].kind, ExprKind::Lit(Literal::Text(_))) {
                    let key = args.remove(0);
                    args.insert(0, call("String", "from", vec![key], s));
                }
                let mut inner = insert(args, s);
                for (pat, expr) in clauses.drain(..).rev() {
                    let location = expr.span;
                    let kind = match pat {
                        Some(pat) => StmtKind::For(pat, expr, vec![inner]),
                        None => StmtKind::If(vec![(expr, vec![inner])], None),
                    };
                    inner = Stmt::new(kind, location);
                }
                body.push(inner);
            }
        }
        body.push(Stmt::new(
            StmtKind::Expr(Expr::new(ExprKind::Name(output), span)),
            span,
        ));
        Ok(ExprKind::Match(
            Box::new(Expr::new(ExprKind::Tuple(vec![]), start)),
            vec![Case {
                pat: Pattern::new(PatKind::Wild, start),
                guard: None,
                body,
            }],
        ))
    }
}
