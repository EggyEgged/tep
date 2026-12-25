use std::collections::BTreeSet;
use tep_compiler::{
    Config, World, borrowck, check,
    concurrency::canonical_adt_name,
    mir::{
        BasicBlock, Body, Builtin, Instruction, LocalDecl, Op, Place, Projection, Rvalue, Term,
        ThreadOp,
    },
    resolve::{Regions, Signature},
    types::{AccessMode, Environment, FutureInfo, Ty},
};
use tep_frontend::{Diagnostic, Sources, Span, parser::frontend};

fn world_of(code: &str) -> World {
    let mut db = Sources::default();
    db.add("concurrency.tep", code);
    let (m, errors) = frontend(&db[0]);
    assert!(errors.is_empty(), "{code}\n{errors:?}");
    World::collect(
        m,
        Config {
            executable: false,
            library_files: if code.starts_with(SYNC_STUBS) {
                BTreeSet::from([0])
            } else {
                BTreeSet::new()
            },
            ..Config::default()
        },
    )
    .unwrap_or_else(|e| panic!("{code}\n{e:?}"))
}

fn checked(code: &str) -> Result<(), Diagnostic> {
    let mut db = Sources::default();
    db.add("concurrency.tep", code);
    let (m, errors) = frontend(&db[0]);
    assert!(errors.is_empty(), "{code}\n{errors:?}");
    check(
        m,
        Config {
            executable: false,
            library_files: if code.starts_with(SYNC_STUBS) {
                BTreeSet::from([0])
            } else {
                BTreeSet::new()
            },
            ..Config::default()
        },
    )
    .map(|_| ())
    .map_err(|e| e[0].clone())
}

fn reject(code: &str, src: &str) -> Diagnostic {
    let error = checked(src).expect_err(src);
    assert_eq!(error.code, code, "{src}\n{error:?}");
    error
}

fn closure_ty(fields: Vec<Ty>, modes: Vec<AccessMode>) -> Ty {
    Ty::Closure(Box::new(Environment {
        symbol: "__closure_test".into(),
        signature: Ty::Fn(vec![], Box::new(Ty::Unit)),
        fields,
        modes,
        moved: true,
    }))
}

fn future_ty(output: Ty, send: bool, static_: bool) -> Ty {
    Ty::Future(Box::new(FutureInfo {
        symbol: "__future_test".into(),
        output,
        send,
        static_,
    }))
}

fn local_decl(name: Option<&str>, ty: Ty) -> LocalDecl {
    LocalDecl {
        name: name.map(str::to_owned),
        ty,
        mutable: false,
        cursor: false,
        span: Span::default(),
    }
}

fn empty_sig(args: Vec<Ty>, output: Ty) -> Signature {
    Signature {
        inputs: vec![Regions::new(); args.len()],
        args,
        output,
        span: Span::default(),
        unsafe_: false,
        async_: false,
        export: None,
        import: None,
        result_life: Regions::new(),
        params: Default::default(),
    }
}

const SYNC_STUBS: &str = "
struct Rc[T]:
    handle: u64
struct Arc[T]:
    handle: u64
struct Weak[T]:
    handle: u64
struct Cell[T]:
    handle: u64
struct RefCell[T]:
    handle: u64
struct Mutex[T]:
    handle: u64
struct MutexGuard[T]:
    handle: u64
struct AsyncMutex[T]:
    handle: u64
struct AsyncMutexGuard[T]:
    handle: u64
struct RwLock[T]:
    handle: u64
struct RwLockReadGuard[T]:
    handle: u64
struct RwLockWriteGuard[T]:
    handle: u64
struct OnceLock[T]:
    handle: u64
struct RawWrap:
    ptr: *const i32
struct RawMutWrap:
    ptr: *mut i32
enum RawEnum:
    Empty
    Ptr(*const i32)
struct SendWrap[T]:
    val: T
";

#[test]
fn canonical_adt_name_preserves_user_module_prefixes() {
    assert_eq!(canonical_adt_name("__lib0_Arc"), "Arc");
    assert_eq!(canonical_adt_name("__lib42_MutexGuard"), "MutexGuard");
    assert_eq!(canonical_adt_name("__core.Option"), "Option");
    assert_eq!(canonical_adt_name("__m1_Arc"), "__m1_Arc");
    assert_eq!(canonical_adt_name("__lib_Arc"), "__lib_Arc");
    assert_eq!(canonical_adt_name("__lib1a_Arc"), "__lib1a_Arc");
    assert_eq!(canonical_adt_name("Arc"), "Arc");
}

