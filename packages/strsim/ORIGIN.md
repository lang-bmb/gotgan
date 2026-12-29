# Origin of the `strsim` package

## Source

- Crate: `strsim` 0.11.1 (crates.io), "Implementations of string similarity metrics."
- Repository: <https://github.com/rapidfuzz/strsim-rs>, commit `76c5a900e6e12cfc605eee5ab6e36300384c8682` (from the crate's `.cargo_vcs_info.json`).
- Files read: `src/lib.rs` (the code and its tests).
- Licence of the origin: `MIT`. Its text is kept unchanged in [`LICENSE-MIT-origin`](LICENSE-MIT-origin). The port itself is under the repository's MIT licence.

## What was ported

| Origin (Rust) | Port (BMB, `src/strsim.bmb`) |
| --- | --- |
| `hamming`, `generic_hamming` | `hamming`, `hamming_of`; `None` where the origin returns `Err(DifferentLengthArgs)` |
| `levenshtein`, `generic_levenshtein` | `levenshtein`, `levenshtein_of` |
| `osa_distance` | `osa_distance`, `osa_of` |

The functions named `_of` take slices of any type with equality; the others take texts and count characters, not bytes.

## Contracts

- `hamming_of` counts the places where the two differ (`differing`), and gives none exactly when the lengths differ.
- `levenshtein_of` and `osa_of` give the value of the recurrence that defines the distance (`lev`, `osa`): the least of an insertion, a deletion and a replacement, and for `osa` also of exchanging two neighbours. The program keeps one row (three for `osa`) of the table the recurrence describes; the contract does not mention rows.
- Three laws of `lev` are proved for whoever needs them: only equal sequences have distance 0 (`zero_is_same`), equal ones do (`same_is_zero`), and the distance is the same both ways (`both_ways`).
- `chars_of` gives the characters of a text in order, each the one that begins where the one before ends, up to where none begins.

That the recurrence is the *least number of steps* is the textbook definition and is not proved from a notion of editing.

**Without a law, on purpose:** nothing is proved of `osa` but its recurrence. It is not a metric: exchanged neighbours may not be edited again.

**Proof cost** (the compiler of 2026-12-29, Z3 4.15.4): 19 definitions, 254 obligations, total rlimit 8,558,930 with the standard library it uses, the largest single query 555,558. The largest definition is `osa_of` with 6,694,039.

**Wrong versions.** Of the 119 one-place changes `bmb mutate` makes, 108 give a wrong answer or end the program on the tests below, and the proof refuses every one. 7 are proved and give the same answers: a tie between equal numbers, a number given twice of which one is enough, or the room reserved at first.

## What was changed, and why

- **Texts become vectors of characters first.** The origin decodes the second text again for every character of the first. For short texts the vectors cost more than they save, and `hamming`, which needs none, pays for them too (see Speed).

## What was left out

`damerau_levenshtein`, and the measures that answer with a floating point number (`jaro`, `jaro_winkler`, `sorensen_dice` and the `normalized_` forms).

## Speed

One distance between two texts of `n` characters, a quarter of them of two or three bytes, in microseconds, least of nine runs.

| Function | n | origin | this package | ratio |
| --- | --- | --- | --- | --- |
| `hamming` | 8 | 0.021 | 0.057 | 2.71 |
| `hamming` | 32 | 0.074 | 0.135 | 1.83 |
| `hamming` | 200 | 0.428 | 0.746 | 1.74 |
| `hamming` | 2,000 | 10 | 12.8 | 1.28 |
| `levenshtein` | 8 | 0.101 | 0.126 | 1.25 |
| `levenshtein` | 32 | 1.36 | 1.2 | 0.88 |
| `levenshtein` | 200 | 49.8 | 52.4 | 1.05 |
| `levenshtein` | 2,000 | 5,074 | 5,414 | 1.07 |
| `osa_distance` | 8 | 0.179 | 0.18 | 1.0 |
| `osa_distance` | 32 | 2.27 | 1.38 | 0.6 |
| `osa_distance` | 200 | 231 | 133 | 0.57 |
| `osa_distance` | 2,000 | 23,914 | 11,813 | 0.49 |

`osa_distance` is faster for long texts: whether two neighbours are exchanged changes with the data, and here the least of the candidates is taken without a branch.

## Tests

`gotgan test` builds `tests/driver.bmb` with the package and runs the 629 cases of `tests/reference.txt`: two texts, one a line, and the three distances. 29 pairs are those of the origin's own tests; 600 are made at random over few characters, of one to four bytes each. The expected output was computed by the origin crate (`tests/reference/`, a Cargo program depending on `strsim = "=0.11.1"`).
