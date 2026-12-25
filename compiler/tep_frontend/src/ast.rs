//! Source-level syntax. Names are unresolved here. Tokens and source retain trivia.
use crate::Span;

#[derive(Clone, Debug, PartialEq)]
pub struct Node<T> {
    pub kind: T,
    pub span: Span,
}

impl<T> Node<T> {
    pub fn new(kind: T, span: Span) -> Self {
        Self { kind, span }
    }
}

pub type Name = Node<String>;
pub type Path = Vec<Name>;
pub fn dotted(path: &Path) -> String {
    path.iter()
        .map(|n| n.kind.as_str())
        .collect::<Vec<_>>()
        .join(".")
}

#[derive(Clone, Debug, Default)]
pub struct Module {
    pub items: Vec<Item>,
}

#[derive(Clone, Debug)]
pub struct Item {
    pub name: Name,
    pub public: bool,
    pub doc: String,
    pub attrs: Vec<Attribute>,
    pub params: Vec<Generic>,
    pub kind: ItemKind,
    pub span: Span,
}
impl Item {
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|a| a.name.kind == name)
            .map(|a| a.value.as_deref().unwrap_or(""))
    }
}

#[derive(Clone, Debug)]
pub struct Attribute {
    pub name: Name,
    pub value: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Generic {
    pub constant: bool,
    pub name: Name,
    pub bounds: Vec<Type>,
}

#[derive(Clone, Debug)]
pub struct Field {
    pub default: Option<Expr>,
    pub rename: Option<String>,
    pub ignore: bool,
    pub bits: Option<Name>,
    pub name: Name,
    pub ty: Type,
    pub public: bool,
    pub doc: String,
}

#[derive(Clone, Debug)]
pub struct Variant {
    pub discriminant: Option<Name>,
    pub name: Name,
    pub fields: Vec<Type>,
    pub doc: String,
}

#[derive(Clone, Debug)]
pub struct Function {
    pub defaults: Vec<Option<Expr>>,
    pub rest: bool,
    pub args: Vec<(Name, Type)>,
    pub output: Type,
    pub body: Option<Block>,
    pub unsafe_: bool,
    pub async_: bool,
    pub abi: Option<String>,
}

#[derive(Clone, Debug)]
pub enum ItemKind {
    Import(Path),
    Constant(Type, Expr),
    Alias(Type),
    Struct(Vec<Field>),
    Enum(Vec<Variant>),
    Function(Function),
    Test(Block),
    Trait(Vec<Item>),
    Associated(Option<Type>),
    Impl {
        interface: Option<Type>,
        target: Type,
        members: Vec<Item>,
    },
}

pub type Type = Node<TypeKind>;
#[derive(Clone, Debug, PartialEq)]
pub enum TypeKind {
    Path(Path, Vec<Type>),
    Lifetime(String),
    Binding(Name, Box<Type>),
    Ref(Option<String>, bool, Box<Type>),
    Raw(bool, Box<Type>),
    Array(Box<Type>, Option<Name>),
    Tuple(Vec<Type>),
    Function(Vec<Type>, Box<Type>),
    Dyn(Box<Type>),
    Never,
}
impl Type {
    pub fn named(name: Name) -> Self {
        let span = name.span;
        Self::new(TypeKind::Path(vec![name], vec![]), span)
    }
    pub fn unit(span: Span) -> Self {
        Self::new(TypeKind::Tuple(vec![]), span)
    }
}

pub type Block = Vec<Stmt>;
pub type Stmt = Node<StmtKind>;

#[derive(Clone, Debug, PartialEq)]
pub enum StmtKind {
    Bind {
        mutable: bool,
        pat: Pattern,
        ty: Option<Type>,
        value: Expr,
    },
    Assign(Expr, String, Expr),
    Expr(Expr),
    Return(Option<Expr>),
    Break,
    Continue,
    Pass,
    If(Vec<(Expr, Block)>, Option<Block>),
    While(Expr, Block),
    For(Pattern, Expr, Block),
    Match(Expr, Vec<Case>),
    Unsafe(Block),
}
#[derive(Clone, Debug, PartialEq)]
pub struct Case {
    pub pat: Pattern,
    pub guard: Option<Expr>,
    pub body: Block,
}

pub type Pattern = Node<PatKind>;
#[derive(Clone, Debug, PartialEq)]
pub enum PatKind {
    Wild,
    Range(Literal, Literal, bool),
    /// Explicit elements and the optional position of '..'.
    Sequence(Vec<Pattern>, Option<usize>),
    At(Name, Box<Pattern>),
    Bind(String),
    Lit(Literal),
    Path(Path, Option<Vec<Pattern>>),
    Record(Path, Vec<(Name, Pattern)>, bool),
    Tuple(Vec<Pattern>),
    Or(Vec<Pattern>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum FormatItem {
    Text(String),
    Expr(Expr, FormatSpec),
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct FormatSpec {
    pub align: u8,
    pub width: u16,
    pub precision: Option<u8>,
    pub base: u8,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Literal {
    Int(String),
    Float(String),
    Text(String),
    Bool(bool),
    Char(char),
}

pub type Expr = Node<ExprKind>;
#[derive(Clone, Debug, PartialEq)]
pub enum ExprKind {
    Name(String),
    Lit(Literal),
    Format(Vec<FormatItem>),
    List(Vec<Expr>),
    Repeat(Box<Expr>, Name),
    Tuple(Vec<Expr>),
    Unary(String, Box<Expr>),
    Binary(String, Box<Expr>, Box<Expr>),
    Call(Box<Expr>, Vec<(Option<Name>, Expr)>),
    Field(Box<Expr>, Name),
    Index(Box<Expr>, Box<Expr>),
    Try(Box<Expr>),
    Await(Box<Expr>),
    Match(Box<Expr>, Vec<Case>),
    Closure(bool, Vec<Name>, Box<Expr>),
}

impl Expr {
    pub fn path(&self) -> Option<String> {
        match &self.kind {
            ExprKind::Name(x) => Some(x.clone()),
            ExprKind::Field(base, field) => Some(format!("{}.{}", base.path()?, field.kind)),
            _ => None,
        }
    }
}
