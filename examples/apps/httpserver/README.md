# Async HTTP server

Concurrent HTTP/1.1 server built on `std.task` and `std.http.AsyncServer` with keep-alive connections, bounded connection backpressure, atomic request metrics, and cooperative `CancellationToken` shutdown.

## Usage

```sh
target/debug/tep test --manifest-path examples/apps/httpserver/tep.toml --frozen
target/debug/tep build --manifest-path examples/apps/httpserver/tep.toml --frozen -o httpserver
./httpserver --host 127.0.0.1 --port 0 --workers 2 --max-connections 64 --max-requests 3
```

## CLI Flags

- `--host ADDR` (default `127.0.0.1`): bind address.
- `--port PORT` (default `0`): TCP port (`0` selects an ephemeral port).
- `--workers N` (default `2`): runtime worker count (`0` = online CPUs, `1` = `current_thread`, `2..=64` = `multi_thread(N)`).
- `--max-connections M` (default `64`): maximum concurrent connections (`1..=4096`).
- `--max-requests K` (default `0`): trigger graceful shutdown at request `K` and drain any requests already in flight (`0` = unlimited).

Once bound, the server prints `http://<host>:<actual_port>/` flushed to stdout.

## Endpoints

- `GET /` -> `200 text/plain; charset=utf-8` (`Hello from tep async server!\n`)
- `GET /health` -> `200 application/json` (`{"ok":true}\n`)
- `GET /metrics` -> `200 application/json` (`{"requests":N}\n`)
- `POST /echo` -> `200` echoing request body bytes and `Content-Type` (defaults to `application/octet-stream`)
- `GET /info` -> `200 application/json` (`{"server":"tep-httpserver","workers":N,"max_connections":M}\n`)
- Other paths -> `404 application/json` (`{"error":"not found"}\n`)
- Wrong method on a known path -> `405 application/json` (`{"error":"method not allowed"}\n`)

## Architecture

- `src/config.tep` parses and validates CLI arguments.
- `src/main.tep` configures a `Runtime`, wraps shared `AtomicUsize` request counters and root `CancellationToken` in `Arc`, and dispatches requests through `AsyncServer.with_limits`.
- When `--max-requests K` is reached, the handler sets `Connection: close` on the response and cancels the root token so `AsyncServer.serve` stops accepting and drains active connection tasks cleanly.
