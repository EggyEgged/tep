# Proofs behind the dev.3 native code

[Results](DEV3.md) · [Disassembly and counters](CODEGEN.md) · [Native build modes](MODES.md) · [Loop tests](../../compiler/tep_llvm/tests/ranges.rs)

## Where the analysis runs

The [emitter](../../compiler/tep_llvm/src/emit/mod.rs) sees type-checked,
specialized MIR after ownership checking. It emits the original blocks
and can add one optimized path for a small loop. The driver selects
this path for release builds independently of source debug information.
Development and test builds retain the original loop. The interpreter, borrow checker,
layout, ownership transfers and destructor analysis are unchanged.
The optimization needs neither a public MIR change nor a target-specific
vector type. Clang's normal passes promote temporary scalar slots, fold
guards, select instructions, unroll, vectorize and handle tails.

## Range proofs

Consider an ordinary reduction over a borrowed slice.

```tep
fn sum(values: &[i32], initial: i64) -> i64:
    var total = initial
    for i in 0..values.len():
        total += i64.from(values[i])
    return total
```

The [implementation](../../compiler/tep_llvm/src/emit/ranges.rs) requires
a `usize` induction with an exact `index < end` header, unit increment and
back edge. The first comparison still dominates entry. An empty or
reversed range never evaluates `end - 1`, a length load or a capacity test
from the loop. On a nonempty range, both `last = end - 1` and
`count = end - index` fit. Every live index is in `[index, last]`. The
latch can reach `end` including `usize.MAX` without overflowing.

For the example, the length comparison follows from the range itself.
The signed accumulation still needs a proof. Let `a` be the initial i64
value. Compute the two distances to the signed limits using unsigned
64-bit differences. These distances fit from zero through 2⁶⁴−1, even
for `i64.MIN`. Each i32 addend has magnitude at most 2³¹. The condition

```text
count <= min((MAX - a) >> 31, (a - MIN) >> 31)
```

proves **every prefix** representable, independent of cancellation.
Unsigned inputs use only upper headroom and a conservative bound of
two to the input bit width. Check the accumulator, operand temporaries
and store positions for single definitions in the selected trace.
Require a genuine widening conversion, an output at least as wide as a
pointer, and compatible signedness. Keep all other checked adds.
This is why a reduction starting at MAX and adding zero is allowed
to succeed through the checked path.

### Other guard inputs

| Fact | Guard and limit |
|---|---|
| Stable storage | Read only local array or Vec length, or the metadata of a stable slice pair. Skip a borrowed Vec or a rewritten header. For a vector that also grows, its incoming length is a safe lower bound. |
| Index arithmetic | Propagate unsigned upper bounds through copies, constants, invariant operands, `+` and `*`. Compute the upper result of each operation with LLVM overflow intrinsics. Check every intermediate, even if the result is later masked. |
| Indexed access | Require each upper bound to be strictly less than the corresponding length. Unsupported projections or missing bounds stop specialization. Scalar indexed writes cannot change the container header. |
| Capacity | Require exactly one recognized scalar push if present, using a direct mutable borrow of a stable local vector. Require `count <= cap - len`. Length never exceeds capacity. Update it after each write. |
| Pure helper | Inspect at most one level, one block, 32 statements and 24 locals. All arguments and the result are machine-sized unsigned integers. Only recognized constants, copies, integer arithmetic, masking and right shifts enter the summary. Preserve shift checks at their original spans. |
| Product recurrence | Replace at most one exact `i * k` for non-power-of-two literal k greater than one. Initialize at the actual starting index. Each consumed product is proven valid. The unobserved final recurrence increment is modular, with no overflow promise. A masked value is an upper bound only. |

Bound the selected body to 96 statements. A failed guard runs the
original body starting at the first iteration. Its latch returns to
the original comparison, bypassing the guard thereafter. No preflight
failure itself panics. A failed bound for a late access therefore cannot
move that panic ahead of an earlier divide, append or overflow. Unknown
calls, indirect writes, callbacks and drop glue in the selected path
prevent the transformation. Other operations, including division,
retain their checks. No new blanket `noalias`, alignment, nonnull,
`inbounds`, fast-math, `nsw` or `nuw` promises are needed.

## Allocation and ownership

The [buffer emitter](../../compiler/tep_llvm/src/emit/alloc.rs) uses the
same growth contract as [the hosted runtime](../../runtime/buffer.inc).
On a successful allocation the logical length is zero. Keep the actual
returned capacity, including zero-stride behavior. On the growth side of
a local vector insertion, reserve can update a temporary copy of the
header. Copy it back on success. The header itself has no ownership
operation, and only one vector owns the allocation. This lets scalar
replacement promote the original fields. A direct local borrow is a
profitability hint, never a safety proof. Using the temporary for
borrowed receivers and variable-length text increased inlining costs.
The revised emitter keeps their direct path.

Vector literals already have evaluated, independent element slots. On
successful allocation, copy each representation once into its final
slot and publish the final length. A buffer clone with an already known
byte count similarly requires one allocation and one copy. A successful
allocation proves the requested byte size fits. User-defined Clone and
drop code still runs where required. Physical byte movement can be zero
without suppressing logical ownership or destruction.

Pop shares back extraction with the owned iterator. Empty pop produces
None. Indexed removal first validates the index. For ordered removal
the suffix length is bounded by the live allocation and can overlap its
destination, so use `llvm.memmove`. Swap removal copies the last element
only for distinct positions. Only the returned value and the shortened
live prefix remain owned. See [focused tests](../../compiler/tep_llvm/tests/vector_removal.rs)
and [ablation results](../../benchmarks/v09/dev3/removal/README.md).

### Reserved slice copy

The compiler also recognizes a two-argument helper that reserves the
source length, iterates a shared scalar slice, and pushes each copied
value into the same exclusively borrowed vector. The matcher checks the
complete five-block MIR graph, all temporary definitions and operands,
both lengths, the unit result and the absence of other effects. It uses
no function names. A changed count, extra statement or different value
keeps ordinary lowering. The [memory rules](../systems/memory.md) require
the source to remain readable throughout the exclusive operation. This
permits a copy into independent destination storage. Both paths call the
same growth routine once for the same request. `tep_rt_append` skips
the copy on failure or zero length and publishes the new length after
success. The allocation guard retains the original reserve span.
[Failure injection](../../benchmarks/v09/results/linux-x64-dev3/loops.json)
covers nonzero offsets, empty sources, spare capacity, growth and
failures on both allocation requests.

## Transformations left out

- A source-level mutable reference alone does not establish LLVM's
  function-wide alias contract. Escaping pointers, reborrows and calls
  require a separate proof. Preserve LLVM's own runtime overlap tests.
- Floating-point reassociation, contraction and reduction reordering
  would change the strict computation. The ordered checksum is part of
  the work. No speculative load beyond the final valid element is allowed.
- Whole-program devirtualization needs the complete target set. Inlined
  generic calls do not justify rewriting a data-dependent trait call.
  A separate tag-only Option rewrite reduced instructions without a
  reliable time benefit. Keep address identity and enum layout.
- The current pass does not solve arbitrary loop nests, callback effects,
  mutable pointer aliasing, unknown strides or arbitrary recurrences.
  Its code size cost includes both paths. Use the measured regression
  ledger before increasing budgets or adding another specialization.
