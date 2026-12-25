use super::*;

fn precedence(op: &str) -> u8 {
    match op {
        "or" => 1,
        "and" => 2,
        "==" | "!=" | "<" | "<=" | ">" | ">=" => 3,
        ".." | "..=" => 4,
        "|" => 5,
        "^" => 6,
        "&" => 7,
        "<<" | ">>" => 8,
        "+" | "-" => 9,
        "*" | "/" | "%" => 10,
        _ => 0,
    }
}

impl Parser<'_> {
    // Keep consecutive propagation at the end of an expression.
    fn fallback(&self) -> bool {
        self.at("?")
            && self.look(1).raw == "?"
            && !matches!(self.look(2).kind, Kind::Nl | Kind::Eof | Kind::Dedent)
            && !matches!(
                self.look(2).raw.as_str(),
                ")" | "]" | "}" | "," | ":" | "." | "?"
            )
    }
    pub(super) fn expr(&mut self) -> DResult<Expr> {
        let value = self.binary(1)?;
        if self.fallback() {
            self.bump();
            self.bump();
            let fallback = self.nested(Self::expr)?;
            return Ok(optional(value, None, None, Some(fallback)));
        }
        Ok(value)
    }
    fn binary(&mut self, min: u8) -> DResult<Expr> {
        self.nested(|p| {
            let start = p.span();
            let mut left = p.prefix()?;
            let mut prev = 0;
            let mut chain = 0;
            loop {
                // A suite already consumed its terminating newline. Do
                // not combine the next statement with this expression.
                if p.tokens[p.pos - 1].kind == Kind::Dedent {
                    break;
                }
                let prec = precedence(p.raw());
                if prec < min {
                    break;
                }
                if matches!(prec, 3 | 4) && prec == prev {
                    return Err(Diagnostic::new(
                        "E0103",
                        p.span(),
                        "comparisons and ranges cannot be chained",
                    )
                    .help("combine two comparisons using 'and'"));
                }
                chain += 1;
                if chain > 128 {
                    return Err(Diagnostic::new(
                        "E0103",
                        p.span(),
                        "expression is too long, introduce a local binding",
                    ));
                }
                let op = p.bump().raw.clone();
                let right = p.binary(prec + 1)?;
                left = Expr::new(
                    ExprKind::Binary(op, Box::new(left), Box::new(right)),
                    p.since(start),
                );
                prev = prec;
            }
            Ok(left)
        })
    }
    fn prefix(&mut self) -> DResult<Expr> {
        let start = self.span();
        if self.eat("await") {
            let inner = self.postfix(false)?;
            let awaited = Expr::new(ExprKind::Await(Box::new(inner)), self.since(start));
            return self.postfix_tail(start, awaited, true);
        }
        if matches!(self.raw(), "-" | "not" | "~" | "*" | "&") {
            let mut op = self.bump().raw.clone();
            if op == "&" && self.eat("mut") {
                op.push_str("mut")
            }
            let expr = self.nested(Self::prefix)?;
            return Ok(Expr::new(
                ExprKind::Unary(op, Box::new(expr)),
                self.since(start),
            ));
        }
        self.postfix(true)
    }
    fn postfix(&mut self, allow_try: bool) -> DResult<Expr> {
        let start = self.span();
        let expr = self.primary()?;
        self.postfix_tail(start, expr, allow_try)
    }
    fn actuals(&mut self) -> DResult<Vec<(Option<Name>, Expr)>> {
        self.comma_list(")", |p| {
            let label = if p.at("..") {
                Some(Name::new("..".into(), p.bump().span))
            } else if p.is(Kind::Name) && p.look(1).raw == "=" {
                let name = p.name()?;
                p.require("=")?;
                Some(name)
            } else {
                None
            };
            Ok((label, p.expr()?))
        })
    }
    fn postfix_tail(&mut self, start: Span, mut expr: Expr, allow_try: bool) -> DResult<Expr> {
        let mut chain = 0;
        while self.tokens[self.pos - 1].kind != Kind::Dedent {
            let kind = if self.look(1).raw != "?" && self.eat(".") {
                let field = if self.is(Kind::Integer) {
                    let t = self.bump();
                    Name::new(t.raw.clone(), t.span)
                } else {
                    self.name()?
                };
                ExprKind::Field(Box::new(expr), field)
            } else if self.eat("(") {
                let args = self.actuals()?;
                ExprKind::Call(Box::new(expr), args)
            } else if self.eat("[") {
                let index = self.expr()?;
                self.require("]")?;
                ExprKind::Index(Box::new(expr), Box::new(index))
            } else if self.at(".") && self.look(1).raw == "?" {
                self.bump();
                self.bump();
                let field = self.name()?;
                let args = if self.eat("(") {
                    Some(self.actuals()?)
                } else {
                    None
                };
                expr = optional(expr, Some(field), args, None);
                chain += 1;
                if chain > 64 {
                    return Err(Diagnostic::new(
                        "E0103",
                        start,
                        "optional chain is too long",
                    ));
                }
                continue;
            } else if allow_try && !self.fallback() && self.eat("?") {
                ExprKind::Try(Box::new(expr))
            } else {
                break;
            };
            expr = Expr::new(kind, self.since(start));
            chain += 1;
            if chain > 128 {
                return Err(Diagnostic::new("E0103", start, "postfix chain is too long"));
            }
        }
        Ok(expr)
    }
    pub(super) fn literal(&mut self) -> Option<Literal> {
        let t = self.token();
        let lit = match t.kind {
            Kind::Integer => Literal::Int(t.raw.clone()),
            Kind::Float => Literal::Float(t.raw.clone()),
            Kind::Char => Literal::Char(t.value().chars().next()?),
            Kind::Text => Literal::Text(t.value().into()),
            Kind::Keyword if matches!(self.raw(), "true" | "false") => {
                Literal::Bool(self.at("true"))
            }
            _ => return None,
        };
        self.bump();
        Some(lit)
    }
    fn primary(&mut self) -> DResult<Expr> {
        let start = self.span();
        let kind = if let Some(lit) = self.literal() {
            ExprKind::Lit(lit)
        } else if self.is(Kind::Format) {
            let tok = self.bump();
            let parts =
                format_parts(tok.value()).ok_or_else(|| self.expected("a valid format field"))?;
            let mut items = Vec::with_capacity(parts.len());
            for part in parts {
                match part {
                    FormatPart::Text(s) => items.push(FormatItem::Text(s)),
                    FormatPart::Expr(raw, _offset) => {
                        let (raw, spec) = super::spec::split(&raw, tok.span)?;
                        let sub_src = Source::new(self.src.id, &self.src.path, raw);
                        let (sub_tokens, lex_errs) = lex(&sub_src);
                        if !lex_errs.is_empty() {
                            return Err(Diagnostic::new(
                                "E0103",
                                tok.span,
                                format!(
                                    "invalid expression in format string: {}",
                                    lex_errs[0].message
                                ),
                            ));
                        }
                        let mut sub = Parser {
                            src: &sub_src,
                            tokens: sub_tokens
                                .iter()
                                .filter(|t| !matches!(t.kind, Kind::Doc | Kind::Comment))
                                .collect(),
                            pos: 0,
                            errors: vec![],
                            depth: self.depth + 1,
                        };
                        let mut expr = sub.expr().map_err(|e| {
                            Diagnostic::new(
                                e.code,
                                tok.span,
                                format!("invalid expression in format string: {}", e.message),
                            )
                        })?;
                        if sub.is(Kind::Nl) {
                            sub.bump();
                        }
                        if !sub.is(Kind::Eof) {
                            return Err(Diagnostic::new(
                                "E0103",
                                tok.span,
                                "unexpected trailing tokens in format expression",
                            ));
                        }
                        if !sub.errors.is_empty() {
                            return Err(Diagnostic::new(
                                sub.errors[0].code,
                                tok.span,
                                format!(
                                    "invalid expression in format string: {}",
                                    sub.errors[0].message
                                ),
                            ));
                        }
                        reset_expr_spans(&mut expr, tok.span);
                        items.push(FormatItem::Expr(expr, spec));
                    }
                }
            }
            ExprKind::Format(items)
        } else if self.eat("if") {
            self.if_expression(start)?
        } else if self.eat("match") {
            let (subject, cases) = self.match_body()?;
            ExprKind::Match(Box::new(subject), cases)
        } else if self.eat(".") {
            ExprKind::Name(format!(".{}", self.name()?.kind))
        } else if self.at("self") || (self.is(Kind::Name) && !self.at("_")) {
            ExprKind::Name(self.bump().raw.clone())
        } else if self.eat("[") {
            self.list_expression(start)?
        } else if self.eat("{") {
            self.brace_expression(start)?
        } else if self.eat("(") {
            let mut elements = vec![];
            if !self.eat(")") {
                let mut first = self.expr()?;
                if self.eat(")") {
                    first.span = self.since(start);
                    return Ok(first);
                }
                self.require(",")?;
                elements.push(first);
                elements.extend(self.comma_list(")", Self::expr)?);
            }
            ExprKind::Tuple(elements)
        } else if self.at("|") || self.at("move") {
            let by_move = self.eat("move");
            self.require("|")?;
            let args = self.comma_list("|", Self::name)?;
            let body = if self.at(":") {
                let body = self.block()?;
                Expr::new(
                    ExprKind::Match(
                        Box::new(Expr::new(ExprKind::Tuple(vec![]), start)),
                        vec![Case {
                            pat: Pattern::new(PatKind::Wild, start),
                            guard: None,
                            body,
                        }],
                    ),
                    self.since(start),
                )
            } else {
                self.expr()?
            };
            ExprKind::Closure(by_move, args, Box::new(body))
        } else {
            return Err(self.expected("an expression"));
        };
        Ok(Expr::new(kind, self.since(start)))
    }
}

