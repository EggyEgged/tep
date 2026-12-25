use super::*;
impl Parser<'_> {
    pub(super) fn block(&mut self) -> DResult<Block> {
        self.nested(|p| {
            p.start_suite()?;
            let mut block = vec![];
            while !p.done() && p.errors.len() < 50 {
                let start = p.pos;
                match p.stmt() {
                    Ok(stmt) => block.push(stmt),
                    Err(err) => {
                        p.errors.push(err);
                        p.recover(start, false);
                    }
                }
            }
            p.end_suite()?;
            Ok(block)
        })
    }
    fn stmt(&mut self) -> DResult<Stmt> {
        let start = self.span();
        let kind = if self.eat("if") {
            let mut branches = vec![(self.expr()?, self.block()?)];
            while self.eat("elif") {
                branches.push((self.expr()?, self.block()?));
            }
            let fallback = if self.eat("else") {
                Some(self.block()?)
            } else {
                None
            };
            StmtKind::If(branches, fallback)
        } else if self.eat("while") {
            StmtKind::While(self.expr()?, self.block()?)
        } else if self.eat("for") {
            let pat = self.pattern()?;
            self.require("in")?;
            StmtKind::For(pat, self.expr()?, self.block()?)
        } else if self.eat("unsafe") {
            StmtKind::Unsafe(self.block()?)
        } else if self.eat("match") {
            let (expr, cases) = self.match_body()?;
            StmtKind::Match(expr, cases)
        } else {
            let mut needs_nl = true;
            let k = if self.at("let") || self.at("var") {
                let mutable = self.bump().raw == "var";
                let pat = self.pattern()?;
                let ty = if self.eat(":") {
                    Some(self.ty()?)
                } else {
                    None
                };
                self.require("=")?;
                let value = self.expr()?;
                needs_nl = !ends_with_match(&value);
                StmtKind::Bind {
                    mutable,
                    pat,
                    ty,
                    value,
                }
            } else if self.eat("pass") {
                StmtKind::Pass
            } else if self.eat("return") {
                let value = if self.is(Kind::Nl) {
                    None
                } else {
                    Some(self.expr()?)
                };
                needs_nl = !value.as_ref().is_some_and(ends_with_match);
                StmtKind::Return(value)
            } else if self.eat("break") {
                StmtKind::Break
            } else if self.eat("continue") {
                StmtKind::Continue
            } else {
                let expr = self.expr()?;
                if matches!(
                    self.raw(),
                    "=" | "+=" | "-=" | "*=" | "/=" | "%=" | "&=" | "|=" | "^=" | "<<=" | ">>="
                ) {
                    let op = self.bump().raw.clone();
                    let rhs = self.expr()?;
                    needs_nl = !ends_with_match(&rhs);
                    StmtKind::Assign(expr, op, rhs)
                } else {
                    needs_nl = !ends_with_match(&expr);
                    StmtKind::Expr(expr)
                }
            };
            let span = self.since(start);
            if needs_nl {
                self.nl()?;
            }
            return Ok(Stmt::new(k, span));
        };
        Ok(Stmt::new(kind, self.since(start)))
    }
    pub(super) fn match_body(&mut self) -> DResult<(Expr, Vec<Case>)> {
        let expr = self.expr()?;
        self.start_suite()?;
        let mut cases = vec![];
        while !self.done() {
            self.require("case")?;
            let pat = self.pattern()?;
            let guard = if self.eat("if") {
                Some(self.expr()?)
            } else {
                None
            };
            cases.push(Case {
                pat,
                guard,
                body: self.block()?,
            })
        }
        self.end_suite()?;
        Ok((expr, cases))
    }
    fn pattern(&mut self) -> DResult<Pattern> {
        self.nested(|p| {
            let start = p.span();
            let first = p.atom()?;
            if !p.at("|") {
                return Ok(first);
            }
            let mut pats = vec![first];
            while p.eat("|") {
                pats.push(p.atom()?);
            }
            Ok(Pattern::new(PatKind::Or(pats), p.since(start)))
        })
    }
    fn atom(&mut self) -> DResult<Pattern> {
        let start = self.span();
        let kind = if self.eat("_") {
            PatKind::Wild
        } else if self.eat("-") {
            let n = self.take(Kind::Integer, "an integer")?;
            PatKind::Lit(Literal::Int(format!("-{}", n.raw)))
        } else if self.is(Kind::Float) {
            return Err(self.expected("a non-floating pattern"));
        } else if let Some(lit) = self.literal() {
            PatKind::Lit(lit)
        } else if self.eat("(") {
            let mut pats = vec![];
            if !self.eat(")") {
                pats.push(self.pattern()?);
                self.require(",")?;
                pats.extend(self.comma_list(")", Self::pattern)?);
            }
            PatKind::Tuple(pats)
        } else {
            let path = self.path()?;
            if self.eat("(") {
                if self.look(1).raw == "=" {
                    let mut rest = false;
                    let mut fields = vec![];
                    while !self.at(")") {
                        if self.eat("..") {
                            rest = true;
                            self.eat(",");
                            break;
                        }
                        let name = self.name()?;
                        self.require("=")?;
                        fields.push((name, self.pattern()?));
                        if !self.eat(",") {
                            break;
                        }
                    }
                    self.require(")")?;
                    PatKind::Record(path, fields, rest)
                } else {
                    if self.at(")") {
                        return Err(self.expected("a payload pattern"));
                    }
                    PatKind::Path(path, Some(self.comma_list(")", Self::pattern)?))
                }
            } else if path.len() == 1 && !path[0].kind.as_bytes()[0].is_ascii_uppercase() {
                PatKind::Bind(path[0].kind.clone())
            } else {
                PatKind::Path(path, None)
            }
        };
        Ok(Pattern::new(kind, self.since(start)))
    }
}

fn ends_with_match(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Match(..) => true,
        ExprKind::Binary(_, _, r) | ExprKind::Unary(_, r) | ExprKind::Await(r) => {
            ends_with_match(r)
        }
        ExprKind::Closure(_, _, body) => ends_with_match(body),
        _ => false,
    }
}