#[test]
fn user_names_do_not_grant_runtime_layout_or_markers() {
    let w = world_of("struct ThreadPool:\n    ptr: *mut i32\n");
    let ty = Ty::adt("ThreadPool", vec![]);
    assert!(!w.needs_drop(&ty));
    assert!(!w.is_send(&ty));
    assert!(!w.is_sync(&ty));
    assert_eq!(
        tep_compiler::concurrency::builtin_concurrency_adt(&w, "ThreadPool"),
        None
    );
}

#[test]
fn marker_traits_matrix() {
    let mut w = world_of(SYNC_STUBS);
    w.config.library_files.insert(99);
    let make_def =
        |params: Vec<&str>, fields: Vec<(&str, Ty)>, file: usize| tep_compiler::data::Definition {
            storage: Default::default(),
            params: params.into_iter().map(str::to_owned).collect(),
            fields: fields
                .into_iter()
                .map(|(n, ty)| tep_compiler::data::Member {
                    name: n.into(),
                    ty,
                    span: Span {
                        file,
                        ..Span::default()
                    },
                    public: true,
                })
                .collect(),
            variants: vec![],
            copy: false,
            destructor: None,
            repr: None,
            span: Span {
                file,
                ..Span::default()
            },
        };
    w.defs.insert(
        "SendNode".into(),
        make_def(
            vec![],
            vec![(
                "next",
                Ty::option(Ty::adt("Box", vec![Ty::adt("SendNode", vec![])])),
            )],
            0,
        ),
    );
    w.defs.insert(
        "BadNode".into(),
        make_def(
            vec![],
            vec![
                (
                    "next",
                    Ty::option(Ty::adt("Box", vec![Ty::adt("BadNode", vec![])])),
                ),
                ("ptr", Ty::Raw(false, Box::new(Ty::I32))),
            ],
            0,
        ),
    );
    w.defs.insert(
        "MutA".into(),
        make_def(
            vec![],
            vec![(
                "b",
                Ty::option(Ty::adt("Box", vec![Ty::adt("MutB", vec![])])),
            )],
            0,
        ),
    );
    w.defs.insert(
        "MutB".into(),
        make_def(
            vec![],
            vec![
                (
                    "a",
                    Ty::option(Ty::adt("Box", vec![Ty::adt("MutA", vec![])])),
                ),
                ("rc", Ty::adt("Rc", vec![Ty::I32])),
            ],
            0,
        ),
    );
    w.defs.insert(
        "__m1_Arc".into(),
        make_def(
            vec!["T"],
            vec![("ptr", Ty::Raw(false, Box::new(Ty::Param("T".into()))))],
            0,
        ),
    );
    w.defs.insert(
        "__lib2_Arc".into(),
        make_def(vec!["T"], vec![("handle", Ty::USIZE)], 99),
    );
    let i32_t = Ty::I32;
    let str_ref = Ty::text();
    let i32_ref = i32_t.clone().reference(false);
    let i32_mut = i32_t.clone().reference(true);
    let raw_c = Ty::Raw(false, Box::new(i32_t.clone()));
    let raw_m = Ty::Raw(true, Box::new(i32_t.clone()));
    let raw_ref = Ty::Raw(false, Box::new(i32_ref.clone()));
    let rc_i32 = Ty::adt("Rc", vec![i32_t.clone()]);
    let cell_i32 = Ty::adt("Cell", vec![i32_t.clone()]);
    let refcell_i32 = Ty::adt("RefCell", vec![i32_t.clone()]);
    let guard_i32 = Ty::adt("MutexGuard", vec![i32_t.clone()]);

    let cases: Vec<(Ty, bool, bool, bool)> = vec![
        // Primitives & fn pointers
        (Ty::Unit, true, true, true),
        (Ty::Never, true, true, true),
        (Ty::Bool, true, true, true),
        (Ty::Char, true, true, true),
        (i32_t.clone(), true, true, true),
        (Ty::Float(64), true, true, true),
        (Ty::Str, true, true, true),
        (
            Ty::Fn(vec![i32_t.clone()], Box::new(i32_t.clone())),
            true,
            true,
            true,
        ),
        // Inference var & trait object
        (Ty::Var(0), false, false, false),
        (Ty::Dyn("Display".into()), false, false, true),
        // References
        (str_ref.clone(), true, true, false),
        (i32_ref.clone(), true, true, false),
        (i32_mut.clone(), true, true, false),
        (cell_i32.clone().reference(false), false, false, false),
        (cell_i32.clone().reference(true), true, false, false),
        (rc_i32.clone().reference(false), false, false, false),
        (rc_i32.clone().reference(true), false, false, false),
        // Raw pointers & wrappers
        (raw_c.clone(), false, false, true),
        (raw_m.clone(), false, false, true),
        (raw_ref, false, false, false),
        (Ty::adt("RawWrap", vec![]), false, false, true),
        (Ty::adt("RawMutWrap", vec![]), false, false, true),
        (Ty::adt("RawEnum", vec![]), false, false, true),
        (Ty::adt("SendWrap", vec![raw_c.clone()]), false, false, true),
        // Structural containers
        (Ty::Array(Box::new(i32_t.clone()), 4), true, true, true),
        (Ty::Array(Box::new(raw_c.clone()), 2), false, false, true),
        (Ty::Slice(Box::new(i32_t.clone())), true, true, true),
        (
            Ty::Tuple(vec![i32_t.clone(), Ty::string()]),
            true,
            true,
            true,
        ),
        (
            Ty::Tuple(vec![i32_t.clone(), rc_i32.clone()]),
            false,
            false,
            true,
        ),
        (
            Ty::Tuple(vec![i32_t.clone(), i32_ref.clone()]),
            true,
            true,
            false,
        ),
        (Ty::adt("String", vec![]), true, true, true),
        (Ty::adt("IoError", vec![]), true, true, true),
        (Ty::adt("AllocError", vec![]), true, true, true),
        (Ty::adt("ParseIntError", vec![]), true, true, true),
        (Ty::adt("RangeError", vec![]), true, true, true),
        (Ty::adt("Ordering", vec![]), true, true, true),
        (Ty::adt("Box", vec![i32_t.clone()]), true, true, true),
        (Ty::adt("Box", vec![rc_i32.clone()]), false, false, true),
        (Ty::adt("Box", vec![i32_ref.clone()]), true, true, false),
        (Ty::vector(i32_t.clone()), true, true, true),
        (Ty::vector(cell_i32.clone()), true, false, true),
        (
            Ty::adt("VecIntoIter", vec![i32_t.clone()]),
            true,
            true,
            true,
        ),
        (Ty::option(i32_t.clone()), true, true, true),
        (Ty::option(guard_i32.clone()), false, true, false),
        (Ty::result(i32_t.clone(), Ty::string()), true, true, true),
        // Recursive cycles
        (Ty::adt("SendNode", vec![]), true, true, true),
        (Ty::adt("BadNode", vec![]), false, false, true),
        (Ty::adt("MutA", vec![]), false, false, true),
        // Closures
        (
            closure_ty(vec![i32_t.clone()], vec![AccessMode::Consume]),
            true,
            true,
            true,
        ),
        (
            closure_ty(vec![i32_ref.clone()], vec![AccessMode::Shared]),
            true,
            true,
            false,
        ),
        (
            closure_ty(
                vec![cell_i32.clone().reference(false)],
                vec![AccessMode::Shared],
            ),
            false,
            false,
            false,
        ),
        (
            closure_ty(vec![rc_i32.clone()], vec![AccessMode::Consume]),
            false,
            false,
            true,
        ),
        (
            closure_ty(vec![guard_i32.clone()], vec![AccessMode::Consume]),
            false,
            true,
            false,
        ),
        // Futures
        (future_ty(i32_t.clone(), true, true), true, false, true),
        (future_ty(i32_t.clone(), false, true), false, false, true),
        (future_ty(rc_i32.clone(), true, true), false, false, true),
        (future_ty(i32_t.clone(), true, false), true, false, false),
        (future_ty(i32_ref.clone(), true, true), true, false, false),
        (
            Ty::adt("LocalFuture", vec![i32_t.clone()]),
            false,
            false,
            true,
        ),
        (
            Ty::adt("LocalFuture", vec![i32_ref.clone()]),
            false,
            false,
            false,
        ),
        (Ty::adt("Future", vec![i32_t.clone()]), true, false, true),
        (Ty::adt("Future", vec![rc_i32.clone()]), false, false, true),
        // Audited concurrency ADTs
        (rc_i32.clone(), false, false, true),
        (Ty::adt("Rc", vec![i32_ref.clone()]), false, false, false),
        (cell_i32.clone(), true, false, true),
        (refcell_i32.clone(), true, false, true),
        (Ty::adt("Cell", vec![rc_i32.clone()]), false, false, true),
        (Ty::adt("Arc", vec![i32_t.clone()]), true, true, true),
        (Ty::adt("Arc", vec![cell_i32.clone()]), false, false, true),
        (Ty::adt("Arc", vec![rc_i32.clone()]), false, false, true),
        (
            Ty::adt("Arc", vec![Ty::adt("Mutex", vec![cell_i32.clone()])]),
            true,
            true,
            true,
        ),
        (Ty::adt("Weak", vec![i32_t.clone()]), true, true, true),
        (Ty::adt("Weak", vec![cell_i32.clone()]), false, false, true),
        (Ty::adt("Mutex", vec![i32_t.clone()]), true, true, true),
        (Ty::adt("Mutex", vec![cell_i32.clone()]), true, true, true),
        (Ty::adt("Mutex", vec![rc_i32.clone()]), false, false, true),
        (
            Ty::adt("AsyncMutex", vec![cell_i32.clone()]),
            true,
            true,
            true,
        ),
        (
            Ty::adt("AsyncMutex", vec![rc_i32.clone()]),
            false,
            false,
            true,
        ),
        (guard_i32.clone(), false, true, false),
        (
            Ty::adt("MutexGuard", vec![cell_i32.clone()]),
            false,
            false,
            false,
        ),
        (
            Ty::adt("RwLockReadGuard", vec![i32_t.clone()]),
            false,
            true,
            false,
        ),
        (
            Ty::adt("RwLockWriteGuard", vec![i32_t.clone()]),
            false,
            true,
            false,
        ),
        (
            Ty::adt("AsyncMutexGuard", vec![i32_t.clone()]),
            true,
            true,
            false,
        ),
        (
            Ty::adt("AsyncMutexGuard", vec![rc_i32.clone()]),
            false,
            false,
            false,
        ),
        (Ty::adt("RwLock", vec![i32_t.clone()]), true, true, true),
        (Ty::adt("RwLock", vec![cell_i32.clone()]), true, false, true),
        (Ty::adt("RwLock", vec![rc_i32.clone()]), false, false, true),
        (Ty::adt("OnceLock", vec![i32_t.clone()]), true, true, true),
        (
            Ty::adt("OnceLock", vec![cell_i32.clone()]),
            true,
            false,
            true,
        ),
        (
            Ty::adt("OnceLock", vec![rc_i32.clone()]),
            false,
            false,
            true,
        ),
        (Ty::adt("Scope", vec![]), false, true, false),
        (Ty::adt("LocalKey", vec![i32_t.clone()]), false, true, true),
        (Ty::adt("Once", vec![]), true, true, true),
        (Ty::adt("Condvar", vec![]), true, true, true),
        (Ty::adt("Barrier", vec![]), true, true, true),
        (Ty::adt("BarrierWaitResult", vec![]), true, true, true),
        (Ty::adt("Semaphore", vec![]), true, true, true),
        (Ty::adt("SemaphorePermit", vec![]), true, true, true),
        (Ty::adt("AtomicBool", vec![]), true, true, true),
        (Ty::adt("AtomicI32", vec![]), true, true, true),
        (Ty::adt("AtomicI64", vec![]), true, true, true),
        (Ty::adt("AtomicU32", vec![]), true, true, true),
        (Ty::adt("AtomicU64", vec![]), true, true, true),
        (Ty::adt("AtomicIsize", vec![]), true, true, true),
        (Ty::adt("AtomicUsize", vec![]), true, true, true),
        (Ty::adt("AtomicPtr", vec![i32_t.clone()]), true, true, true),
        (Ty::adt("ThreadId", vec![]), true, true, true),
        (Ty::adt("Thread", vec![]), true, true, true),
        (Ty::adt("ThreadPool", vec![]), true, true, true),
        (Ty::adt("ParPool", vec![]), true, true, true),
        (Ty::adt("Runtime", vec![]), false, false, true),
        (Ty::adt("CancellationToken", vec![]), true, true, true),
        (Ty::adt("Sender", vec![i32_t.clone()]), true, true, true),
        (
            Ty::adt("Receiver", vec![rc_i32.clone()]),
            false,
            false,
            true,
        ),
        (
            Ty::adt("OneshotSender", vec![i32_t.clone()]),
            true,
            true,
            true,
        ),
        (
            Ty::adt("OneshotReceiver", vec![rc_i32.clone()]),
            false,
            false,
            true,
        ),
        (
            Ty::adt("BroadcastSender", vec![i32_t.clone()]),
            true,
            true,
            true,
        ),
        (
            Ty::adt("BroadcastReceiver", vec![rc_i32.clone()]),
            false,
            false,
            true,
        ),
        (
            Ty::adt("AsyncSender", vec![i32_t.clone()]),
            true,
            true,
            true,
        ),
        (
            Ty::adt("AsyncReceiver", vec![rc_i32.clone()]),
            false,
            false,
            true,
        ),
        (Ty::adt("JoinHandle", vec![i32_t.clone()]), true, true, true),
        (
            Ty::adt("JoinHandle", vec![cell_i32.clone()]),
            true,
            false,
            true,
        ),
        (
            Ty::adt("ScopedJoinHandle", vec![i32_t.clone()]),
            true,
            true,
            false,
        ),
        (Ty::adt("Task", vec![i32_t.clone()]), true, true, true),
        (Ty::adt("Task", vec![rc_i32.clone()]), false, false, true),
        // Mangling safety & opaque fail-closed
        (Ty::adt("__m1_Arc", vec![i32_t.clone()]), false, false, true),
        (Ty::adt("__lib2_Arc", vec![i32_t.clone()]), true, true, true),
        (Ty::adt("UnknownOpaque", vec![]), false, false, false),
    ];

    for (ty, want_send, want_sync, want_static) in cases {
        assert_eq!(w.is_send(&ty), want_send, "is_send({ty})");
        assert_eq!(w.is_sync(&ty), want_sync, "is_sync({ty})");
        assert_eq!(w.is_static_ty(&ty), want_static, "is_static_ty({ty})");
    }
}

