# taskapi

A concurrent SQLite-backed task management REST API written in pure tep, linking directly against `libsqlite3` via `@link("sqlite3")` C FFI.

## Architecture

| File | Responsibility |
| --- | --- |
| [src/sqlite.tep](src/sqlite.tep) | Safe RAII `Database` and `Statement` wrappers with `Drop` (`sqlite3_close_v2` / `sqlite3_clear_bindings` / `sqlite3_finalize`), NUL-byte and length validation, `sqlite3_busy_timeout(5000)`, schema initialization, and strictly parameterized CRUD queries. |
| [src/config.tep](src/config.tep) | Configuration loader supporting defaults, optional `key=value` or JSON file, `TASKAPI_*` environment overrides, CLI flags, and bounds validation. |
| [src/log.tep](src/log.tep) | Structured JSON-line logger writing RFC 3339 / ISO 8601 UTC timestamps (`std.time.DateTime.now_utc()`), level filtering, method, path, status, and millisecond latency (`std.time.Instant`) to stderr. |
| [src/api.tep](src/api.tep) | `std.http.Router` setup, strict JSON/query/field validation (`std.json`, `std.time.Date.parse_iso`), JSON serialization, and REST endpoint handlers. |
| [src/main.tep](src/main.tep) | CLI startup, TCP listener binding (`http://<host>:<port>/` flushed immediately to stdout), bounded work queues, concurrent HTTP workers, graceful shutdown (`--max-requests`), and unit tests. |
| [integration_test.py](integration_test.py) | End-to-end Python test harness verifying concurrent CRUD, rollback, filters, pagination, SQL injection safety, error statuses, restart persistence, bad config/db exits, structured logs, and sanitizer cleanliness. |

## Request and transaction ownership

One acceptor sends owned sockets to four HTTP workers through an eight-slot
queue. When the queue fills, the acceptor blocks before accepting another
socket. Each worker parses one request per connection, sends the owned request
and a one-shot response sender through a four-slot queue, then writes the reply.
Slow reads and writes occupy a worker, leaving other workers available. The
configured timeout applies separately to reading and writing.

The main thread opens, uses and closes one SQLite connection. It runs the router,
validation, database operations and JSON serialization serially. No raw handles
or prepared statements cross a thread boundary. This also keeps `:memory:`
databases consistent across clients. A slow query or SQLite lock can delay all
requests. The SQLite busy timeout is five seconds.

POST, PUT, PATCH and DELETE run inside `BEGIN IMMEDIATE` through response
construction. This covers read-modify-write PATCH operations and fetching
the newly inserted row. A successful response is sent only after commit.
An error rolls back the transaction. Before dispatch, any leftover transaction
must be rolled back or the service returns 503. The database thread never
waits for socket I/O inside a transaction.

At `--max-requests N`, the acceptor stops after N connections. The workers drain
the socket queue and drop their request senders. The main thread finishes
the last queued request, joins all threads and closes SQLite. Disabling
timeouts allows a stalled client to delay shutdown indefinitely.

## Build, Run, and Test

From `examples/apps/taskapi/`:

```sh
# Type-check with frozen lockfile
../../../target/release/tep check --frozen

# Run inline unit tests (links libsqlite3 automatically)
../../../target/release/tep test --frozen

# Build release binary
../../../target/release/tep build --release --frozen

# Run end-to-end integration tests (builds release binary automatically)
python3 integration_test.py

# Run integration tests against a prebuilt (e.g., ASan/UBSan) binary
python3 integration_test.py --binary /path/to/taskapi-asan
```

### ASan / UBSan / LSan Verification

When building sanitized binaries directly via `--emit ir` (for example in `scripts/apps.py`), pass **`-lsqlite3`** alongside `-lm` when linking:

