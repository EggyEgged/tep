use std::fmt::{self, Display};
use tep_frontend::{DResult, Diagnostic, Span};

#[derive(
    serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Ord, PartialOrd,
)]
pub struct Int {
    pub signed: bool,
    /// A zero width denotes a pointer-sized integer.
    pub bits: u8,
}

impl Int {
    pub const I32: Self = Self {
        signed: true,
        bits: 32,
    };
    pub const U32: Self = Self {
        signed: false,
        bits: 32,
    };
    pub const USIZE: Self = Self {
        signed: false,
        bits: 0,
    };
    pub fn width(self, ptr: u8) -> u8 {
        if self.bits == 0 { ptr } else { self.bits }
    }
    pub fn mask(self, ptr: u8) -> u128 {
        u128::MAX >> (128 - self.width(ptr))
    }
    pub fn max(self, ptr: u8) -> u128 {
        self.mask(ptr) >> (self.signed as u8)
    }
    pub fn min_bits(self, ptr: u8) -> u128 {
        if self.signed { self.max(ptr) + 1 } else { 0 }
    }
    pub fn as_signed(self, bits: u128, ptr: u8) -> i128 {
        let shift = 128 - self.width(ptr);
        ((bits << shift) as i128) >> shift
    }
    pub fn literal(self, raw: &str, ptr: u8, span: Span) -> DResult<u128> {
        let (neg, digits) = raw.strip_prefix('-').map_or((false, raw), |r| (true, r));
        let n = parse_uint(digits);
        let limit = if neg {
            self.min_bits(ptr)
        } else {
            self.max(ptr)
        };
        if let Some(n) = n.filter(|n| *n <= limit && (!neg || self.signed)) {
            Ok(if neg {
                n.wrapping_neg() & self.mask(ptr)
            } else {
                n
            })
        } else {
            Err(Diagnostic::new(
                "E0301",
                span,
                format!("integer literal '{raw}' does not fit in {self}"),
            ))
        }
    }
}
pub fn parse_uint(raw: &str) -> Option<u128> {
    let (radix, src) = if let Some(s) = raw.strip_prefix("0x") {
        (16, s)
    } else if let Some(s) = raw.strip_prefix("0b") {
        (2, s)
    } else if let Some(s) = raw.strip_prefix("0o") {
        (8, s)
    } else {
        (10, raw)
    };
    u128::from_str_radix(&src.replace('_', ""), radix).ok()
}
impl Display for Int {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", if self.signed { "i" } else { "u" })?;
        if self.bits == 0 {
            write!(f, "size")
        } else {
            write!(f, "{}", self.bits)
        }
    }
}

#[derive(
    serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Ord, PartialOrd,
)]
pub enum AccessMode {
    Shared,
    Exclusive,
    Consume,
}

#[derive(
    serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq, Hash, Ord, PartialOrd,
)]
pub struct Environment {
    pub symbol: String,
    pub signature: Ty,
    pub fields: Vec<Ty>,
    pub modes: Vec<AccessMode>,
    pub moved: bool,
}
impl Environment {
    pub fn capability(&self) -> &'static str {
        match self.modes.iter().max() {
            Some(AccessMode::Consume) => "FnOnce",
            Some(AccessMode::Exclusive) => "FnMut",
            _ => "Fn",
        }
    }
}

#[derive(
    serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq, Hash, Ord, PartialOrd,
)]
pub struct FutureInfo {
    pub symbol: String,
    pub output: Ty,
    pub send: bool,
    pub static_: bool,
}

#[derive(
    serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq, Hash, Ord, PartialOrd,
)]
pub enum Ty {
    Unit,
    Never,
    Bool,
    Char,
    Int(Int),
    Float(u8),
    Str,
    Dyn(String),
    Ref(bool, Box<Ty>),
    Raw(bool, Box<Ty>),
    Slice(Box<Ty>),
    Array(Box<Ty>, usize),
    /// Const arguments are kind-checked in the resolver and never value types.
    Const(usize),
    /// Only present while a fixed array length is still abstract or inferred.
    BoundArray(Box<Ty>, Box<Ty>),
    Tuple(Vec<Ty>),
    Adt(String, Vec<Ty>),
    Fn(Vec<Ty>, Box<Ty>),
    Closure(Box<Environment>),
    Future(Box<FutureInfo>),
    Param(String),
    Var(usize),
}

