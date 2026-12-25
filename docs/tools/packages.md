# Packages and dependencies

[Handbook](../../README.md) · [Modules](../reference/modules.md) · [Command line](cli.md)

A package has one `tep.toml` manifest, an optional library and zero or more executables and tests. Virtual workspaces share a build directory and keep one lockfile per member. The proposed design begins with local packages. Registry examples describe future behavior and use illustrative names.

## Target selection in 0.6

The [cross build example](cross-compilation.md#one-project-several-targets)
shows `[build].target`, `[target.TRIPLE]` profiles and conditional path
dependencies. Use `tep tree --target TRIPLE` to inspect the selected graph.
Keep each `tep.TRIPLE.lock` alongside the manifest when conditional dependencies
are present. Normal graphs retain the existing `tep.lock` format.

## Manifest

```toml
[package]
name = "catalog"
version = "0.4.0"
edition = "1"
description = "Read and summarize inventory records"
license = "MIT"

[build]
runtime = "std"
kind = "auto"

[dependencies]
records = { path = "../records", version = "^1.2.0" }
tables = { version = "^2.1.0", optional = true }

[dev-dependencies]
fixtures = { path = "../fixtures" }

[features]
default = []
pretty = ["dep:tables"]

[profile.release]
lto = "thin"
debug = "line"

[[bin]]
name = "catalog"
path = "src/main.tep"
```

`name` is a lowercase ASCII identifier beginning with a letter and continuing with letters, digits or underscores. Reserved roots, keywords and ambiguous case-folded duplicates are rejected. Version strings use major, minor and patch integers with optional prerelease identifiers. Edition is the source-language compatibility level. Unknown keys are errors outside the reserved `[metadata]` namespace.

The `runtime` setting names the minimum library layer needed by this package. A higher layer may link a lower one. `kind = "auto"` discovers `src/lib.tep` and `src/main.tep`. Other kinds are `bin`, `lib`, `staticlib` and `cdylib`. Native application and C artifacts have different export policies. An explicit `[[bin]]` supersedes discovery for its declared path. Reject colliding output names.

Normal dependencies are visible to ordinary sources. Development dependencies are visible only to tests and examples of this package. They are never injected into dependents. A local path resolves relative to the declaring manifest. With both path and version present, verify the local version against the requirement. Published artifacts cannot rely on a developer's filesystem paths.

## Version requirements

| Requirement | Accepted stable versions |
| --- | --- |
| `"=1.4.2"` | Exactly 1.4.2 |
| `"^1.4.2"` | At least 1.4.2 and below 2.0.0 |
| `"^0.4.2"` | At least 0.4.2 and below 0.5.0 |
| `"^0.0.2"` | Exactly 0.0.2 |
| `"~1.4.2"` | At least 1.4.2 and below 1.5.0 |
| `">=1.2.0, <1.6.0"` | Intersection of the two comparisons |

A plain three-part version is shorthand for a caret requirement. Prereleases require an explicit prerelease request for that base version. Never select an unpublished or withdrawn version for a fresh resolution. Retaining an existing withdrawn lock entry emits a warning and preserves the recorded version if its artifact remains available.

### Resolver algorithm

1. Discover roots, validate names, load local manifests and normalize source identities. Detect path cycles including alternate spellings of the same directory.
2. Expand requested features to a fixed point. Add optional dependencies only when enabled. Unify additive feature requests for the same resolved package identity and target within one build graph.
3. Prefer valid locked versions. For new choices prefer an already selected compatible version, then candidates in descending stable version order. Traverse dependencies in sorted name and source order.
4. Propagate constraints through the graph. Backtrack on a contradiction. For a single source and compatible major line require one version satisfying every request. Before version 1 use the first nonzero component to define the compatibility line.
5. Permit distinct incompatible lines transitively. Direct references to multiple lines require explicit aliases. Each line has distinct type identities. Report duplicates through `tep tree`.
6. Reject dependency cycles, conflicting native library ownership and unavailable runtime capabilities. Show the shortest two conflicting paths when possible.
7. Write a complete new lockfile only after successful resolution. A failed update preserves the previous manifest and lockfile pair.

For example, if `app` requests `parser ^1.3.0` and `printer` requests `parser >=1.1.0, <1.5.0`, version 1.4.3 is eligible and 1.5.0 is not. If the existing lock pins 1.3.2, ordinary builds keep it. `tep update parser` may move to 1.4.3. A new dependency requiring `^1.6.0` makes the compatible line unsatisfiable until a requirement changes.

## Lockfile

`tep.lock` is generated and intended for version control in an application or workspace. A consuming project resolves against a library's manifest requirements. It never imports a published library's private development lockfile.

```toml
format = 1

[[package]]
name = "app"
version = "0.1.0"
source = "workspace:app"
dependencies = ["records 1.2.3 path:records"]

[[package]]
name = "records"
version = "1.2.3"
source = "path:records"
dependencies = []
```

This separate local-only example shows canonical identities. Registry entries additionally record an immutable source identifier and verified content digest. The full format records selected features and target conditions. Sort entries and edges, omit machine-specific absolute paths and omit timestamps. Local path identity does not freeze file contents. Reproducible local builds require pinning the workspace source as well.

`--locked` fails if the requested graph needs a different lock. `--offline` permits only available local data. `--frozen` requires both. Verify cached package content before use. Corrupt or missing content in frozen mode is a hard error identifying the affected package. Do not silently switch registries or accept a different artifact under the same identity.

## Workspaces

```toml
[workspace]
members = ["app", "records", "fixtures"]
```

The experimental virtual root contains only a workspace table with explicit
relative paths to member directories. Canonical paths must stay under the root.
Each member has a unique package name, its own path dependency graph and its
own tep.lock. Run these commands from [examples/apps](../../examples/apps).

```sh
tep check --frozen
tep test --frozen
tep build --release --frozen
tep tree --package calc
tep run -p calc --frozen
```

Commands at a virtual root visit members in package-name order. Run and
interpret need a single selection. Output paths are under build/NAME at
the workspace root. Inside a member, normal standalone package rules apply.
A top-level build checks sources on the first pass and reuses unchanged
project outputs via the receipted pre-frontend BLAKE3 fingerprint cache
(`tools/tep/src/cache.rs`, introduced in 0.3.0-dev.2). Native reuse requires
a matching artifact receipt including graph identity, IR, profile and toolchain.
`tep doc` at a virtual root generates a workspace index page linking all
members.
There is no unified workspace lock, feature resolution or default-member list.

Features can add API and dependencies. They must not remove existing API, change the representation of a shared type or silently choose incompatible C libraries. Separate mutually exclusive platform backends into distinct packages or target configurations. The first design has no package-supplied prebuild scripts.

## Publication workflow · later milestone

`tep package --list` previews archive contents. `tep package` prepares a deterministic source archive with the normalized manifest, sources, documentation, license files and declared assets. Reject paths escaping the package root, unresolved path-only dependencies, ambiguous links and missing required metadata. Exclude build products and local configuration. Rebuild and test from the isolated archive.

`tep publish --dry-run` performs registry-specific checks without uploading. A future explicit `tep publish` submits the reviewed version. Published versions are immutable. Withdrawal changes eligibility for future selection and keeps prior resolutions understandable. Registry operation, account management and distribution infrastructure are separate deliverables.

## Compatibility review

Breaking changes include removing an exported item, adding an ordinary public enum variant, strengthening a generic bound, extending a required borrow, changing public field access or changing a promised C layout. A default trait method can also introduce method ambiguity. Review semantic contracts such as ordering, allocation and documented errors alongside type signatures. Compare generated public interface snapshots before a release.
