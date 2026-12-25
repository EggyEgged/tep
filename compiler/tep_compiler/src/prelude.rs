//! The only serialized compiler input is embedded by Cargo, never loaded
//! from a project or writable cache. All unsupported contexts take the full
//! collection and validation path, including user-defined implementations.
use crate::{Config, World};
use tep_frontend::ast::Module;

#[cfg(not(tep_embedded))]
pub(crate) fn load(_: &Module, _: &Config) -> Option<World> {
    None
}

#[cfg(tep_embedded)]
pub(crate) fn load(module: &Module, config: &Config) -> Option<World> {
    use bincode::Options;
    use tep_frontend::ast::{ItemKind, TypeKind};
    const NAMES: &[&str] = include!(concat!(env!("OUT_DIR"), "/names.rs"));
    let conflicts = |name: &str| {
        let head = name.split('.').next().unwrap();
        NAMES.binary_search(&head).is_ok()
    };
    if config.layer != crate::Layer::Std
        || config.target != crate::target::TARGETS[0]
        || config.pointer_width != config.target.pointer_width
        || config.cpu.is_some()
        || config.freestanding
        || config.tests
        || !config.cfg.is_empty()
        || !config.library_files.is_empty()
        || config
            .names
            .get(&0)
            .is_some_and(|names| names.keys().any(|n| conflicts(n)))
        || module.items.iter().any(|i| {
            // Field resolution normally observes placeholders, in lexical
            // order, before all prelude layouts are complete. Array lengths
            // and callback types can observe this through size_of or has_ref.
            // Only direct type names are independent of those queries.
            let supported = match &i.kind {
                ItemKind::Function(_) | ItemKind::Constant(..) => true,
                ItemKind::Struct(fields) => fields.iter().all(
                    |field| matches!(&field.ty.kind, TypeKind::Path(_, args) if args.is_empty()),
                ),
                _ => false,
            };
            !supported
                || conflicts(&i.name.kind)
                || i.name.kind.contains('.')
                || i.name.kind.starts_with("__core")
        })
    {
        return None;
    }
    let _phase = tep_frontend::profile::scope("prelude_load");
    let bytes = include_bytes!(concat!(env!("OUT_DIR"), "/prelude.bin"));
    let syntax = include_bytes!(concat!(env!("OUT_DIR"), "/bodies.bin"));
    type Index = Vec<(String, std::ops::Range<usize>)>;
    let (mut world, ranges): (World, Index) =
        bincode::DefaultOptions::new().deserialize(bytes).ok()?;
    for (key, range) in ranges {
        let ItemKind::Function(f) = &mut world.items.get_mut(&key)?.kind else {
            return None;
        };
        let slice = syntax.get(range)?;
        f.body = Some(tep_frontend::ast::FunctionBody::embedded(move || {
            tep_frontend::profile::count("prelude_decodes", 1);
            bincode::DefaultOptions::new()
                .deserialize(slice)
                .expect("invalid embedded body")
        }));
    }
    Some(world)
}
