//! Typed, unoptimized control-flow graph. Evaluation order is instruction order.
//! Operations use local IDs so arguments, place indices and receivers run only once.
use crate::{World, types::Ty};
use std::collections::BTreeMap;
use tep_frontend::{Diagnostic, Span};

pub type Local = usize;
pub type BlockId = usize;
#[derive(Clone, Debug)]
pub struct Program {
    pub world: World,
    pub functions: BTreeMap<String, Body>,
    pub warnings: Vec<Diagnostic>,
}
#[derive(Clone, Debug)]
pub struct Body {
    pub name: String,
    pub locals: Vec<LocalDecl>,
    pub blocks: Vec<BasicBlock>,
    pub args: usize,
    pub drop_flags: usize,
    pub instances: BTreeMap<Local, crate::types::Substitution>,
}
impl Body {
    pub fn ty(&self, local: Local) -> &Ty {
        &self.locals[local].ty
    }
    pub fn reachable(&self) -> Vec<bool> {
        let mut visited = vec![false; self.blocks.len()];
        let mut stack = vec![0];
        while let Some(id) = stack.pop() {
            if !visited[id] {
                visited[id] = true;
                stack.extend(self.blocks[id].term.successors());
            }
        }
        visited
    }
}
#[derive(Clone, Debug)]
pub struct LocalDecl {
    pub name: Option<String>,
    pub ty: Ty,
    pub mutable: bool,
    pub span: Span,
}

#[derive(Clone, Debug, Default)]
pub struct BasicBlock {
    pub stmts: Vec<Instruction>,
    pub term: Term,
}

#[derive(Clone, Debug, Default)]
pub enum Term {
    #[default]
    Open,
    Goto(BlockId),
    If(Local, BlockId, BlockId),
    Return(Local),
    Unreachable,
}
impl Term {
    pub fn successors(&self) -> Vec<BlockId> {
        match self {
            Self::Goto(b) => vec![*b],
            Self::If(_, a, b) => vec![*a, *b],
            _ => vec![],
        }
    }
}

#[derive(Clone, Debug)]
pub struct Instruction {
    pub span: Span,
    pub kind: Op,
}

#[derive(Clone, Debug)]
pub enum Op {
    Set(Place, Rvalue),
    End(Local),
    Flag(usize, bool),
    Destroy(Place, Option<usize>),
    /// Check the index and reserve an assignment destination before evaluating its RHS.
    Bounds(Place, Local),
    Reserve(Place),
    Release(Place),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Ord, PartialOrd)]
pub struct Place {
    pub base: Local,
    pub path: Vec<Projection>,
}

impl Place {
    pub fn new(base: Local) -> Self {
        Self { base, path: vec![] }
    }
    pub fn project(mut self, p: Projection) -> Self {
        self.path.push(p);
        self
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Hash, Ord, PartialOrd)]
pub enum Projection {
    Field(usize),
    Deref,
    Index(Local),
    Variant(usize),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Constant {
    Unit,
    Bool(bool),
    Char(char),
    Int(u128),
    Float(f64),
    Text(String),
}

#[derive(Clone, Debug)]
pub enum Rvalue {
    Constant(Constant),
    /// Literal pending type inference. Resolved before the MIR leaves the checker.
    Number(String),
    Read(Place),
    Borrow(bool, Place),
    Unary(String, Local),
    Binary(String, Local, Local),
    Call(String, Vec<Local>),
    Function(String),
    Indirect(Local, Vec<Local>),
    InvokeEnv(String, Vec<Local>),
    Object(bool, Place, Vec<String>),
    Virtual(usize, Vec<Local>),
    Builtin(Builtin, Vec<Local>),
    Aggregate(Option<usize>, Vec<Local>),
    Tag(Place),
    Unpack(Place, usize),
    Len(Place),
    Slice(bool, Place, Option<(Local, Local)>),
    View(Place),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Builtin {
    Print(bool),
    Assert,
    Panic,
    Drop,
    Trim,
    NextLine,
    NextChar,
    ReadText,
    Pointer,
    IsNull,
    RawSlice,
    RawWrite,
    BufferNew,
    BufferClone,
    Push,
    TryPush,
    Reserve(bool),
    Insert,
    Clear,
    PushStr,
    PushChar,
    Pop,
    Remove(bool),
    Capacity,
    Replace,
    Swap,
    BoxNew,
    FormatAppend,
    Convert,
    TryFrom,
    ScalarFromU32,
    TruncI32,
    Bits,
    Checked(String),
    Get,
    GetRange,
    Split,
    Wrapping(String),
    Saturating(String),
}

impl Place {
    pub fn used(&self) -> Vec<Local> {
        let mut ids = vec![self.base];
        for p in &self.path {
            if let Projection::Index(i) = p {
                ids.push(*i)
            }
        }
        ids
    }
}
impl Rvalue {
    /// All input slots. Borrow checking further distinguishes reads and consuming uses.
    pub fn inputs(&self) -> Vec<Local> {
        match self {
            Rvalue::Read(p)
            | Rvalue::Object(_, p, _)
            | Rvalue::Borrow(_, p)
            | Rvalue::Tag(p)
            | Rvalue::Unpack(p, _)
            | Rvalue::View(p)
            | Rvalue::Len(p) => p.used(),
            Rvalue::Slice(_, p, range) => {
                let mut ids = p.used();
                if let Some((a, b)) = range {
                    ids.extend([a, b])
                }
                ids
            }
            Rvalue::Unary(_, x) => vec![*x],
            Rvalue::Binary(_, a, b) => vec![*a, *b],
            Rvalue::Virtual(_, args)
            | Rvalue::InvokeEnv(_, args)
            | Rvalue::Call(_, args)
            | Rvalue::Aggregate(_, args)
            | Rvalue::Builtin(_, args) => args.clone(),
            Rvalue::Indirect(target, args) => std::iter::once(*target)
                .chain(args.iter().copied())
                .collect(),
            Rvalue::Constant(_) | Rvalue::Number(_) | Rvalue::Function(_) => vec![],
        }
    }
}
