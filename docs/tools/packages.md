# Packages and dependencies

[Handbook](../../README.md) · [Modules](../reference/modules.md) · [Command line](cli.md)

A package has one `tep.toml`, a library in `src/lib.tep`, a program in
`src/main.tep`, or both. A dependency must have a library. The experimental
0.8 resolver supports local paths, Git repositories and named filesystem
registries. No account or public service is required.

## Try a private registry

Run this example in a fresh directory with `tep` on your PATH. Keep the
registry and cache in disposable directories. The token printed once by
`registry init` gives its holder administrator access. The example passes
it to the publish command alone.

```sh
export TEP_HOME="$PWD/tool-data"
export TEP_REGISTRY="$PWD/local-registry"
admin_token=$(tep registry init)
tep new maths --lib
cat >> maths/tep.toml <<'TOML'
description = "Integer squares for small inputs"
license = "MIT"
TOML
(cd maths && tep test && tep package --list && tep publish --dry-run)
(cd maths && TEP_TOKEN="$admin_token" tep publish)
tep search square
tep new calculator
cd calculator
tep add maths
printf 'import maths\n\nfn main():\n    print(maths.square(7))\n' > src/main.tep
tep tree
tep run --frozen
tep info maths
tep vendor --frozen
tep build --release --frozen
```

The executable prints `49`. Start `tep registry serve` in this shell and
open the printed loopback address to browse versions, README text and
download counts. Search matches names, owners and package text in the
browser. Use `--port 0` for a free port and Ctrl+C to stop the viewer.
The CLI reads and writes the registry directly, so resolution works with
the viewer stopped. A download counts a transfer from the registry into
a cache. A cache hit leaves the count unchanged.

### Ownership and distribution

The default registry is `$TEP_HOME/registry`, with `TEP_HOME` defaulting to
`$HOME/.tep`. Use an absolute `TEP_REGISTRY` to override it. Create a
second registry with an independent token and index by setting
`TEP_REGISTRY_LAB` to an absolute path and running
`tep registry init --registry lab`. Select it with `--registry lab` on
`add`, `search`, `info`, `publish`, `withdraw` or `registry serve`.
Every consumer must configure the same logical registry names. A package's
own dependency specifications select their registries independently.

The administrator can issue a new publisher token. The first publisher
owns a package name, including future versions. An administrator does not
implicitly own other publishers' packages.

```sh
publisher_token=$(TEP_TOKEN="$admin_token" tep registry token alice)
TEP_TOKEN="$admin_token" tep withdraw maths 0.1.0
```

Withdrawal excludes that release from fresh resolutions and updates.
Existing pins can continue to use the immutable release. Keep tokens
out of manifests, Git and shell logs. Tokens use 32 random bytes from the
operating system and the index stores BLAKE3 digests. Restrict filesystem
access to trusted users. Anyone with direct write access can change the
index, ownership or storage. The local registry has no remote write API,
signature authority, account recovery or token rotation. The loopback
viewer exposes the package descriptions and README text to local readers.

## Manifest and features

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
tables = { version = "^2.1.0", optional = true, registry = "lab" }
legacy = { package = "tables", version = "^1", registry = "lab" }

[dev-dependencies]
fixtures = { path = "../fixtures" }

[features]
default = []
pretty = ["dep:tables", "tables/color"]
```

Use lowercase ASCII package names beginning with a letter. Subsequent
characters can include digits and underscores. Keywords and reserved
roots such as `std` are rejected. Versions use major, minor and patch
numbers with optional prerelease identifiers. Edition 1 is supported.
Unknown keys outside `[metadata]` are errors.

A package can use libraries at or below its runtime layer. Choose
`core`, `alloc` or `std`. Build kinds are `auto`, `bin`, `lib`, `staticlib`
and `cdylib`. The [cross build example](cross-compilation.md#one-project-several-targets)
shows `[build].target`, `[target.TRIPLE]` settings and conditional dependencies.
Use `tep tree --target TRIPLE` to inspect a selected graph.

- `tep add records --path ../records --requirement '^1.2'` stores the path
  relative to the declaring manifest and checks the local version. Path
  aliases can differ from the dependency's declared package name.
- `tep add tables --registry lab --optional --features color` records a
  request for a dependency feature. Add `--no-default-features` to turn off
  its defaults on this edge. `tep add tables --registry lab --requirement 1
  --rename legacy` makes the earlier major available as `import legacy`.
- `tep add fixtures --dev --path ../fixtures` adds a test dependency.
  Root development dependencies participate in resolution and the lock.
  Their names are available during `tep test`, including inline tests.
  A dependent package ignores its libraries' development dependencies.
- `tep add records --git ../records --rev main` records a Git branch,
  tag or commit. Without `--rev`, use the repository HEAD. The system Git
  client reads selected source blobs from a bare clone. Only local paths
  and credential-free HTTPS URLs are supported. Git dependencies require a
  matching package name at the repository root and registry-only
  dependencies. There is no submodule, Git LFS or checkout filter support.
  The integration suite exercises local repositories only.
- `tep remove NAME` and `tep remove NAME --dev` remove an entry from the
  corresponding table. Remove references in feature definitions as needed.
  Edits preserve manifest comments. Failed resolution leaves the previous
  manifest and lock intact.

Enable `pretty` with `tep build --features pretty`. A feature list can name
other features, enable an optional dependency with `dep:NAME`, or request
a dependency's feature with `NAME/FEATURE`. An optional dependency can also
be enabled by its own name when there is no explicit feature of that name.
Additive requests for the same resolved library are combined. The root's
`default` feature is automatic unless you pass `--no-default-features`.
Use `@cfg("feature=pretty")` and `@cfg_not("feature=pretty")` on top-level
declarations in the package that declares the feature. Pass the same flags
to `fetch`, `build`, `test` and `tree` to reuse the same lock.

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
6. Reject dependency cycles and runtime layer mismatches. Show conflicting requirements and the versions considered when no eligible version satisfies a constraint.
7. Write a complete new lockfile only after successful resolution. A failed update preserves the previous manifest and lockfile pair.

For example, if `app` requests `parser ^1.3.0` and `printer` requests `parser >=1.1.0, <1.5.0`, version 1.4.3 is eligible and 1.5.0 is not. If the existing lock pins 1.3.2, ordinary builds keep it. `tep update` may move to 1.4.3. A new dependency requiring `^1.6.0` makes the compatible line unsatisfiable until a requirement changes.

## Lockfile

`tep.lock` is generated and intended for version control in an application or workspace. A consuming project resolves against a library's manifest requirements. It never imports a published library's private development lockfile.

```toml
format = 1

