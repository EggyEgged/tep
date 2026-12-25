# tep for VS Code

Install `tep.vsix` from **Extensions → Install from VSIX** and open a trusted
folder containing a tep project. The extension needs a local tep 0.8 compiler.
Set `tep.executable` in user settings if it is outside PATH. Run **tep: Restart
Language Server** after changing this setting.

```json
{
  "tep.executable": "/home/me/tep/bin/tep",
  "tep.inlayHints": true,
  "tep.projectMode": true,
  "tep.runArguments": ["notes.txt"],
  "[tep]": {
    "editor.defaultFormatter": "tep-lang.tep",
    "editor.formatOnSave": true,
    "editor.codeActionsOnSave": {"source.organizeImports": "explicit"}
  }
}
```

Use **tep: Create Project** to choose a template. The editor toolbar runs,
tests or debugs the nearest package. Set `tep.projectMode` to false to use
the active file. Save changes before launching. Run arguments are passed
directly to the program. For native debugging, install GDB with Python and
DAP support and set a source breakpoint. This launch profile builds the
active package or file in a temporary directory.

```json
{
  "version": "0.2.0",
  "configurations": [
    {"name": "Debug tep", "type": "tep", "request": "launch", "source": "${file}", "args": []}
  ]
}
```

Use an absolute `program` path instead of `source` to launch a prebuilt binary.
**tep: Show Macro Expansion** opens the expanded buffer alongside the source.
Use Rename Symbol for function names and unshadowed locals, Go to
Implementations on a trait, and Quick Fix for repairs. Select a return
expression to extract it into a variable or function. Some actions need a
successful compiler check. Review changes before accepting them. This is an
experimental extension with a local compiler and no marketplace integration.
