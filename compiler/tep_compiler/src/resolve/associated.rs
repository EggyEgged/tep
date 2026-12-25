//! Collect inherent constants before layouts so a field may use Type.COUNT.
use super::*;

impl World {
    pub(super) fn associated_constants(&mut self, impls: &mut Vec<Item>) -> DResult<()> {
        for mut item in std::mem::take(impls) {
            let ItemKind::Impl {
                interface,
                target,
                members,
            } = &mut item.kind
            else {
                continue;
            };
            if !members
                .iter()
                .any(|m| matches!(m.kind, ItemKind::Constant(..)))
            {
                impls.push(item);
                continue;
            }
            let unsupported = || {
                Diagnostic::unsupported(
                    item.span,
                    "associated constants outside a non-generic inherent impl in the type's module",
                )
            };
            let TypeKind::Path(path, args) = &target.kind else {
                return Err(unsupported());
            };
            if interface.is_some() || !args.is_empty() || !item.params.is_empty() {
                return Err(unsupported());
            }
            let owner = self.canonical(&dotted(path), target.span);
            let declaration = self.items.get(&owner).ok_or_else(unsupported)?;
            if declaration.span.file != item.span.file
                || !declaration.params.is_empty()
                || !matches!(declaration.kind, ItemKind::Struct(_) | ItemKind::Enum(_))
                || matches!(
                    owner.as_str(),
                    "Option"
                        | "Result"
                        | "Ordering"
                        | "RangeError"
                        | "ParseIntError"
                        | "AllocError"
                )
            {
                return Err(unsupported());
            }
            let mut methods = vec![];
            for member in std::mem::take(members) {
                if !matches!(member.kind, ItemKind::Constant(..)) {
                    methods.push(member);
                    continue;
                }
                let key = format!("{owner}.{}", member.name.kind);
                if let Some(previous) = self.items.get(&key) {
                    return Err(duplicate(&member.name, previous.name.span));
                }
                if let ItemKind::Enum(variants) = &self.items[&owner].kind
                    && let Some(variant) = variants.iter().find(|v| v.name.kind == member.name.kind)
                {
                    return Err(duplicate(&member.name, variant.name.span));
                }
                self.items.insert(key, member);
            }
            *members = methods;
            if !members.is_empty() {
                impls.push(item);
            }
        }
        Ok(())
    }
}
