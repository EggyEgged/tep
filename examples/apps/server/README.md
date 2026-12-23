# Loopback HTTP server

Serve one HTTP/1.1 request on an ephemeral 127.0.0.1 port.

Follow the [workspace setup](../README.md), then run these commands from
this package directory.

```sh
tep test --frozen
tep build --release --frozen
tep run --frozen
```

Open the printed URL within 30 seconds. GET / returns text and GET /status returns JSON. Restart for each request. Other routes return 404. This demo limits headers to 16 KiB and uses a three-second peer I/O timeout. Request bodies, TLS and persistent connections are unsupported.

See [implementation and tests](src/main.tep).
