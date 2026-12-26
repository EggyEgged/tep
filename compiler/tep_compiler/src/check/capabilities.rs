//! Verify the runtime requirements of platform entry points. Check after
//! specialization and drop elaboration: an unused library helper is not a
//! requirement, but a destructor or a method reachable via a vtable can be.
use super::*;
use std::collections::BTreeSet;

pub(super) fn validate(program: &Program) -> DResult<()> {
    let world = &program.world;
    let config = &world.config;
    let target = config.target;
    if target.arch != "wasm32" && target.os != "windows" {
        return Ok(());
    }
    let browser = target.os == "unknown";
    let denied = |span, capability: &str| {
        Diagnostic::new(
            "E0622",
            span,
            format!("{} does not provide {capability}", target.triple),
        )
        .help(if browser {
            "use an explicit extern \"C\" host import or select a hosted target"
        } else {
            "guard platform-specific declarations with @cfg or select a compatible hosted target"
        })
    };
    let mut pending: Vec<_> = world
        .functions
        .iter()
        .filter_map(|(key, sig)| {
            (sig.export.is_some()
                || key == "main"
                || (config.tests && !config.library_files.contains(&sig.span.file)))
            .then_some(key.clone())
        })
        .collect();
    // A library without C exports can be consumed through public tep functions.
    if pending.is_empty() {
        pending.extend(
            world
                .items
                .iter()
                .filter(|(_, item)| item.public && !config.library_files.contains(&item.span.file))
                .map(|(name, _)| name.clone()),
        );
    }
    let mut seen = BTreeSet::new();
    let mut drops = BTreeSet::new();
    while let Some(key) = pending.pop() {
        if !seen.insert(key.clone()) {
            continue;
        }
        let Some(body) = program.functions.get(&key) else {
            continue;
        };
        if let Some(sig) = world.functions.get(&key)
            && sig.async_
            && (target.arch == "wasm32" || target.env == "msvc")
        {
            return Err(denied(sig.span, "the async runtime"));
        }
        let reachable = body.reachable();
        for (block, used) in body.blocks.iter().zip(reachable) {
            if !used {
                continue;
            }
            for inst in &block.stmts {
                match &inst.kind {
                    Op::Set(
                        _,
                        Rvalue::Call(name, _) | Rvalue::Function(name) | Rvalue::InvokeEnv(name, _),
                    ) => pending.push(name.clone()),
                    Op::Set(_, Rvalue::Object(_, _, names) | Rvalue::BoxObject(_, names)) => {
                        pending.extend(names.iter().cloned());
                        if let Op::Set(_, Rvalue::BoxObject(id, _)) = &inst.kind {
                            drop_edges(world, body.ty(*id), &mut drops, &mut pending);
                        }
                    }
                    Op::Destroy(place, _) => drop_edges(
                        world,
                        &world.place_ty(body, place),
                        &mut drops,
                        &mut pending,
                    ),
                    Op::Set(_, Rvalue::Builtin(op, args)) => {
                        let capability = if target.os == "windows" {
                            windows(op, target.env == "msvc")
                        } else {
                            unsupported(browser, op, body, args)
                        };
                        if let Some(cap) = capability {
                            return Err(denied(inst.span, cap));
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    Ok(())
}

fn drop_edges(world: &World, ty: &Ty, seen: &mut BTreeSet<Ty>, pending: &mut Vec<String>) {
    if !world.needs_drop(ty) || !seen.insert(ty.clone()) {
        return;
    }
    if let Some((def, params)) = world.def(ty) {
        pending.extend(world.destructor(ty).cloned());
        for field in def
            .fields
            .iter()
            .map(|m| &m.ty)
            .chain(def.variants.iter().flat_map(|v| &v.fields))
        {
            drop_edges(world, &field.substitute(&params), seen, pending);
        }
    } else {
        for child in ty.children() {
            drop_edges(world, child, seen, pending);
        }
    }
}

fn unsupported(browser: bool, op: &Builtin, body: &Body, args: &[Local]) -> Option<&'static str> {
    use Builtin::*;
    Some(match op {
        Thread(_) | Sync(_) | Channel(_) | Par(_) => "threads or synchronization",
        Async(_) => "the async runtime",
        Host(symbol) if symbol.starts_with("process_") || symbol.starts_with("child_") => {
            "child processes"
        }
        Host(symbol) if symbol.starts_with("tls_") => "TLS sockets",
        Host(
            "listen" | "connect" | "connect_timeout" | "udp" | "shutdown" | "shutdown_how"
            | "accept" | "port" | "local_addr" | "peer_addr" | "timeout" | "read_timeout"
            | "write_timeout" | "nodelay" | "net_now_ms" | "send" | "send_pair" | "send_to"
            | "receive" | "datagram" | "datagram_from" | "headers" | "headers_timeout",
        ) => "network sockets",
        Host(symbol) if browser => symbol,
        Host(
            symbol @ ("canonicalize" | "executable" | "temp_dir" | "temp_file" | "temp_dir_create"
            | "write_atomic" | "local_offset" | "set_permissions"),
        ) => symbol,
        Print(_) if browser => "console output (print)",
        Math(_) if browser => "libm",
        ParseFloat if browser => "floating-point parsing",
        IoErrorIs(_) if browser => "OS error predicates",
        FormatAppend(_) if browser => {
            let mut ty = body.ty(args[1]);
            while let Ty::Ref(_, inner) = ty {
                ty = inner;
            }
            match ty {
                Ty::Float(_) => "floating-point formatting",
                _ if ty.is_adt("IoError") => "OS error formatting",
                _ => return None,
            }
        }
        System(
            SystemOp::Allocate
            | SystemOp::Deallocate
            | SystemOp::Remaining
            | SystemOp::AllocateIn
            | SystemOp::SetAllocator
            | SystemOp::ResetAllocator,
        ) if browser => "explicit aligned allocation",
        _ => return None,
    })
}

fn windows(op: &Builtin, msvc: bool) -> Option<&'static str> {
    use AsyncOp::*;
    use Builtin::*;
    Some(match op {
        Thread(_) | Sync(_) | Channel(_) | Par(_) | Async(_) if msvc => "the MinGW pthread runtime",
        Host(name) if name.starts_with("tls_") => "TLS sockets",
        Host(name @ ("set_permissions" | "symlink" | "read_link")) => name,
        Async(
            AsyncTcpListen | AsyncTcpAccept | AsyncTcpConnect | AsyncTcpRead | AsyncTcpWriteAll
            | AsyncTcpReadHeaders | AsyncTcpShutdown | AsyncUdpBind | AsyncUdpSendTo
            | AsyncUdpRecvFrom | AsyncTlsConnect | AsyncTlsAccept | AsyncTlsRead | AsyncTlsWriteAll
            | AsyncTlsShutdown,
        ) => "asynchronous sockets",
        _ => return None,
    })
}