impl Parser<'_> {
    fn if_expression(&mut self, start: Span) -> DResult<ExprKind> {
        if self.eat("let") {
            let (subject, cases) = self.let_cases(false)?;
            if cases[1].body.is_empty() {
                return Err(self.expected("'else' after an if let expression"));
            }
            return Ok(ExprKind::Match(Box::new(subject), cases));
        }
        let subject = self.expr()?;
        let yes = self.block()?;
        let no = if self.at("elif") {
            let branch = self.bump().span;
            let inner = self.nested(|p| p.if_expression(branch))?;
            let span = self.since(branch);
            vec![Stmt::new(StmtKind::Expr(Expr::new(inner, span)), span)]
        } else {
            self.require("else")?;
            self.block()?
        };
        let arm = |value, body| Case {
            pat: Pattern::new(PatKind::Lit(Literal::Bool(value)), start),
            guard: None,
            body,
        };
        Ok(ExprKind::Match(
            Box::new(subject),
            vec![arm(true, yes), arm(false, no)],
        ))
    }
}

fn reset_expr_spans(expr: &mut Expr, span: Span) {
    expr.span = span;
    match &mut expr.kind {
        ExprKind::Name(_) | ExprKind::Lit(_) => {}
        ExprKind::Format(items) => {
            for item in items {
                if let FormatItem::Expr(e, _) = item {
                    reset_expr_spans(e, span);
                }
            }
        }
        ExprKind::Repeat(x, n) => {
            reset_expr_spans(x, span);
            n.span = span;
        }
        ExprKind::List(xs) | ExprKind::Tuple(xs) => {
            for x in xs {
                reset_expr_spans(x, span);
            }
        }
        ExprKind::Unary(_, x) | ExprKind::Try(x) | ExprKind::Await(x) => reset_expr_spans(x, span),
        ExprKind::Binary(_, a, b) | ExprKind::Index(a, b) => {
            reset_expr_spans(a, span);
            reset_expr_spans(b, span);
        }
        ExprKind::Call(f, args) => {
            reset_expr_spans(f, span);
            for (n, a) in args {
                if let Some(n) = n {
                    n.span = span;
                }
                reset_expr_spans(a, span);
            }
        }
        ExprKind::Field(base, name) => {
            reset_expr_spans(base, span);
            name.span = span;
        }
        ExprKind::Match(subj, cases) => {
            reset_expr_spans(subj, span);
            for c in cases {
                reset_pat_spans(&mut c.pat, span);
                if let Some(g) = &mut c.guard {
                    reset_expr_spans(g, span);
                }
                reset_block_spans(&mut c.body, span);
            }
        }
        ExprKind::Closure(_, params, body) => {
            for p in params {
                p.span = span;
            }
            reset_expr_spans(body, span);
        }
    }
}

