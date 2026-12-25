//! Alias constraints are obligations at the expansion site. Keep these
//! structural so checking an alias never invokes user-defined trait solving
//! while a trait implementation's own head is still being resolved.
use super::*;
impl World {
    pub(super) fn alias_bounds(&mut self) -> DResult<()> {
        for (name, item) in &self.items {
            if !matches!(item.kind, ItemKind::Alias(_)) {
                continue;
            }
            for param in &item.params {
                for bound in &param.bounds {
                    let TypeKind::Path(path, args) = &bound.kind else {
                        return Err(Diagnostic::unsupported(
                            bound.span,
                            "lifetime bounds on type aliases",
                        ));
                    };
                    let marker = dotted(path);
                    if !args.is_empty() || !matches!(marker.as_str(), "Copy" | "Send" | "Sync") {
                        return Err(Diagnostic::new(
                            "E0501",
                            bound.span,
                            "type aliases support Copy, Send and Sync bounds",
                        ));
                    }
                    self.traits
                        .bounds
                        .entry(format!("{name}::{}", param.name.kind))
                        .or_default()
                        .insert(marker);
                }
            }
        }
        Ok(())
    }

    pub(super) fn check_alias_argument(
        &self,
        name: &str,
        param: &Generic,
        ty: &Ty,
        span: Span,
    ) -> DResult<()> {
        if param.bounds.is_empty() {
            return Ok(());
        }
        for bound in &param.bounds {
            let TypeKind::Path(path, _) = &bound.kind else {
                unreachable!()
            };
            let marker = dotted(path);
            if !self.data_ready && marker != "Copy" {
                return Err(Diagnostic::unsupported(
                    span,
                    "Send or Sync alias constraints during record layout",
                ));
            }
            if !self.satisfies(ty, &marker) {
                return Err(Diagnostic::new(
                    "E0501",
                    span,
                    format!("'{ty}' does not satisfy '{marker}' for type alias '{name}'"),
                )
                .label(bound.span, format!("required by '{}'", param.name.kind)));
            }
        }
        Ok(())
    }
}
