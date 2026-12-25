# Weather station

Run `python3 scripts/ecosystem.py` from the repository root after `cargo build --release --locked`.
The script installs tep into a temporary prefix and publishes two example libraries only to a fresh filesystem registry.
It creates the two application manifests with `tep new` and `tep add`. The station consumes weather, which depends on temperatures.
The converter depends directly on temperatures. Changing the station reading exercises formatting, tests, display output and debugger inspection.
See the [ecosystem guide](../../docs/tools/ecosystem.md) for prerequisites and commands.

## Keep the applications

Pass a new directory to keep a local copy after the exercise. This mode
skips the final uninstall. The publishing token is discarded, so use the
sample registry for reading. Create a fresh registry for your own releases.
The following commands start at the repository root.

```sh
python3 scripts/ecosystem.py --keep target/weather-demo
cd target/weather-demo
export TEP_HOME="$PWD/prefix" TEP_REGISTRY="$PWD/registry"
export PATH="$TEP_HOME/bin:$PATH" XDG_CACHE_HOME="$PWD/cache"
tep search temperature
(cd station && tep tree && tep run --frozen)
(cd convert && tep run --frozen)
tep registry serve --port 0
```

Open the printed address and search for `weather`. Stop the server with
Ctrl+C. Open the `station` folder in VS Code or run `tep debug` there.
The `delivery` directory contains the verified source archive extracted
into a fresh project. The `station` directory includes vendored sources.
Run `tep toolchain uninstall` with this prefix selected to remove the
compiler. All other demo data stays inside the supplied directory.