[[package]]
name = "app"
version = "0.1.0"
source = "workspace:app"
dependencies = ["records records 1.2.3 path:records"]

[[package]]
name = "records"
version = "1.2.3"
source = "path:records"
dependencies = []
```

This separate local-only example shows canonical identities. Registry entries additionally record an immutable source identifier and verified content digest. The full format records selected features and target conditions. Sort entries and edges, omit machine-specific absolute paths and omit timestamps. Local path identity does not freeze file contents. Reproducible local builds require pinning the workspace source as well.

`--locked` fails if the requested graph needs a different lock. `--offline` permits only available local data. `--frozen` requires both. Verify cached package content before use. Corrupt or missing content in frozen mode is a hard error identifying the affected package. Do not silently switch registries or accept a different artifact under the same identity.

Use `tep fetch` to populate `$TEP_HOME/cache`. Registry and Git entries
carry BLAKE3 checksums and Git entries also record commit IDs. Each cache
read re-hashes the extracted source. Commit `tep.lock`, or the corresponding
`tep.TRIPLE.lock` for graphs with target-specific dependencies. `tep update`
reconsiders all registry and Git pins. Offline registry and Git resolution
requires existing lock entries and verified cached or vendored content.
`tep vendor` copies the current graph's Git and registry trees to
`vendor/` under the project root. Commit this directory alongside the
matching lock. Vendored entries are checked before the shared cache.
Local path dependencies retain their workspace locations.

## Workspaces

```toml
[workspace]
members = ["app", "records", "fixtures"]
profile = "release" # optional default for workspace commands
```

The experimental virtual root contains only a workspace table with explicit
relative paths to member directories. Canonical paths must stay under the root.
Each member has a unique package name, its own dependency graph and its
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

## Packaging

`tep package --list` previews the source archive. `tep package` writes
`build/package/NAME-VERSION.tepkg` after extracting into a temporary
directory and running `tep check` there. Run the tests separately. Archives
use a sorted UTF-8 JSON map of relative file names to file contents. The
allowlist includes `tep.toml`, `README.md`, `LICENSE`, `LICENSE.md`,
`LICENSE.txt` and files ending in `.tep` or `.snap` under `src` and
`tests`. Use portable ASCII file names. Archives reject symlinks, more than
8,192 files and more than 32 MiB of serialized input. Lockfiles, repository
metadata, binaries, extra runtime assets and board support files stay
outside the archive. Convert all path and Git dependencies to registry
versions first, including optional and test dependencies.

`tep publish --dry-run` also requires a nonempty package description and
license, checks for duplicate versions and checks ownership if a token is
supplied. It creates the local archive and resolves its dependencies
without inserting a release. `tep publish` requires a valid token and
writes only to the selected filesystem registry. Choose the appropriate
license for your project before distributing it.

To share an archive without a registry, send its BLAKE3 digest through a
trusted channel. The recipient can verify and extract with
`tep unpack maths-0.1.0.tepkg maths --checksum HASH`. The destination must
be new. Omitting `--checksum` validates the format only. Review source
and manifest settings before running received code.

## Verification and current limits

From the repository root, run `cargo test --locked -p tep --test registry
--test packages` to exercise disposable registries, local Git, authentication,
ownership, search, HTML escaping, archive extraction, version conflicts,
features, withdrawal, vendoring, integrity and the existing path workflows.
The resolver bounds graph depth at 64 and search at 4,096 attempts.
Version conflicts can report several alternative requirements. The
resolver does not minimize the reported paths or arbitrate competing
native library ownership. Corrupt archives and cache entries stop
resolution. Restore them from trusted copies or remove the damaged cache
entry and fetch again with the original lock.

## Compatibility review

Breaking changes include removing an exported item, adding an ordinary public enum variant, strengthening a generic bound, extending a required borrow, changing public field access or changing a promised C layout. A default trait method can also introduce method ambiguity. Review semantic contracts such as ordering, allocation and documented errors alongside type signatures. Compare generated public interface snapshots before a release.
