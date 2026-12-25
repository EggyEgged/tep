use super::*;
use tep_frontend::ast::*;
type Checked<T> = Result<T, Vec<Diagnostic>>;
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Policy {
    #[default]
    Pass,
    Panic,
    Fail,
    Snapshot,
}
fn error(item: &Item, msg: &str) -> Vec<Diagnostic> {
    vec![Diagnostic::new("E0901", item.span, msg)]
}
impl Policy {
    pub fn parse(item: &Item) -> Checked<Self> {
        let mut policy = Self::Pass;
        for (attr, kind) in [
            ("should_panic", Self::Panic),
            ("should_fail", Self::Fail),
            ("snapshot", Self::Snapshot),
        ] {
            if item.attr(attr).is_some() {
                if policy != Self::Pass {
                    return Err(error(item, "choose one expected test outcome"));
                }
                policy = kind
            }
        }
        Ok(policy)
    }
}
/// Lower test inputs to ordinary bindings and loops, preserving test body spans.
pub fn expand(item: &Item, label: &str, body: &Block) -> Checked<Vec<(String, Block)>> {
    let span = item.name.span;
    let bind = |name: &str, value| {
        Stmt::new(
            StmtKind::Bind {
                mutable: false,
                pat: Pattern::new(PatKind::Bind(name.into()), span),
                ty: None,
                value,
            },
            span,
        )
    };
    let literal = |n: i32| {
        let int = Expr::new(
            ExprKind::Lit(Literal::Int(n.unsigned_abs().to_string())),
            span,
        );
        if n < 0 {
            Expr::new(ExprKind::Unary("-".into(), Box::new(int)), span)
        } else {
            int
        }
    };
    let mut block = body.clone();
    if let Some(name) = item.attr("fixture") {
        if !tep_frontend::lexer::valid_name(name) {
            return Err(error(item, "expected a fixture function name"));
        }
        let fun = Expr::new(ExprKind::Name(name.into()), span);
        block.insert(
            0,
            bind(
                "fixture",
                Expr::new(ExprKind::Call(Box::new(fun), vec![]), span),
            ),
        );
    }
    if let Some(cases) = item.attr("cases") {
        if item.attr("property").is_some() || cases.split(',').count() > 64 {
            return Err(error(item, "choose up to 64 cases or a property"));
        }
        let mut result = Vec::new();
        for case in cases.split(',') {
            let n = case
                .trim()
                .parse::<i32>()
                .map_err(|_| error(item, "expected comma-separated i32 inputs"))?;
            let mut b = block.clone();
            b.insert(0, bind("sample", literal(n)));
            result.push((format!("{label} [{n}]"), b));
        }
        return Ok(result);
    }
    if let Some(seed) = item.attr("property") {
        let mut state = seed
            .parse::<u32>()
            .map_err(|_| error(item, "expected a decimal u32 seed"))?;
        let mut values = vec![literal(0), literal(-1), literal(1)];
        for _ in 0..61 {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            values.push(literal((state >> 16) as i16 as i32));
        }
        let pat = Pattern::new(PatKind::Bind("sample".into()), span);
        let list = Expr::new(ExprKind::List(values), span);
        block = vec![Stmt::new(StmtKind::For(pat, list, block), span)];
        return Ok(vec![(format!("{label} [seed {seed}]"), block)]);
    }
    Ok(vec![(label.into(), block)])
}
