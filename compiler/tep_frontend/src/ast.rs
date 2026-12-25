//! Source-level syntax. Names are unresolved here. Tokens and source retain trivia.
use crate::Span;

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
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
    if let [name] = path.as_slice() {
        return name.kind.clone();
    }
    path.iter()
        .map(|n| n.kind.as_str())
        .collect::<Vec<_>>()
        .join(".")
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Module {
    pub items: Vec<Item>,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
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

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub struct Attribute {
    pub name: Name,
    pub value: Option<String>,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub struct Generic {
    pub constant: bool,
    pub name: Name,
    pub bounds: Vec<Type>,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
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

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub struct Variant {
    pub discriminant: Option<Name>,
    pub name: Name,
    pub fields: Vec<Type>,
    pub doc: String,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub struct Function {
    pub defaults: Vec<Option<Expr>>,
    pub rest: bool,
    pub args: Vec<(Name, Type)>,
    pub output: Type,
    /// Specializations and cached syntax share one immutable statement tree.
    pub body: Option<FunctionBody>,
    pub unsafe_: bool,
    pub async_: bool,
    pub abi: Option<String>,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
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
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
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

type Deferred = std::sync::LazyLock<Block, Box<dyn FnOnce() -> Block + Send + Sync>>;
/// Parsed statements are shared across module snapshots, method registration
/// and specialization. A compiler-built body need only decode on first use.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub enum FunctionBody {
    Parsed(std::sync::Arc<Block>),
    #[serde(skip)]
    Embedded(std::sync::Arc<Deferred>),
}

impl From<Block> for FunctionBody {
    fn from(block: Block) -> Self {
        Self::Parsed(block.into())
    }
}

impl FunctionBody {
    pub fn embedded(load: impl FnOnce() -> Block + Send + Sync + 'static) -> Self {
        Self::Embedded(std::sync::Arc::new(std::sync::LazyLock::new(Box::new(
            load,
        ))))
    }
    pub fn make_mut(&mut self) -> &mut Block {
        if let Self::Embedded(data) = self {
            *self = Self::from((***data).clone());
        }
        let Self::Parsed(block) = self else {
            unreachable!()
        };
        std::sync::Arc::make_mut(block)
    }
}

impl std::ops::Deref for FunctionBody {
    type Target = Block;
    fn deref(&self) -> &Block {
        match self {
            Self::Parsed(block) => block,
            Self::Embedded(data) => data,
        }
    }
}

impl PartialEq for FunctionBody {
    fn eq(&self, other: &Self) -> bool {
        **self == **other
    }
}

impl std::fmt::Debug for FunctionBody {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        (**self).fmt(f)
    }
}

pub type Stmt = Node<StmtKind>;

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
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
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub struct Case {
    pub pat: Pattern,
    pub guard: Option<Expr>,
    pub body: Block,
}

pub type Pattern = Node<PatKind>;
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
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

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub enum FormatItem {
    Text(String),
    Expr(Expr, FormatSpec),
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct FormatSpec {
    pub align: u8,
    pub width: u16,
    pub precision: Option<u8>,
    pub base: u8,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub enum Literal {
    Int(String),
    Float(String),
    Text(String),
    Bool(bool),
    Char(char),
}

pub type Expr = Node<ExprKind>;
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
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
