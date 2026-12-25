//! A session owns one successful, pre-specialization snapshot. There is no
//! serialized MIR input. Declaration equality includes spans, macro-expanded
//! syntax, const bodies, impls and generic templates as well as their order.
use super::*;

#[derive(Default)]
pub struct CheckSession {
    last: Option<Snapshot>,
}

struct Snapshot {
    config: Config,
    declarations: Module,
    world: World,
    queries: Queries,
}

pub(super) type Queries = BTreeMap<String, (ast::FunctionBody, Checked)>;

fn ordinary(item: &Item) -> bool {
    matches!(&item.kind, ItemKind::Function(f) if f.body.is_some() && !f.async_)
        && item.attr("const").is_none()
        && item.params.is_empty()
}

impl CheckSession {
    pub fn check(&mut self, module: Module, config: Config) -> Result<Program, Vec<Diagnostic>> {
        // Limit retained syntax. A single large request can still run normally.
        if module.items.len() > 8192
            || module
                .items
                .iter()
                .map(|i| i.span.end.saturating_sub(i.span.start) as u64)
                .sum::<u64>()
                > 2 * 1024 * 1024
        {
            self.last = None;
            return super::check(module, config);
        }
        let _phase = tep_frontend::profile::scope("semantic");
        let mut declarations = module.clone();
        for item in &mut declarations.items {
            if ordinary(item)
                && let ItemKind::Function(f) = &mut item.kind
            {
                // Some(empty) remains distinguishable from an extern prototype.
                f.body = Some(Vec::new().into());
                // The closing byte belongs to the body. Signature locations
                // are name spans, and later declarations keep their own offsets.
                item.span.end = item.span.start;
            }
        }
        let previous = self
            .last
            .as_ref()
            .filter(|s| s.config == config && s.declarations == declarations);
        let world = if let Some(snapshot) = previous {
            let _phase = tep_frontend::profile::scope("resolution_reuse");
            let mut world = snapshot.world.clone();
            for item in module.items {
                if config.enabled(&item)
                    && ordinary(&item)
                    && let ItemKind::Function(f) = item.kind
                    && let Some(Item {
                        span,
                        kind: ItemKind::Function(current),
                        ..
                    }) = world.items.get_mut(&item.name.kind)
                {
                    *span = item.span;
                    current.body = f.body;
                }
            }
            world
        } else {
            World::collect(module, config.clone()).map_err(|e| vec![e])?
        };
        let mut queries = Queries::new();
        let mut next_world = None;
        let program = super::check_world(
            world,
            0,
            previous.map(|p| &p.queries),
            Some((&mut queries, &mut next_world)),
        )?;
        // On a hit the original catalog still has all the same headers.
        // Ordinary syntax is replaced from the next request before use.
        if previous.is_some() {
            self.last.as_mut().unwrap().queries = queries;
            return Ok(program);
        }
        self.last = next_world.map(|world| Snapshot {
            config,
            declarations,
            world,
            queries,
        });
        Ok(program)
    }
}

pub(super) fn retain(world: &World, queries: &mut Queries, name: &str, result: &Checked) {
    let ItemKind::Function(f) = &world.items[name].kind else {
        return;
    };
    if result.body.locals.len() < 8192
        && let Some(body) = &f.body
    {
        queries.insert(name.to_owned(), (body.clone(), result.clone()));
    }
}
