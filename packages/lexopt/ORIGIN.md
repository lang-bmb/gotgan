# Origin of the `lexopt` package

## Source

- Crate: `lexopt` 0.3.2 (crates.io), a small reader of command lines.
- Repository: <https://github.com/blyxxyz/lexopt>, commit `f52c6a620b59dcadb01701c039cd4b270e2d5966` (from the crate's `.cargo_vcs_info.json`).
- Files read: `src/lib.rs`.
- Licence of the origin: MIT, kept unchanged in [`LICENSE-MIT-origin`](LICENSE-MIT-origin). The port itself is under the repository's MIT licence.

## What was ported

| Origin (Rust) | Port (BMB) |
| --- | --- |
| `Parser::from_args` | `lexopt::from_args` |
| `Parser::from_iter`, `Parser::from_env` | `lexopt::from_iter`, given `std::env::args()` |
| `Parser::next` | `lexopt::next` |
| `Parser::value` | `lexopt::value` |
| `Parser::optional_value` | `lexopt::optional_value` |
| `Arg::unexpected` | `lexopt::unexpected` |
| `Display` of `Error` | `lexopt::message` |

## Contracts

- **One step** (`stepped`): what `next` gives is said from the state before it, case by case, and so is the state after it. Letters left of an argument give the next letter; a value after an `=` that was not asked for is an error, and that argument is done; else the next argument is a value, a name up to its `=`, the first of some letters, or a value as it stands when `--` came before. None is given only at the end.
- **Nothing is lost**: the arguments stay what they are (`same`), and each value and name is the very bytes of its argument from one place to another (`cut`).
- **A value is taken once** (`taken`, `valued`): `value` gives what is left of the argument, or else the whole next argument, also one that begins with `-`; it fails only at the end. `optional_value` gives what is left and never the next argument.

These functions have a contract without an `ensures`: `lexopt::message` and `lexopt::short` (the name of a letter for an error). So no contract says which option an error names; the tests do.

**Proof cost** (the compiler of 2027-01-01, Z3 4.15.4): 16 definitions, 119 obligations, total rlimit 1,321,504, the largest single query 140,783.

**What the proof refuses.** All 151 programs that one wrong edit makes of the functions that read (a comparison or a condition changed, a number, an index or an operator changed), but for one that is the same program. The first run found one more, where the letter at the end of an argument was given as one that is not read; the contract of `letter` was made to say it.

## Differences from the origin

- The arguments are `String`, as `std::env::args` gives them, so there is none that is not UTF-8.
- A value stands between quotes in a message as it is; the origin writes it with the escapes of `{:?}`.

There is no other difference: for 150,000 command lines drawn at random, with the program asking now for the next argument, now for a value, the answer and the message are the same.

## What was left out

`values`, `raw_args` and `try_raw_args`, `bin_name`, `ValueExt::parse`, and options cut from Windows' own text.

## Tests

`gotgan test` builds `tests/driver.bmb` with the package and runs 129 cases: 29 written by hand and 100 drawn at random, whose expected output was computed by the origin (`tests/reference`, a Cargo project that is not part of the package).