fn reset_pat_spans(pat: &mut Pattern, span: Span) {
    pat.span = span;
    match &mut pat.kind {
        PatKind::Wild | PatKind::Bind(_) | PatKind::Lit(_) | PatKind::Range(..) => {}
        PatKind::At(n, sub) => {
            n.span = span;
            reset_pat_spans(sub, span);
        }
        PatKind::Path(path, args) => {
            for p in path {
                p.span = span;
            }
            if let Some(args) = args {
                for a in args {
                    reset_pat_spans(a, span);
                }
            }
        }
        PatKind::Record(path, fields, _) => {
            for p in path {
                p.span = span;
            }
            for (n, p) in fields {
                n.span = span;
                reset_pat_spans(p, span);
            }
        }
        PatKind::Tuple(ps) | PatKind::Or(ps) | PatKind::Sequence(ps, _) => {
            for p in ps {
                reset_pat_spans(p, span);
            }
        }
    }
}

fn reset_block_spans(block: &mut Block, span: Span) {
    for s in block {
        s.span = span;
        match &mut s.kind {
            StmtKind::Bind { pat, value, .. } => {
                reset_pat_spans(pat, span);
                reset_expr_spans(value, span);
            }
            StmtKind::Assign(a, _, b) => {
                reset_expr_spans(a, span);
                reset_expr_spans(b, span);
            }
            StmtKind::Expr(e) | StmtKind::Return(Some(e)) => reset_expr_spans(e, span),
            StmtKind::Return(None) | StmtKind::Break | StmtKind::Continue | StmtKind::Pass => {}
            StmtKind::If(branches, other) => {
                for (c, b) in branches {
                    reset_expr_spans(c, span);
                    reset_block_spans(b, span);
                }
                if let Some(b) = other {
                    reset_block_spans(b, span);
                }
            }
            StmtKind::While(c, b) => {
                reset_expr_spans(c, span);
                reset_block_spans(b, span);
            }
            StmtKind::For(p, e, b) => {
                reset_pat_spans(p, span);
                reset_expr_spans(e, span);
                reset_block_spans(b, span);
            }
            StmtKind::Match(e, cases) => {
                reset_expr_spans(e, span);
                for c in cases {
                    reset_pat_spans(&mut c.pat, span);
                    if let Some(g) = &mut c.guard {
                        reset_expr_spans(g, span);
                    }
                    reset_block_spans(&mut c.body, span);
                }
            }
            StmtKind::Unsafe(b) => reset_block_spans(b, span),
        }
    }
}

