"""Deterministic compiler scaling and correctness fixtures."""
from pathlib import Path


def wide(n):
    # Each statement has a constant number of live inputs. New temporaries
    # and move paths accumulate, but no statement can observe another record.
    head = "struct Item:\n    value: usize\n\nfn main():\n    var total: usize = 0\n"
    body = "".join(f"    let item{i} = Item(value={i})\n    total += item{i}.value\n"
                   for i in range(n))
    return head + body + "    print(total)\n"


if __name__ == "__main__":
    import sys
    dest = Path(sys.argv[1])
    dest.mkdir(parents=True, exist_ok=True)
    for size in [64, 128, 256, 512, 1024]:
        (dest / f"wide{size}.tep").write_text(wide(size))
