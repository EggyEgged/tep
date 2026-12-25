# Modules and visibility

[Handbook](../../README.md) · [Packages](../tools/packages.md) · [Traits](traits.md)

A file defines a module. A target selects a root file. A package groups targets, names a library for dependents and owns a manifest. A workspace coordinates packages without merging their privacy boundaries.

## File layout

```text
shapes/
    tep.toml
    src/
        lib.tep
        main.tep
        geometry.tep
        geometry/
            bounds.tep
        output.tep
    tests/
        public.tep
```

In a library named `shapes`, `src/lib.tep` is the library root. `package.geometry` resolves to `src/geometry.tep` and `package.geometry.bounds` to `src/geometry/bounds.tep`. Each intermediate module needs a file. The application root `src/main.tep` is a separate target. It can import the package's own library by the package name. Library code cannot import the executable.

For this example the file `src/geometry.tep` contains the following.

```tep
pub struct Size:
    pub width: u32
    pub height: u32

pub fn area(size: &Size) -> u64:
    return u64.from(size.width) * u64.from(size.height)
```

The library root exposes selected names.

```tep
pub import package.geometry.Size
pub import package.geometry.area
```

A consumer, including the launcher, uses the public interface.

```tep
import shapes

fn main():
    let size = shapes.Size(width=3, height=5)
    print(shapes.area(&size))
```

## Import rules

`import a.b` binds the last component in the local module. `import a.b as short` changes that binding. `pub import` also exports the binding. Imports must precede other declarations. Wildcard imports and runtime module loading are absent.

The first path component is one of the following.

| Root | Resolution |
| --- | --- |
| `package` | Current target's source tree |
| `core` | Target-independent library |
| `alloc` | Allocator-backed library when enabled |
| `std` | Hosted library when enabled |
| Current package name | Its public library when compiling another target |
| Direct dependency name or alias | The dependency's public library |

A path resolves through modules until a final item or module is selected. A public library exports only `pub` root items and public re-exports. Internal file paths alone confer no public API. `pub import package.geometry` would expose a module containing its public names. Importing one type does not expose its sibling functions.

Only declared direct dependencies are available by name. Multiple versions may be linked. A type's identity includes the resolved package identity, target, module and declaration. Equal spellings across different versions are distinct types.

In the 0.8 development compiler, [public macros](macros.md#sharing-a-template)
require a direct named import. Re-exporting a macro is unsupported.

## Privacy

A private item or field is accessible only within its defining module, including its inline tests. A sibling or child module must use a public item. All fields involved in record construction must be accessible. Public enum variants share their enum's visibility. An exported signature cannot expose a type that callers have no way to name through the public API. A private alias expanded to a public type is permitted.

Public trait methods can expose only public types. A public type with private fields can still be passed by value, borrowed, matched through public accessors or dropped. Choosing private fields preserves the ability to change internal representation subject to any explicit layout contract.

## Resolution order

Lexical bindings win over module items, then explicit imports and finally the prelude. Duplicate items or conflicting imports in a module are errors. A binding may shadow a name in an enclosing block. Redeclaring a local in the same block is rejected. The original binding's cleanup still occurs at its original scope exit.

Resolve signatures before bodies so two functions can call each other in either textual order. An import cycle between different modules is rejected in the first implementation. Move shared definitions into a third module. Direct recursion through fields requires indirection to give each value finite storage.

Modules contain declarations and test blocks. There is no arbitrary executable top-level initialization. Constants must be evaluable without a dependency cycle, which keeps import order free of hidden runtime effects.

## File mode and documentation

A single-file program is its own root and can import the enabled library layers. Project-relative modules and third-party dependencies require package mode. The tool never searches the working directory for a module named like a standard package.

Attach `##` documentation to the next declaration without an intervening blank line. Public pages should explain ownership, error outcomes, panic conditions, resource costs and examples. Unsafe functions must specify the caller's obligations. Documentation tooling resolves links in the declaring module and reports inaccessible public references.