impl Ty {
    pub const I32: Self = Self::Int(Int::I32);
    pub const U32: Self = Self::Int(Int::U32);
    pub const U8: Self = Self::Int(Int {
        signed: false,
        bits: 8,
    });
    pub const USIZE: Self = Self::Int(Int::USIZE);
    pub fn text() -> Self {
        Self::Str.reference(false)
    }
    pub fn reference(self, mutable: bool) -> Self {
        Self::Ref(mutable, Box::new(self))
    }
    pub fn primitive(name: &str) -> Option<Self> {
        match name {
            "bool" => Some(Self::Bool),
            "char" => Some(Self::Char),
            "str" => Some(Self::Str),
            "f32" => Some(Self::Float(32)),
            "f64" => Some(Self::Float(64)),
            "i8" | "i16" | "i32" | "i64" | "i128" | "isize" | "u8" | "u16" | "u32" | "u64"
            | "u128" | "usize" => Some(Self::Int(Int {
                signed: name.starts_with('i'),
                bits: name[1..].parse().unwrap_or(0),
            })),
            _ => None,
        }
    }
    pub fn array(element: Ty, length: Ty) -> Ty {
        match length {
            Ty::Const(n) => Ty::Array(Box::new(element), n),
            other => Ty::BoundArray(Box::new(element), Box::new(other)),
        }
    }
    pub fn sized(&self) -> bool {
        !matches!(self, Self::Str | Self::Slice(_) | Self::Dyn(_))
    }
    pub fn numeric(&self) -> bool {
        matches!(self, Self::Int(_) | Self::Float(_))
    }
    pub fn adt(name: &str, args: Vec<Ty>) -> Self {
        Self::Adt(name.into(), args)
    }
    pub fn is_adt(&self, name: &str) -> bool {
        matches!(self,Self::Adt(x,_) if x==name)
    }
    /// Syntax depth alone cannot bound the growth of aliases such as
    /// Pair[Pair[T]] or recursive generic specializations.
    pub(crate) fn check_complexity(&self, span: Span) -> DResult<()> {
        let mut todo = vec![(self, 0)];
        let mut nodes = 0;
        while let Some((ty, depth)) = todo.pop() {
            nodes += 1;
            if nodes > 8192 || depth > 96 {
                return Err(Diagnostic::new(
                    "E0301",
                    span,
                    "expanded type exceeds the compiler's complexity limit",
                ));
            }
            todo.extend(ty.children().into_iter().map(|child| (child, depth + 1)));
        }
        Ok(())
    }
    pub fn children(&self) -> Vec<&Ty> {
        match self {
            Self::Ref(_, t) | Self::Raw(_, t) | Self::Array(t, _) | Self::Slice(t) => vec![t],
            Self::BoundArray(t, n) => vec![t, n],
            Self::Tuple(ts) | Self::Adt(_, ts) => ts.iter().collect(),
            Self::Closure(env) => env.fields.iter().chain([&env.signature]).collect(),
            Self::Future(info) => vec![&info.output],
            Self::Fn(args, r) => args.iter().chain([&**r]).collect(),
            _ => vec![],
        }
    }
    pub fn map(&self, mut f: impl FnMut(&Ty) -> Ty) -> Ty {
        match self {
            Self::Ref(m, t) => f(t).reference(*m),
            Self::Raw(m, t) => Self::Raw(*m, Box::new(f(t))),
            Self::Array(t, n) => Self::Array(Box::new(f(t)), *n),
            Self::BoundArray(t, n) => Self::array(f(t), f(n)),
            Self::Slice(t) => Self::Slice(Box::new(f(t))),
            Self::Tuple(ts) => Self::Tuple(ts.iter().map(f).collect()),
            Self::Adt(name, ts) => Self::Adt(name.clone(), ts.iter().map(f).collect()),
            Self::Closure(env) => Self::Closure(Box::new(Environment {
                signature: f(&env.signature),
                fields: env.fields.iter().map(f).collect(),
                ..(**env).clone()
            })),
            Self::Future(info) => Self::Future(Box::new(FutureInfo {
                output: f(&info.output),
                ..(**info).clone()
            })),
            Self::Fn(args, r) => Self::Fn(args.iter().map(&mut f).collect(), Box::new(f(r))),
            _ => self.clone(),
        }
    }
}

