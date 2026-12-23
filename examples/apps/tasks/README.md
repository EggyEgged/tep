# Task manager

Keep a task list between runs.

Follow the [workspace setup](../README.md), then run these commands from
this package directory.

```sh
tep test --frozen
tep build --release --frozen
tep run --frozen -- add "Learn tep"
tep run --frozen -- list
tep run --frozen -- done 1
tep run --frozen -- delete 1
```

Use a fresh working directory for this example. Each line of .tep-tasks is UTF-8 with a minus or plus sign followed by a space and an open or completed task title. IDs count from one and change after deletion. Replacement uses a temporary file and rename. There is no writer lock or crash durability guarantee. Usage and format errors print a message but can return zero.

See [implementation and tests](src/main.tep).
