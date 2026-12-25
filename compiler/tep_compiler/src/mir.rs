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
    /// Private owner produced by IntoCursor. Its capacity word holds
    /// the initialized suffix start and it never escapes to user code.
    pub cursor: bool,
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
    Await(Local),
    Object(bool, Place, Vec<String>),
    BoxObject(Local, Vec<String>),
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
    Math(String),
    ParseFloat,
    Trim,
    NextLine,
    NextChar,
    Host(&'static str),
    Pointer,
    PointerMut,
    PtrNull,
    PtrFromRef,
    PtrFromAddr,
    System(SystemOp),
    RawRead,
    PtrAdd,
    IsNull,
    RawSlice,
    RawWrite,
    DecodeUtf8,
    IoErrorCode,
    IoErrorIs(&'static str),
    BufferNew,
    BufferClone,
    Push,
    TryPush,
    Reserve(bool),
    Insert,
    Clear,
    PushStr,
    PushChar,
    IntoCursor,
    CursorNext,
    VecIntoIterNew,
    VecIntoIterNext,
    VecIntoIterNextBack,
    VecIntoIterLen,
    Pop,
    Remove(bool),
    Capacity,
    Replace,
    Swap,
    BoxNew,
    FormatAppend(tep_frontend::ast::FormatSpec),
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
    StringPop,
    StringTruncate,
    SliceIterMutNew,
    SliceIterMutNext,
    SliceIterMutNextBack,
    Thread(ThreadOp),
    Sync(SyncOp),
    Channel(ChanOp),
    Async(AsyncOp),
    Par(ParOp),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThreadOp {
    Spawn,
    SpawnNamed,
    Join,
    JoinThread,
    ScopeNew,
    ScopeSpawn,
    ScopeJoin,
    ScopeFinish,
    CurrentId,
    CurrentName,
    SleepMs,
    SleepNs,
    YieldNow,
    AvailableParallelism,
    Park,
    ParkTimeoutMs,
    Unpark,
    TlsCreate,
    TlsGet,
    TlsRelease,
    PoolNew,
    PoolExecute,
    PoolSubmit,
    PoolActive,
    PoolQueued,
    PoolThreads,
    PoolShutdown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SyncOp {
    ArcNew,
    ArcClone,
    ArcDowngrade,
    ArcStrongCount,
    ArcWeakCount,
    ArcPtrEq,
    ArcGetMut,
    ArcTryUnwrap,
    ArcDeref,
    WeakNew,
    WeakClone,
    WeakUpgrade,
    WeakStrongCount,
    WeakWeakCount,
    RcNew,
    RcClone,
    RcStrongCount,
    RcDeref,
    MutexNew,
    MutexLock,
    MutexTryLock,
    MutexUnlock,
    MutexIntoInner,
    MutexGuardDeref,
    RwLockNew,
    RwLockRead,
    RwLockTryRead,
    RwLockWrite,
    RwLockTryWrite,
    RwLockUnlock,
    RwLockIntoInner,
    RwLockGuardDeref,
    CondvarNew,
    CondvarWait,
    CondvarWaitTimeoutMs,
    CondvarNotifyOne,
    CondvarNotifyAll,
    BarrierNew,
    BarrierWait,
    SemaphoreNew,
    SemaphoreAcquire,
    SemaphoreTryAcquire,
    SemaphoreAcquireTimeoutMs,
    SemaphoreRelease,
    SemaphoreAvailable,
    OnceNew,
    OnceCallOnce,
    OnceIsCompleted,
    OnceLockNew,
    OnceLockGet,
    OnceLockSet,
    OnceLockGetOrInit,
    OnceLockIntoInner,
    OnceLockIsInitialized,
    AtomicNew,
    AtomicLoad,
    AtomicStore,
    AtomicSwap,
    AtomicCompareExchange,
    AtomicCompareExchangeWeak,
    AtomicFetchAdd,
    AtomicFetchSub,
    AtomicFetchAnd,
    AtomicFetchOr,
    AtomicFetchXor,
    AtomicFetchMin,
    AtomicFetchMax,
    AtomicIsLockFree,
    AtomicFence,
    AtomicCompilerFence,
    CellNew,
    CellGet,
    CellSet,
    RefCellNew,
    RefCellBorrow,
    RefCellBorrowMut,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChanOp {
    Bounded,
    Unbounded,
    SenderClone,
    ReceiverClone,
    Send,
    TrySend,
    SendTimeoutMs,
    Recv,
    TryRecv,
    RecvTimeoutMs,
    Len,
    Capacity,
    IsDisconnected,
    CloseSender,
    CloseReceiver,
    OneshotNew,
    OneshotSend,
    OneshotRecv,
    OneshotTryRecv,
    OneshotRecvTimeoutMs,
    SelectNew,
    SelectAddRecv,
    SelectReady,
    SelectReadyTimeoutMs,
    SelectTryReady,
    SelectDrop,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AsyncOp {
    BlockOn,
    BlockOnLocal,
    RuntimeNew,
    RuntimeCurrentThread,
    RuntimeMultiThread,
    RuntimeBlockOn,
    RuntimeShutdown,
    Spawn,
    SpawnLocal,
    TaskJoin,
    TaskCancel,
    TaskIsFinished,
    YieldNow,
    SleepMs,
    SleepNs,
    Timeout,
    Join2,
    JoinAll,
    Select2,
    CancelTokenNew,
    CancelTokenChild,
    CancelTokenCancel,
    CancelTokenIsCancelled,
    CancelTokenCancelled,
    AsyncMutexNew,
    AsyncMutexLock,
    AsyncMutexTryLock,
    AsyncMutexUnlock,
    AsyncMutexGuardDeref,
    AsyncChanBounded,
    AsyncChanUnbounded,
    AsyncChanSenderClone,
    AsyncChanReceiverClone,
    AsyncChanSend,
    AsyncChanTrySend,
    AsyncChanRecv,
    AsyncChanTryRecv,
    AsyncChanLen,
    AsyncChanIsClosed,
    AsyncTcpListen,
    AsyncTcpAccept,
    AsyncTcpConnect,
    AsyncTcpRead,
    AsyncTcpWriteAll,
    AsyncTcpReadHeaders,
    AsyncTcpShutdown,
    AsyncUdpBind,
    AsyncUdpSendTo,
    AsyncUdpRecvFrom,
    AsyncTlsConnect,
    AsyncTlsAccept,
    AsyncTlsRead,
    AsyncTlsWriteAll,
    AsyncTlsShutdown,
    AsyncFsReadBytes,
    AsyncFsWriteBytes,
    AsyncFsReadText,
    AsyncFsWriteText,
    AsyncFsOpen,
    AsyncFsRead,
    AsyncFsWrite,
    AsyncFsFlush,
    AsyncFsClose,
    AsyncProcessSpawn,
    AsyncProcessOutput,
    AsyncProcessStatus,
    AsyncProcessWait,
    AsyncProcessKill,
    BoxFuture,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParOp {
    PoolNew,
    PoolThreads,
    PoolShutdown,
    ForRange,
    Join2,
    ChunksMut,
    Sort,
    SortBy,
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
            Rvalue::Unary(_, x) | Rvalue::BoxObject(x, _) | Rvalue::Await(x) => vec![*x],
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

/// Public spelling, libm symbol and arity. Only this allowlist reaches LLVM.
pub const MATH: &[(&str, &str, usize)] = &[
    ("abs", "fabs", 1),
    ("min", "fmin", 2),
    ("max", "fmax", 2),
    ("floor", "floor", 1),
    ("ceil", "ceil", 1),
    ("round", "round", 1),
    ("trunc", "trunc", 1),
    ("sqrt", "sqrt", 1),
    ("cbrt", "cbrt", 1),
    ("pow", "pow", 2),
    ("exp", "exp", 1),
    ("log", "log", 1),
    ("log2", "log2", 1),
    ("log10", "log10", 1),
    ("sin", "sin", 1),
    ("cos", "cos", 1),
    ("tan", "tan", 1),
    ("asin", "asin", 1),
    ("acos", "acos", 1),
    ("atan", "atan", 1),
    ("atan2", "atan2", 2),
    ("hypot", "hypot", 2),
    ("sinh", "sinh", 1),
    ("cosh", "cosh", 1),
    ("tanh", "tanh", 1),
    ("asinh", "asinh", 1),
    ("acosh", "acosh", 1),
    ("atanh", "atanh", 1),
    ("exp2", "exp2", 1),
    ("expm1", "expm1", 1),
    ("log1p", "log1p", 1),
    ("copysign", "copysign", 2),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SystemOp {
    Vector(VectorOp),
    Variadic(String),
    Asm {
        template: String,
        constraints: String,
    },
    Feature {
        edx: bool,
        bit: u8,
    },
    Fence(bool),
    Load {
        volatile: bool,
    },
    Store {
        volatile: bool,
    },
    Cast,
    Address,
    ByteSwap,
    Copy,
    Move,
    Fill,
    Compare,
    Allocate,
    Deallocate,
    Remaining,
    AllocateIn,
    SetAllocator,
    ResetAllocator,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VectorOp {
    SaturatingAdd,
    SaturatingSub,
    Add,
    Sub,
    Mul,
    Div,
    Eq,
    Lt,
    Sum,
    Shuffle(Vec<usize>),
}