#[test]
fn manual_marker_impls_rejected() {
    reject(
        "E0501",
        "struct Token:\n    n: i32\nimpl Send for Token:\n    pass\n",
    );
    reject(
        "E0501",
        "struct Token:\n    n: i32\nimpl Sync for Token:\n    pass\n",
    );
    reject(
        "E0501",
        "struct Wrap[T]:\n    x: T\nimpl[T] Send for Wrap[T]:\n    pass\n",
    );
}

#[test]
fn bounds_and_cross_thread_rejections() {
    let header = format!(
        "{SYNC_STUBS}
fn need_send[T: Send](v: T):
    pass
fn need_sync[T: Sync](v: T):
    pass
fn need_static[T: 'static](v: T):
    pass
fn spawn_like[T: Send + 'static, F: FnOnce[T] + Send + 'static](f: F) -> T:
    return f()
"
    );

    // Valid calls
    checked(&format!(
        "{header}
fn ok(a: Arc[i32], m: Mutex[Cell[i32]], r: RwLock[i32], r2: RwLock[i32]):
    need_send(a)
    need_sync(m)
    need_send(r)
    need_sync(r2)
    let x = 10
    let y = spawn_like(move || x + 1)
    print(y)
"
    ))
    .unwrap();

    // Non-Send / non-Sync rejections (E0505)
    for call in [
        "fn bad(rc: Rc[i32]):\n    spawn_like(move || rc)",
        "fn bad(p: *const i32):\n    need_send(p)",
        "fn bad(p: *mut i32):\n    need_send(p)",
        "fn bad(w: RawWrap):\n    need_send(w)",
        "fn bad(g: MutexGuard[i32]):\n    need_send(g)",
        "fn bad(c: Cell[i32]):\n    need_sync(c)",
        "fn bad(c: RefCell[i32]):\n    need_sync(c)",
        "fn bad(c: Cell[i32]):\n    need_send(&c)",
        "fn bad(a: Arc[Cell[i32]]):\n    need_send(a)",
        "fn bad(r: RwLock[Cell[i32]]):\n    need_sync(r)",
        "fn bad(rc: Rc[i32]):\n    need_sync(rc)",
    ] {
        reject("E0505", &format!("{header}\n{call}\n"));
    }

    // Valid Send for Cell / RefCell / RwLock[Cell]
    checked(&format!(
        "{header}
fn ok(c: Cell[i32], r: RefCell[i32], l: RwLock[Cell[i32]]):
    need_send(c)
    need_send(r)
    need_send(l)
"
    ))
    .unwrap();

    // Non-'static rejections (E0411)
    for call in [
        "fn bad():\n    let x = 1\n    need_static(&x)",
        "fn bad():\n    let x = 1\n    let y = spawn_like(|| x)\n    print(y)",
        "fn bad():\n    let x = 1\n    let r = &x\n    let y = spawn_like(move || *r)\n    print(y)",
        "fn bad(g: MutexGuard[i32]):\n    need_static(g)",
    ] {
        reject("E0411", &format!("{header}\n{call}\n"));
    }

    // Non-'static lifetime bound unsupported
    reject("E0900", "fn bad[T: 'a](x: T):\n    pass\n");
}

#[test]
fn guard_and_smart_pointer_deref_rules() {
    let header = SYNC_STUBS;

    // Returning &*guard after guard drops -> E0411
    reject(
        "E0411",
        &format!("{header}\nfn bad(g: MutexGuard[i32]) -> &i32:\n    return &*g\n"),
    );
    reject(
        "E0411",
        &format!(
            "{header}
fn bad(g: MutexGuard[i32]):
    var r: &i32 = &0
    if true:
        let inner = g
        r = &*inner
    print(*r)
"
        ),
    );

    // Immutable deref on Arc, Rc, RwLockReadGuard -> E0402
    for call in [
        "fn bad(a: Arc[i32]):\n    var x = a\n    *x = 2",
        "fn bad(r: Rc[i32]):\n    var x = r\n    *x = 2",
        "fn bad(g: RwLockReadGuard[i32]):\n    var x = g\n    *x = 2",
        "fn bad(g: MutexGuard[i32]):\n    *g = 2",
        "fn bad(g: RwLockWriteGuard[i32]):\n    *g = 2",
        "fn bad(g: AsyncMutexGuard[i32]):\n    *g = 2",
    ] {
        reject("E0402", &format!("{header}\n{call}\n"));
    }

    // Mutable deref on var MutexGuard / RwLockWriteGuard / AsyncMutexGuard -> allowed
    checked(&format!(
        "{header}
fn ok(a: MutexGuard[i32], b: RwLockWriteGuard[i32], c: AsyncMutexGuard[i32]):
    var ga = a
    *ga = 1
    var gb = b
    *gb = 2
    var gc = c
    *gc = 3
"
    ))
    .unwrap();
}

#[test]
fn overlapping_mut_slices_rejected_and_split_allowed() {
    reject(
        "E0410",
        "fn bad(data: &mut [i32]):\n    let a = &mut data[0]\n    let b = &mut data[1]\n    *a = 1\n    *b = 2\n",
    );
    checked(
        "fn ok():\n    var data = [1, 2]\n    let (left, right) = data.split_at_mut(1)\n    left[0] = 3\n    right[0] = 4\n",
    )
    .unwrap();
}

#[test]
fn borrowck_scope_spawn_rules() {
    let w = world_of("struct Scope:\n    id: u64\n");
    let scope_ref = Ty::adt("Scope", vec![]).reference(false);
    let i32_ref = Ty::I32.reference(false);

    // Local 0: scope (&Scope), 1: outer (i32), 2: inner (i32), 3: closure_ref (&i32), 4: handle (())
    let make_body = |borrow_local: usize| Body {
        name: "scope_cb".into(),
        args: 1,
        drop_flags: 0,
        instances: Default::default(),
        locals: vec![
            local_decl(Some("s"), scope_ref.clone()),
            local_decl(Some("outer"), Ty::I32),
            local_decl(Some("inner"), Ty::I32),
            local_decl(Some("r"), i32_ref.clone()),
            local_decl(Some("h"), Ty::Unit),
        ],
        blocks: vec![BasicBlock {
            stmts: vec![
                Instruction {
                    span: Span::default(),
                    kind: Op::Set(
                        Place::new(1),
                        Rvalue::Constant(tep_compiler::mir::Constant::Int(1)),
                    ),
                },
                Instruction {
                    span: Span::default(),
                    kind: Op::Set(
                        Place::new(2),
                        Rvalue::Constant(tep_compiler::mir::Constant::Int(2)),
                    ),
                },
                Instruction {
                    span: Span::default(),
                    kind: Op::Set(
                        Place::new(3),
                        Rvalue::Borrow(false, Place::new(borrow_local)),
                    ),
                },
                Instruction {
                    span: Span::default(),
                    kind: Op::Set(
                        Place::new(4),
                        Rvalue::Builtin(Builtin::Thread(ThreadOp::ScopeSpawn), vec![0, 3]),
                    ),
                },
            ],
            term: Term::Return(4),
        }],
    };
    let sig = empty_sig(vec![scope_ref.clone()], Ty::Unit);
    let outside = BTreeSet::from([1]);

    // Borrowing `outer` (in outside_owners) succeeds.
    borrowck::verify_scope(&w, &make_body(1), &sig, &outside).unwrap();
    // Borrowing `inner` (declared inside scope) fails with E0411.
    let err = borrowck::verify_scope(&w, &make_body(2), &sig, &outside).unwrap_err();
    assert_eq!(err.code, "E0411", "{err:?}");

    // Returning a borrow from the scope callback fails with E0411.
    let mut bad_ret = make_body(1);
    bad_ret.locals[4].ty = i32_ref.clone();
    bad_ret.blocks[0].stmts.pop();
    bad_ret.blocks[0].stmts.push(Instruction {
        span: Span::default(),
        kind: Op::Set(Place::new(4), Rvalue::Read(Place::new(3))),
    });
    let bad_sig = empty_sig(vec![Ty::adt("Scope", vec![]).reference(false)], i32_ref);
    let err = borrowck::verify_scope(&w, &bad_ret, &bad_sig, &outside).unwrap_err();
    assert_eq!(err.code, "E0411", "{err:?}");
}

#[test]
fn borrowck_await_moves_and_checks_borrows() {
    let w = world_of("");
    let fut_ty = future_ty(Ty::I32, true, false);
    let sig = empty_sig(vec![], Ty::Unit);

    // Valid single await of future borrowing live local
    let ok_body = Body {
        name: "await_ok".into(),
        args: 0,
        drop_flags: 0,
        instances: Default::default(),
        locals: vec![
            local_decl(Some("x"), Ty::I32),
            local_decl(Some("r"), Ty::I32.reference(false)),
            local_decl(Some("fut"), fut_ty.clone()),
            local_decl(Some("out"), Ty::I32),
            local_decl(Some("unit"), Ty::Unit),
        ],
        blocks: vec![BasicBlock {
            stmts: vec![
                Instruction {
                    span: Span::default(),
                    kind: Op::Set(
                        Place::new(0),
                        Rvalue::Constant(tep_compiler::mir::Constant::Int(5)),
                    ),
                },
                Instruction {
                    span: Span::default(),
                    kind: Op::Set(Place::new(1), Rvalue::Borrow(false, Place::new(0))),
                },
                Instruction {
                    span: Span::default(),
                    kind: Op::Set(Place::new(2), Rvalue::Read(Place::new(1))),
                },
                Instruction {
                    span: Span::default(),
                    kind: Op::Set(Place::new(3), Rvalue::Await(2)),
                },
                Instruction {
                    span: Span::default(),
                    kind: Op::End(0),
                },
                Instruction {
                    span: Span::default(),
                    kind: Op::Set(
                        Place::new(4),
                        Rvalue::Constant(tep_compiler::mir::Constant::Unit),
                    ),
                },
            ],
            term: Term::Return(4),
        }],
    };
    borrowck::verify_scope(&w, &ok_body, &sig, &BTreeSet::new()).unwrap();

    // Dropping borrowed local before Await -> E0411
    let mut use_after_end = ok_body.clone();
    use_after_end.blocks[0].stmts.swap(3, 4);
    let err = borrowck::verify_scope(&w, &use_after_end, &sig, &BTreeSet::new()).unwrap_err();
    assert_eq!(err.code, "E0411", "{err:?}");

    // Awaiting the same future twice -> E0401
    let mut double_await = ok_body;
    double_await.blocks[0].stmts.insert(
        4,
        Instruction {
            span: Span::default(),
            kind: Op::Set(Place::new(3), Rvalue::Await(2)),
        },
    );
    let err = borrowck::verify_scope(&w, &double_await, &sig, &BTreeSet::new()).unwrap_err();
    assert_eq!(err.code, "E0401", "{err:?}");
}

#[test]
fn borrowck_static_path_respects_origin_target_path() {
    let w = world_of(
        "
struct Holder['a]:
    first: (i32, &'a i32)
    second: i32
fn take_pair[T: 'static](p: &(i32, T)):
    pass
fn take_int[T: 'static](p: &T):
    pass
",
    );
    let holder_ty = Ty::adt("Holder", vec![]);
    let pair_ty = Ty::Tuple(vec![Ty::I32, Ty::I32.reference(false)]);
    let sig = empty_sig(vec![], Ty::Unit);

    // Passing &h.first (where h.first is (i32, &y)) to take_pair[T: 'static](p: &(i32, T)) -> E0411
    let bad_body = Body {
        name: "static_nested".into(),
        args: 0,
        drop_flags: 0,
        instances: Default::default(),
        locals: vec![
            local_decl(Some("y"), Ty::I32),
            local_decl(Some("r"), Ty::I32.reference(false)),
            local_decl(Some("zero"), Ty::I32),
            local_decl(Some("pair"), pair_ty.clone()),
            local_decl(Some("h"), holder_ty.clone()),
            local_decl(Some("arg"), pair_ty.reference(false)),
            local_decl(Some("out"), Ty::Unit),
        ],
        blocks: vec![BasicBlock {
            stmts: vec![
                Instruction {
                    span: Span::default(),
                    kind: Op::Set(
                        Place::new(0),
                        Rvalue::Constant(tep_compiler::mir::Constant::Int(1)),
                    ),
                },
                Instruction {
                    span: Span::default(),
                    kind: Op::Set(Place::new(1), Rvalue::Borrow(false, Place::new(0))),
                },
                Instruction {
                    span: Span::default(),
                    kind: Op::Set(
                        Place::new(2),
                        Rvalue::Constant(tep_compiler::mir::Constant::Int(0)),
                    ),
                },
                Instruction {
                    span: Span::default(),
                    kind: Op::Set(Place::new(3), Rvalue::Aggregate(None, vec![2, 1])),
                },
                Instruction {
                    span: Span::default(),
                    kind: Op::Set(Place::new(4), Rvalue::Aggregate(None, vec![3, 2])),
                },
                Instruction {
                    span: Span::default(),
                    kind: Op::Set(
                        Place::new(5),
                        Rvalue::Borrow(false, Place::new(4).project(Projection::Field(0))),
                    ),
                },
                Instruction {
                    span: Span::default(),
                    kind: Op::Set(Place::new(6), Rvalue::Call("take_pair".into(), vec![5])),
                },
            ],
            term: Term::Return(6),
        }],
    };
    let err = borrowck::verify_scope(&w, &bad_body, &sig, &BTreeSet::new()).unwrap_err();
    assert_eq!(err.code, "E0411", "{err:?}");

    // Passing &h.second (an i32 field) to take_int[T: 'static](p: &T) -> allowed
    let mut ok_body = bad_body;
    ok_body.locals[5].ty = Ty::I32.reference(false);
    ok_body.blocks[0].stmts[5] = Instruction {
        span: Span::default(),
        kind: Op::Set(
            Place::new(5),
            Rvalue::Borrow(false, Place::new(4).project(Projection::Field(1))),
        ),
    };
    ok_body.blocks[0].stmts[6] = Instruction {
        span: Span::default(),
        kind: Op::Set(Place::new(6), Rvalue::Call("take_int".into(), vec![5])),
    };
    borrowck::verify_scope(&w, &ok_body, &sig, &BTreeSet::new()).unwrap();
}