// One move of the Option, lazy fallback, ordinary arm cleanup.
fn optional(
    subject: Expr,
    field: Option<Name>,
    args: Option<Vec<(Option<Name>, Expr)>>,
    fallback: Option<Expr>,
) -> Expr {
    let span = subject.span.join(
        field
            .as_ref()
            .map(|f| f.span)
            .unwrap_or_else(|| fallback.as_ref().unwrap().span),
    );
    let value = Expr::new(ExprKind::Name("__present".into()), span);
    let some = if let Some(field) = field {
        let access = Expr::new(ExprKind::Field(Box::new(value), field), span);
        let access = if let Some(args) = args {
            Expr::new(ExprKind::Call(Box::new(access), args), span)
        } else {
            access
        };
        Expr::new(
            ExprKind::Call(
                Box::new(Expr::new(ExprKind::Name("Some".into()), span)),
                vec![(None, access)],
            ),
            span,
        )
    } else {
        value
    };
    let arm = |name: &str, pattern, result| Case {
        pat: Pattern::new(
            PatKind::Path(vec![Name::new(name.into(), span)], pattern),
            span,
        ),
        guard: None,
        body: vec![Stmt::new(StmtKind::Expr(result), span)],
    };
    Expr::new(
        ExprKind::Match(
            Box::new(subject),
            vec![
                arm(
                    "Some",
                    Some(vec![Pattern::new(PatKind::Bind("__present".into()), span)]),
                    some,
                ),
                arm(
                    "None",
                    None,
                    fallback.unwrap_or_else(|| Expr::new(ExprKind::Name("None".into()), span)),
                ),
            ],
        ),
        span,
    )
}
