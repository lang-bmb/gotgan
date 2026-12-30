# Origin of the `glob` package

## Source

- Crate: `glob` 0.3.3 (crates.io), "Support for matching file paths against Unix shell style patterns."
- Repository: <https://github.com/rust-lang/glob>, commit `952da299a3a98893805133ec852ab29877e64e98` (from the crate's `.cargo_vcs_info.json`).
- Files read: `src/lib.rs` (the code and its tests).
- Licence of the origin: `MIT OR Apache-2.0`. The two texts are kept unchanged in [`LICENSE-MIT-origin`](LICENSE-MIT-origin) and [`LICENSE-APACHE-origin`](LICENSE-APACHE-origin). The port itself is under the repository's MIT licence.

## What was ported

| Origin (Rust) | Port (BMB, `src/glob.bmb`) |
| --- | --- |
| `Pattern::new`, `PatternError` | `new`, `Error`: the place of the error, and which of the three rules is broken (`Why`) in place of a message |
| `Pattern::matches`, `matches_with` | `matches`, `matches_with` |
| `MatchOptions`, `MatchOptions::new` | `Options`, `options` |
| `Pattern::escape` | `escape`, and `escape_of` for characters |

## Contracts

- `new` gives the tokens of the pattern, one after another from its beginning to its end (`whole`), each what `token_at` says of the text at its place, or the first place that cannot be read and why (`broken`).
- `matches_with` answers what the tokens say of the name: `fits` tells token by token what is matched, with no word of how the program finds it.
- `escape` puts each `?`, `*`, `[` and `]` in brackets and keeps every other byte (`quoted`).
- A law is proved for whoever needs it: where case counts, the tokens of an escaped name match that name and nothing else (`only_itself`). It speaks of characters (`escape_of`, `tokens_of`, `matches_of`). That `escape` of a text gives the same characters as `escape_of` is not proved; the tests compare the texts.

**Proof cost** (the compiler of 2026-12-30, Z3 4.15.4): 38 definitions and 29 of the standard library, 408 obligations, total rlimit 5,148,242, the largest single query 466,533.

**Wrong versions.** Counted on 0.1.0, which held what is now `std::str::char_vec`: of the 324 one-place changes `bmb mutate` makes, 288 give a wrong answer or end the program on the tests below, and the proof refuses every one. 4 are proved and give the same answers: the room reserved at first, and a `[!` that ends the pattern, which is an error either way. The other 32 are refused by the proof while the tests do not see them; most are in functions the test program does not call (`escape_of`, `options`).

## What was changed, and why

- **No going back.** The origin tries a `*` against ever longer parts of the name and goes back when the rest does not match. It stops early when the name runs out, which keeps most patterns fast, but not those where a `*` may not take a `/` (see Speed). The port first holds the tokens after the last wildcard against the end of the name, and then works out for each token, from the last back, at which places of the name it and all after it match. The time is at most tokens times characters.
- **A set stays in the pattern.** A token names the place of its set; the origin copies the set out.

## What was left out

Everything that reads a file system (`glob`, `glob_with`, `Paths`), the functions that take a `Path`, `Pattern::as_str`, and the rule that `\` separates components on Windows.

## Speed

One match, in microseconds, least of seven runs. The first nine are under `options()`; in the last four a `*` does not match a `/`.

| What | Pattern | origin | this package | ratio |
| --- | --- | --- | --- | --- |
| first character differs | `target/*` | 0.006 | 0.021 | 3.86 |
| no wildcard | `README.md` | 0.020 | 0.037 | 1.89 |
| one * | `*.rs` | 0.092 | 0.101 | 1.09 |
| one *, no match | `*.rs` | 0.112 | 0.029 | 0.26 |
| ** and * | `**/tests/*.txt` | 0.103 | 0.329 | 3.19 |
| a set | `v[0-9].[0-9]*` | 0.039 | 0.074 | 1.91 |
| 2 * and no match but at the end, name of 30 | `a*a*c*b` | 0.176 | 0.256 | 1.46 |
| 5 * and no match but at the end, name of 30 | `a*a*a*a*a*c*b` | 0.175 | 0.396 | 2.26 |
| 5 * and no match but at the end, name of 120 | `a*a*a*a*a*c*b` | 0.623 | 1.478 | 2.37 |
| 2 * that stop at a /, name of 30 | `a*a*b` | 2.640 | 0.151 | 0.06 |
| 3 * that stop at a /, name of 30 | `a*a*a*b` | 26 | 0.198 | 0.01 |
| 4 * that stop at a /, name of 30 | `a*a*a*a*b` | 185 | 0.246 | < 0.01 |
| 5 * that stop at a /, name of 30 | `a*a*a*a*a*b` | 998 | 0.310 | < 0.01 |

The port turns the name into characters before it looks at the pattern, which is most of the time of a match that fails at once.

## Tests

`gotgan test` builds `tests/driver.bmb` with the package and runs the 446 cases of `tests/reference.txt`: a pattern and names, and for each name the options (all eight ways to set them) under which it matches. 46 patterns are those of the origin's own tests; 400 are made at random. The expected output was computed by the origin crate (`tests/reference/`, a Cargo program depending on `glob = "=0.3.3"`).
