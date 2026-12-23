use super::*;

fn precedence(op: &str) -> u8 {
    match op {
        "or" => 1,
        "and" => 2,
        "==" | "!=" | "<" | "<=" | ">" | ">=" => 3,
        ".." => 4,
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
    pub(super) fn expr(&mut self) -> DResult<Expr> {
        self.binary(1)
    }
    fn binary(&mut self, min: u8) -> DResult<Expr> {
        self.nested(|p| {
            let start = p.span();
            let mut left = p.prefix()?;
            let mut prev = 0;
            let mut chain = 0;
            loop {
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
        let mut expr = self.primary()?;
        let mut chain = 0;
        loop {
            let kind = if self.eat(".") {
                let field = if self.is(Kind::Integer) {
                    let t = self.bump();
                    Name::new(t.raw.clone(), t.span)
                } else {
                    self.name()?
                };
                ExprKind::Field(Box::new(expr), field)
            } else if self.eat("(") {
                let args = self.comma_list(")", |p| {
                    let label = if p.is(Kind::Name) && p.look(1).raw == "=" {
                        let name = p.name()?;
                        p.require("=")?;
                        Some(name)
                    } else {
                        None
                    };
                    Ok((label, p.expr()?))
                })?;
                ExprKind::Call(Box::new(expr), args)
            } else if self.eat("[") {
                let index = self.expr()?;
                self.require("]")?;
                ExprKind::Index(Box::new(expr), Box::new(index))
            } else if self.eat("?") {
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
            let parts = format_parts(self.bump().value())
                .ok_or_else(|| self.expected("a valid format field"))?;
            ExprKind::Format(parts)
        } else if self.at("self") || (self.is(Kind::Name) && !self.at("_")) {
            ExprKind::Name(self.bump().raw.clone())
        } else if self.eat("[") {
            ExprKind::List(self.comma_list("]", Self::expr)?)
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
            ExprKind::Closure(by_move, args, Box::new(self.expr()?))
        } else {
            return Err(self.expected("an expression"));
        };
        Ok(Expr::new(kind, self.since(start)))
    }
}
