//! Scalar alignment and aggregate layout for the selected target.
//! Keep this in sync with tep_llvm's storage types. Object extents, including
//! trailing padding, must fit in a signed target pointer offset.
use crate::{World, types::Ty};
use tep_frontend::{DResult, Diagnostic, Span};

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Layout {
    pub size: u64,
    pub align: u64,
    pub offsets: Vec<u64>,
}
impl Layout {
    fn scalar(size: u64) -> Self {
        Self {
            size,
            align: size.max(1),
            offsets: vec![],
        }
    }
}

impl World {
    /// Storage rules of the immediately enclosing record. Packed and
    /// overlapping fields are restricted to scalars, so they are always leaves.
    pub fn record_field(
        &self,
        body: &crate::mir::Body,
        p: &crate::mir::Place,
    ) -> Option<(&crate::data::Definition, usize)> {
        let (crate::mir::Projection::Field(i), path) = p.path.split_last()? else {
            return None;
        };
        let parent = path.iter().fold(body.ty(p.base).clone(), |ty, proj| {
            self.projection_ty(&ty, proj)
        });
        let (d, _) = self.def(&parent)?;
        Some((d, *i))
    }

    pub fn layout(&self, ty: &Ty, span: Span) -> DResult<Layout> {
        if self.opaque(ty) {
            self.ensure_sized(ty, span)?;
        }
        self.layout_inner(ty, span, &mut 8192)
    }
    fn layout_inner(&self, ty: &Ty, span: Span, budget: &mut usize) -> DResult<Layout> {
        *budget = budget
            .checked_sub(1)
            .ok_or_else(|| Diagnostic::unsupported(span, "very large layout graphs"))?;
        let overflow =
            || Diagnostic::new("E0301", span, "type exceeds the target object size limit");
        let target = self.config.target;
        let word = u64::from(target.pointer_width) / 8;
        let words = |count| Layout {
            size: count * word,
            align: word,
            offsets: (0..count).map(|n| n * word).collect(),
        };
        let number = |bits| {
            let size = u64::from(bits) / 8;
            Layout {
                size,
                align: target.scalar_align(size),
                offsets: vec![],
            }
        };
        let mut layout = match ty {
            Ty::Never | Ty::Unit => Layout::scalar(0),
            Ty::Bool => Layout::scalar(1),
            Ty::Char => Layout::scalar(4),
            Ty::Int(n) => number(n.width(target.pointer_width)),
            Ty::Float(n) => number(*n),
            Ty::Ref(_, inside) if !inside.sized() => words(2),
            Ty::Raw(..) | Ty::Ref(..) | Ty::Fn(..) => Layout::scalar(word),
            Ty::Future(_) => words(2),
            Ty::Adt(n, args) if n == "Box" && matches!(args.first(), Some(Ty::Dyn(_))) => words(2),
            Ty::Adt(n, _)
                if matches!(
                    crate::concurrency::builtin_concurrency_adt(self, n),
                    Some("Future" | "LocalFuture")
                ) =>
            {
                words(2)
            }
            Ty::Adt(n, _)
                if matches!(
                    crate::concurrency::builtin_concurrency_adt(self, n),
                    Some("MutexGuard" | "RwLockReadGuard" | "RwLockWriteGuard" | "AsyncMutexGuard")
                ) =>
            {
                words(2)
            }
            Ty::Adt(n, _) if n == "Box" => Layout::scalar(word),
            Ty::Adt(n, _)
                if matches!(
                    crate::concurrency::builtin_concurrency_adt(self, n),
                    Some(
                        "Arc"
                            | "Weak"
                            | "Rc"
                            | "Mutex"
                            | "RwLock"
                            | "Condvar"
                            | "Barrier"
                            | "Semaphore"
                            | "SemaphorePermit"
                            | "Once"
                            | "OnceLock"
                            | "JoinHandle"
                            | "ScopedJoinHandle"
                            | "Scope"
                            | "ThreadPool"
                            | "LocalKey"
                            | "Sender"
                            | "Receiver"
                            | "OneshotSender"
                            | "OneshotReceiver"
                            | "Select"
                            | "Runtime"
                            | "Task"
                            | "CancellationToken"
                            | "AsyncMutex"
                            | "AsyncSender"
                            | "AsyncReceiver"
                            | "ParPool"
                    )
                ) =>
            {
                Layout::scalar(word)
            }
            Ty::Adt(n, _)
                if crate::concurrency::builtin_concurrency_adt(self, n) == Some("AtomicBool") =>
            {
                Layout::scalar(1)
            }
            Ty::Adt(n, _)
                if matches!(
                    crate::concurrency::builtin_concurrency_adt(self, n),
                    Some("AtomicI32" | "AtomicU32")
                ) =>
            {
                Layout::scalar(4)
            }
            Ty::Adt(n, _)
                if matches!(
                    crate::concurrency::builtin_concurrency_adt(self, n),
                    Some("AtomicI64" | "AtomicU64")
                ) =>
            {
                // C atomics use natural alignment even on i686.
                Layout::scalar(8)
            }
            Ty::Adt(n, _)
                if matches!(
                    crate::concurrency::builtin_concurrency_adt(self, n),
                    Some("AtomicIsize" | "AtomicUsize" | "AtomicPtr")
                ) =>
            {
                Layout::scalar(word)
            }
            Ty::Adt(n, args)
                if crate::concurrency::builtin_concurrency_adt(self, n) == Some("Cell")
                    && args.len() == 1 =>
            {
                self.layout_inner(&args[0], span, budget)?
            }
            Ty::Adt(n, args)
                if crate::concurrency::builtin_concurrency_adt(self, n) == Some("RefCell")
                    && args.len() == 1 =>
            {
                let inner = self.layout_inner(&args[0], span, budget)?;
                let align = inner.align.max(word);
                let offset = word
                    .checked_next_multiple_of(inner.align)
                    .ok_or_else(overflow)?;
                Layout {
                    size: offset.checked_add(inner.size).ok_or_else(overflow)?,
                    align,
                    offsets: vec![0, offset],
                }
            }
            Ty::Adt(n, _) if matches!(n.as_str(), "SliceIterMut") => words(3),
            Ty::Adt(n, _) if n == "VecIntoIter" => words(4),
            Ty::Adt(n, _) if n == "IoError" => Layout::scalar(4),
            Ty::Adt(..) if ty.is_buffer() => words(3),
            Ty::Array(elem, n) => {
                let item = self.layout_inner(elem, span, budget)?;
                Layout {
                    size: item.size.checked_mul(*n as u64).ok_or_else(overflow)?,
                    align: item.align,
                    offsets: vec![],
                }
            }
            Ty::Closure(_) | Ty::Tuple(_) | Ty::Adt(..) => {
                let fields = if let Some((def, _)) = self.def(ty)
                    && def.is_enum()
                {
                    if let Some(repr) = &def.repr {
                        let tag = Ty::primitive(repr).ok_or_else(|| {
                            Diagnostic::new("E0610", span, "invalid enum tag type")
                        })?;
                        return self.layout_inner(&tag, span, budget);
                    }
                    let tag = if def.variants.len() <= 256 {
                        Ty::U8
                    } else {
                        Ty::U32
                    };
                    let mut fields = vec![tag];
                    fields.extend((0..def.variants.len()).map(|i| Ty::tuple(self.payload(ty, i))));
                    fields
                } else {
                    self.fields(ty)
                };
                let mut aggregate = Layout::scalar(0);
                let storage = self.def(ty).map(|(d, _)| &d.storage);
                aggregate.align = storage.and_then(|s| s.align).unwrap_or(1);
                for field in fields {
                    let mut part = self.layout_inner(&field, span, budget)?;
                    if storage.is_some_and(|s| s.packed) {
                        part.align = 1;
                    }
                    aggregate.align = aggregate.align.max(part.align);
                    if storage.is_some_and(|s| s.overlaps()) {
                        aggregate.offsets.push(0);
                        aggregate.size = aggregate.size.max(part.size);
                        continue;
                    }
                    let offset = aggregate
                        .size
                        .checked_next_multiple_of(part.align)
                        .ok_or_else(overflow)?;
                    aggregate.offsets.push(offset);
                    aggregate.size = offset.checked_add(part.size).ok_or_else(overflow)?;
                }
                aggregate
            }
            _ => {
                return Err(Diagnostic::unsupported(
                    span,
                    "layout of an unsized or abstract type",
                ));
            }
        };
        layout.size = layout
            .size
            .checked_next_multiple_of(layout.align)
            .filter(|n| *n <= target.max_object_size())
            .ok_or_else(overflow)?;
        Ok(layout)
    }
}