fn list(f: &mut fmt::Formatter<'_>, args: &[Ty]) -> fmt::Result {
    for (i, t) in args.iter().enumerate() {
        if i > 0 {
            write!(f, ", ")?
        }
        write!(f, "{t}")?;
    }
    Ok(())
}
impl Display for Ty {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unit => write!(f, "()"),
            Self::Never => write!(f, "!"),
            Self::Bool => write!(f, "bool"),
            Self::Char => write!(f, "char"),
            Self::Int(n) => n.fmt(f),
            Self::Float(n) => write!(f, "f{n}"),
            Self::Dyn(name) => write!(f, "dyn {name}"),
            Self::Str => write!(f, "str"),
            Self::Ref(m, t) => write!(f, "&{}{t}", if *m { "mut " } else { "" }),
            Self::Raw(m, t) => write!(f, "*{} {t}", if *m { "mut" } else { "const" }),
            Self::Slice(t) => write!(f, "[{t}]"),
            Self::Const(n) => write!(f, "{n}"),
            Self::BoundArray(t, n) => write!(f, "[{t}; {n}]"),
            Self::Array(t, n) => write!(f, "[{t}; {n}]"),
            Self::Tuple(ts) => {
                write!(f, "(")?;
                list(f, ts)?;
                if ts.len() == 1 {
                    write!(f, ",")?
                }
                write!(f, ")")
            }
            Self::Adt(n, ts) => {
                write!(f, "{n}")?;
                if !ts.is_empty() {
                    write!(f, "[")?;
                    list(f, ts)?;
                    write!(f, "]")?
                }
                Ok(())
            }
            Self::Fn(args, r) => {
                write!(f, "fn(")?;
                list(f, args)?;
                write!(f, ") -> {r}")
            }
            Self::Closure(env) => write!(f, "{} closure", env.capability()),
            Self::Future(info) => write!(f, "Future[{}]", info.output),
            Self::Param(n) => write!(
                f,
                "{}",
                n.rsplit("::").next().unwrap_or(n).trim_start_matches('#')
            ),
            Self::Var(_) => write!(f, "_"),
        }
    }
}

pub type Substitution = std::collections::BTreeMap<String, Ty>;
impl Ty {
    pub fn substitute(&self, params: &Substitution) -> Ty {
        if let Ty::Param(name) = self
            && let Some(t) = params.get(name)
        {
            return t.clone();
        }
        self.map(|t| t.substitute(params))
    }
    pub fn tuple(ts: Vec<Ty>) -> Ty {
        if ts.is_empty() {
            Ty::Unit
        } else {
            Ty::Tuple(ts)
        }
    }
    pub fn sequence_item(&self) -> Option<&Ty> {
        match self {
            Ty::Slice(t) | Ty::Array(t, _) | Ty::BoundArray(t, _) => Some(t),
            Ty::Adt(name, args) if name == "Vec" => args.first(),
            _ => None,
        }
    }
    pub fn displayable(&self) -> bool {
        match self {
            Ty::Ref(_, ty) => **ty == Ty::Str || ty.displayable(),
            Ty::Adt(n, _) => n == "String" || n == "IoError",
            _ => self.numeric() || matches!(self, Ty::Bool | Ty::Char),
        }
    }
    pub fn option(t: Ty) -> Ty {
        Ty::adt("Option", vec![t])
    }
    pub fn result(t: Ty, e: Ty) -> Ty {
        Ty::adt("Result", vec![t, e])
    }
}
impl Ty {
    pub fn string() -> Self {
        Ty::adt("String", vec![])
    }
    pub fn vector(t: Ty) -> Self {
        Ty::adt("Vec", vec![t])
    }
    pub fn is_buffer(&self) -> bool {
        self.is_adt("String") || self.is_adt("Vec")
    }
}
