# Async TCP chat server and client

Real-time line-delimited UTF-8 chat server, interactive/one-shot client, and self-contained loopback multi-client demo built on `std.task` and `std.net.AsyncTcpListener` / `AsyncTcpStream`.

## Usage

```sh
target/debug/tep test --manifest-path examples/apps/chat/tep.toml --frozen
target/debug/tep build --manifest-path examples/apps/chat/tep.toml --frozen -o chat
./chat demo
# In one terminal
./chat server --host 127.0.0.1 --port 9060 --max-clients 2

# In a second terminal
./chat client --port 9060 --name alice

# In a third terminal
./chat client --port 9060 --name bob --send "hello"
```

## CLI Modes

- `chat server [--host 127.0.0.1] [--port 0] [--max-clients N]`
  - Prints `listening <host>:<port>` flushed to stdout once bound.
  - Accepts concurrent clients and broadcasts `JOIN <nick>\n`, `<nick>: <text>\n`, and `LEAVE <nick>\n`.
  - When `N > 0`, stops accepting after `N` clients connect, drains all active clients cleanly, and exits 0.
  - Any connected client can send `/shutdown`. Use this example only on a trusted local network.
- `chat client --host 127.0.0.1 --port P --name <nick> [--send <msg>]`
  - Repeatable `--send <msg>` sends messages, prints broadcasts, sends `/quit`, and exits 0.
  - Without `--send`, reads lines from stdin on a dedicated thread that signals the async client through a bounded wakeup channel.
- `chat demo`
  - Connects two async clients (`alice` and `bob`) on loopback, verifies join and message broadcasts, sends `/quit`, drains the server, and exits 0.

## Protocol

- Client -> server: `JOIN <nick>\n`, `MSG <text>\n`, `/quit\n`, `/shutdown\n`
- Server -> client: `JOIN <nick>\n`, `<nick>: <text>\n`, `LEAVE <nick>\n`, `ERR <reason>\n`

## Architecture

- `src/protocol.tep` validates nicknames, parses commands, formats broadcasts, and implements `LineBuffer` to handle coalesced or fragmented UTF-8 lines up to 1 KiB.
- `src/main.tep` coordinates clients through `Arc[ServerHub]` containing an `AsyncMutex[Vec[ClientEntry]]`. Each client keeps a bounded (`cap = 64`) `Arc[Mutex[Vec[String]]]` outbound queue paired with a `bounded(1)` async wake signal channel (`AsyncSender[()]/AsyncReceiver[()]`) so cancellation of a pending wakeup does not consume queued messages. A full queue drops new broadcasts for that slow client. Each connection multiplexes `stream.read`, outbound wakeups, and `CancellationToken.cancelled()` via `task.select`.
