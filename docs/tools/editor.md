# Working in VS Code

[Handbook](../../README.md) · [Compiler diagnostics](diagnostics.md) · [Native debugging](debugger.md) · [Extension settings](../../editors/vscode/README.md)

## First project

1. Build or install the tep 0.8 compiler and check `tep version --verbose`.
2. Install the local [tep VSIX](../../editors/vscode/tep.vsix) through
   **Extensions → Install from VSIX**, or run
   `code --install-extension editors/vscode/tep.vsix` from this checkout.
3. In a trusted window choose **tep: Create Project**, then a parent folder,
   the **basic** template and the name `calculator`. Open `src/main.tep`.
   To work with an existing project, open its directory or the virtual
   workspace containing the member packages.
4. Paste the following example, then hover over `result`. The inlay hint
   shows the compiler's inferred type. Change `7` to `true` and observe
   the type error before saving. Undo the change.
5. Try **Format Document**, **Rename Symbol** on `square`, and **Go to
   Definition** on the call. Select `n * n` to extract a helper. Save the
   file and use the Run and Test buttons.

```tep
fn square(n: i32) -> i32:
    return n * n

fn main():
    let result = square(7)
    print(result)

test "squares a negative":
    assert(square(-3) == 9)
```

With a Python-enabled GDB supporting DAP, set a breakpoint on the return
statement and select **tep: Start Debugging**. Inspect the parameter `n` and
evaluate `n * n` in Watch. The extension runs `tep debug --build-only` and
starts `tep debug --dap` over stdio. See the [debugging guide](debugger.md)
for native host requirements and expression syntax.

To select a non-default toolchain, set `tep.executable` to an absolute path
in user settings and run **tep: Restart Language Server**. See the
[configuration examples](../../editors/vscode/README.md) for inlay hints,
formatting, arguments and launch profiles. Run, test and debug save pending
file-backed edits and default to the package with the nearest manifest.
Turn off `tep.projectMode` to work on individual source files. Only trust
projects you are prepared to run locally.

## Language server

Other editors can start `tep lsp` as a child process speaking LSP over
stdio. Use a file URI and initialize with the workspace directory. Positions
use zero-based UTF-16 columns. The server accepts incremental range edits
and full replacements. Invalid batches and stale document versions are
ignored. Clients supporting versioned workspace edits receive the current
document version for open buffers. The custom request `tep/expandMacro`
takes a `textDocument` identifier and returns the expanded source as a
string. The VS Code command **tep: Show Macro Expansion** displays it.

* The index covers explicit workspace members, their targets, reachable
  dependencies, integration tests and other files under `src/`. It reads
  compiler inputs from unsaved documents and local files. Run `tep fetch`
  first when the project requires a registry or Git dependency. Editing
  does not execute programs or regenerate lockfiles.
* Semantic tokens, dot completion, signatures, hover types, implementation
  lookup, references, folding ranges, selection expansion, document symbols
  and workspace searches share lexer, AST and checked program information.
  Completion after an unfinished dot can use a temporary repaired statement
  to infer the receiver's type. Actual diagnostics use the original text.
* Accept a suggested module or collection to insert its import. **Organize
  Imports** sorts adjacent, unannotated imports. **tep: Remove Unused
  Imports** applies the compiler's unused-import lint. Both preserve
  commented lines and public re-exports.
* Quick fixes can make a binding mutable, add a compiler-provided missing
  match witness or insert required methods for a local trait implementation.
  Replace generated panic bodies before shipping.
* Rename supports ordinary tep functions and unshadowed local bindings.
  The server checks the affected targets before returning edits. Parameter
  labels, field and method names, ambiguous aliases, interpolation and
  generated symbols have incomplete reference coverage. The server can
  refuse edits when another affected file contains an error.
* Extract variable and function operate on single-line expressions after
  a return, assignment or print opening. Inline variable accepts immutable
  scalar literals. These refactorings recheck the edited program. Review
  inferred types, evaluation order and intent before accepting changes.

Changes reuse checked targets outside the affected dependency closure.
External file changes trigger a full scan. Individual affected targets
still run a synchronous compiler check. A large initial index, changes to
widely imported modules, broken manifests or uncached dependencies can
delay or limit results. The server does not run background build scripts
or implement request cancellation. Some bundled library definitions have
no corresponding file on disk. Native VS Code validation currently covers
Linux x86-64 only.

## Reproduce the tests

From the checkout, with Node, npm, unzip, Clang, LLVM and GDB available,
use the following commands. The host test downloads a temporary VS Code
distribution unless `VSCODE_EXECUTABLE_PATH` selects an existing executable.
It extracts the VSIX, uses isolated profile and extension directories, and
opens a newly created project. Omit `TEP_TEST_GDB` to skip only the native
debugger exercise.

```sh
cargo build --locked
cargo test --locked -p tep --test editor --test editor_protocol --test macro_imports
export PATH="$PWD/target/debug:$PATH"
cd editors/vscode
npm ci --ignore-scripts
npm test
env -u DISPLAY -u WAYLAND_DISPLAY TEP_TEST_GDB=1 npm run test:host
```

Use `npm run package` to regenerate `tep.vsix` with the shared TextMate
grammar and the production LSP client dependencies. The extension manifest
uses the three-part version 0.8.0 with the VSIX prerelease flag. The
compiler reports its full development version independently. The package
is intended for local installation only.