```sh
clang -pthread -O1 -g -fsanitize=address,undefined -fno-omit-frame-pointer -c ../../../runtime/host.c -o host.o
../../../target/release/tep build --release --frozen --emit ir > taskapi.ll
# Add `sanitize_address` to each `define ... {` line, verify with `opt -passes=verify`, then link:
clang -pthread -O1 -g -fsanitize=address,undefined -fno-omit-frame-pointer taskapi.ll host.o -lm -lsqlite3 -o taskapi-asan
python3 integration_test.py --binary ./taskapi-asan
```

## Configuration

Precedence (lowest to highest): **defaults < config file < environment variables < CLI flags**.

| Key | Env Var | CLI Flag | Default | Validation |
| --- | --- | --- | --- | --- |
| config path | `TASKAPI_CONFIG` | `--config PATH` | none | readable UTF-8 file <= 1 MiB |
| `host` | `TASKAPI_HOST` | `--host ADDR` | `"127.0.0.1"` | non-empty, no whitespace/control chars |
| `port` | `TASKAPI_PORT` | `--port PORT` | `8080` | `0..=65535` (`0` = ephemeral port) |
| `db` | `TASKAPI_DB` | `--db PATH` | `"tasks.db"` | non-empty, no NUL bytes |
| `log_level` | `TASKAPI_LOG_LEVEL` | — | `"info"` | `debug`, `info`, `warn`, or `error` |
| `max_body` | `TASKAPI_MAX_BODY` | — | `1048576` | `1..=16777216` bytes |
| `timeout_ms` | `TASKAPI_TIMEOUT_MS` | — | `10000` | `0..=3600000` ms |
| `max_requests` | — | `--max-requests N` | `0` | `0` = serve continuously, `N > 0` = drain and exit after `N` accepted connections |

Config files starting with `{` are parsed as JSON objects; otherwise they are parsed as `key=value` lines ignoring blank lines and `#` comments.

## API Reference

All responses except `204 No Content` return `Content-Type: application/json`. Errors use `{"error":"...","code":<status>}`.

- `GET /health` -> `200 OK` `{"status":"ok","db":"ok","timestamp":"2026-12-25T00:00:00Z"}`
- `GET /tasks` -> `200 OK` JSON array of tasks. Query params: `status` (`open`|`done`), `priority` (`low`|`medium`|`high`), `limit` (`1..=1000`, default `100`), `offset` (`0..=1000000000`, default `0`).
- `POST /tasks` -> `201 Created` + `Location: /tasks/<id>`. Requires `Content-Type: application/json`. Fields: `title` (required, trimmed non-empty, <= 200 chars), `description` (optional, <= 2000 chars), `status` (`open`|`done`, default `open`), `priority` (`low`|`medium`|`high`, default `medium`), `due_date` (optional `YYYY-MM-DD` or `null`).
- `GET /tasks/:id` -> `200 OK` or `404` (`400` for non-positive/non-integer id).
- `PUT /tasks/:id` -> `200 OK` full replacement (`title` required; omitted optional fields reset to defaults; `created_at` preserved).
- `PATCH /tasks/:id` -> `200 OK` partial update (only provided fields change; `"due_date": null` clears `due_date`).
- `DELETE /tasks/:id` -> `204 No Content` or `404`.

### `curl` Examples

```sh
# Health check
curl -s http://127.0.0.1:8080/health

# Create a task
curl -si -X POST http://127.0.0.1:8080/tasks \
  -H 'Content-Type: application/json' \
  -d '{"title":"Verify backups","priority":"high","due_date":"2026-12-31"}'

# List high-priority open tasks
curl -s 'http://127.0.0.1:8080/tasks?status=open&priority=high&limit=20&offset=0'

# Partial update
curl -s -X PATCH http://127.0.0.1:8080/tasks/1 \
  -H 'Content-Type: application/json' \
  -d '{"status":"done","due_date":null}'

# Delete
curl -i -X DELETE http://127.0.0.1:8080/tasks/1
```

## Integration coverage

The harness exercises 64 HTTP requests. In the concurrent session it keeps one
request incomplete while twelve clients create different tasks and four clients
patch distinct fields on the same task. It checks all fields survived, injects
an SQLite failure after an insertion and verifies the insert was rolled back.
The incomplete request finishes last, exercising shutdown with work in flight.
