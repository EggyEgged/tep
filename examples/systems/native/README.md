# C host and tep byte transformer

The C host owns a byte buffer and a `Sink`. It passes callbacks into tep,
receives an uppercase function pointer back and prints a summary formatted
by a variadic libc call. Run these commands at the repository root with
the built `tep` on PATH.

```sh
dir=target/transform
tep build examples/systems/native/transform.tep --emit staticlib --out-dir "$dir"
gcc -std=c17 -Wall -Wextra -Werror -I "$dir" examples/systems/native/driver.c "$dir/transform.a" -o "$dir/static-demo"
"$dir/static-demo" 'Hello, tep!'

tep build examples/systems/native/transform.tep --emit cdylib --release --out-dir "$dir"
gcc -std=c17 -Wall -Wextra -Werror -I "$dir" examples/systems/native/driver.c "$PWD/$dir/transform.so" -o "$dir/shared-demo"
"$dir/shared-demo" 'hello again'
```

Each build emits `transform.h`. The driver limits input to 256 bytes and
changes only ASCII lowercase letters. Its startup assertions also exercise
embedded zero bytes, a null pointer, a short output buffer and C default
argument promotions. Keep the library loaded while using the returned
callback. No function retains a caller pointer.
