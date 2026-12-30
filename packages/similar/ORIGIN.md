# Origin of the `similar` package

## Source

- Crate: `similar` 2.7.0 (crates.io), "A diff library for Rust".
- Repository: <https://github.com/mitsuhiko/similar>, commit `28c146b628119065e9a4dae569eaa570a4632c17` (from the crate's `.cargo_vcs_info.json`).
- Files read: `src/algorithms/myers.rs`, `src/algorithms/replace.rs`, `src/algorithms/utils.rs`, `src/common.rs`, `src/types.rs`, `src/udiff.rs`, `src/text/abstraction.rs`.
- Licence of the origin: `Apache-2.0`. Its text is kept unchanged in [`LICENSE-APACHE-origin`](LICENSE-APACHE-origin). The port itself is under the repository's MIT licence.

## What was ported

| Origin (Rust) | Port (BMB, `src/similar.bmb`) |
| --- | --- |
| `DiffOp`, without `Replace` | `Op` with its `What` |
| `algorithms::myers::diff` | `diff` |
| `algorithms::Replace` | `gather`; a replacement is a deletion and then an insertion |
| `str::tokenize_lines` | `lines` |
| `group_diff_ops`, `UnifiedDiff` | `unified`, `unified_diff` |

`diff` and `gather` take slices of any type with equality.

## Contracts

- `diff` and `gather` give steps that lead from the start of both sequences to the end of both (`leads`): each begins where the one before it ends, none is empty or leaves the sequences, and the elements a step calls equal are equal. Whoever follows the steps therefore makes the second sequence out of the first.
- `lines` gives texts that are the text itself when put one after another (`joined`).

**Without a contract, on purpose:** that the steps are the fewest is not proved, only tested; it is what the search is for, and the steps are right without it. `middle` promises only a point that lies between the ends. `unified`, `unified_diff` and the functions that write for them (`hunk`, `mark`, `range`) have no contract: they say nothing of the text they write, which is compared with the origin.

**Proof cost** (the compiler of 2026-12-30, Z3 4.15.4): 21 definitions, 599 obligations, total rlimit 8,222,111 with the standard library it uses, the largest single query 261,650. The largest definition is `middle`.

## What was changed, and why

- **A search that finds no use ends.** When the point `middle` finds is a corner, or there is none, `conquer` deletes and inserts what is left. The origin would call itself again with the same ranges. No input is known that gets there: 6,000 random pairs gave the origin's steps.
- **The two rows of the search** are plain vectors with the diagonal 0 in the middle; the origin wraps them in a type that adds the offset.
- Sequences of more than 2^40 elements are not searched but deleted and inserted whole, so that the calculations cannot overflow.

## What was left out

The other algorithms (`patience`, `lcs`), deadlines, `Compact` (which moves the steps up and down to join them; so the unified form can differ from the origin's `TextDiff`, and is as right), words and characters as elements, `inline` changes, `get_close_matches` and `serde`.

## Speed

The unified form of two texts of `n` lines of about 40 bytes, with 3 equal lines around a change: reading both, splitting, searching and writing; least of nine runs of a whole program, without what an empty run takes. The origin's functions are those of the table above, on borrowed lines.

| n | lines changed | ratio to the origin |
| --- | --- | --- |
| 200 | 5 | 1.40 |
| 5,000 | 20 | 1.62 |
| 50,000 | 100 | 1.52 |
| 5,000 | 1,500 | 0.53 |
| 3,000 | all | 0.47 |

With few changes the time is that of splitting: the lines are copied here and borrowed there.

## Tests

`gotgan test` builds `tests/driver.bmb` with the package and runs the 619 cases of `tests/reference.txt`: the texts of the origin's own tests of the unified form, the example of Myers' paper, 300 pairs of random letters for the steps, and 300 pairs of random lines for the unified form with 0, 1, 2, 3 and 100 equal lines around a change. The expected output was computed by the origin crate (`tests/reference/`, a Cargo program depending on `similar = "=2.7.0"`).
