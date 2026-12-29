# Origin of the `inflate` package

## Source

- Crate: `miniz_oxide` 0.9.1 (crates.io), "DEFLATE compression and decompression library rewritten in Rust based on miniz". Only the decompression part.
- Repository: <https://github.com/Frommi/miniz_oxide/tree/master/miniz_oxide>, commit `4e582392df3a739d2b0dfd2c537dc33e8942be38` (from the crate's `.cargo_vcs_info.json`).
- Files read: `src/inflate/mod.rs`, `src/inflate/core.rs`, `src/inflate/output_buffer.rs`, `src/inflate/stream.rs`, `src/shared.rs`, with their tests, and the two formats: RFC 1950 and RFC 1951.
- Licence of the origin: `MIT OR Zlib OR Apache-2.0` (its `Cargo.toml`). This port uses it under the MIT licence. The origin's licence texts are kept unchanged in [`LICENSE-MIT-origin`](LICENSE-MIT-origin), [`LICENSE-ZLIB-origin`](LICENSE-ZLIB-origin) and [`LICENSE-APACHE-origin`](LICENSE-APACHE-origin). The port itself is under the repository's MIT licence.

## What was ported

The four functions that decode a whole input at once, and all they need. The names are the origin's.

| Origin (Rust) | Port (BMB) |
| --- | --- |
| `decompress_to_vec`, `decompress_to_vec_with_limit`, `decompress_to_vec_zlib`, `decompress_to_vec_zlib_with_limit` | the same, in `src/inflate.bmb` |
| `DecompressError { status, output }` | the same; the status is one of `Data` (the origin's `Failed`), `Short` (`FailedCannotMakeProgress`), `Limit` (`HasMoreOutput`) and `Checksum` (`Adler32Mismatch`) |
| the 64-bit bit buffer of `LocalVars` | `Bits`, in `src/inflate_bits.bmb` |
| `HuffmanTable` and `init_tree` | `Table` and `build`, in `src/inflate_huffman.bmb` |

## Contracts

`bmb verify` proves all of it with no `assume`, no `#[external_body]` and no unproved termination. The specification says what the two formats say, about positions of bits in the input. It does not mention a table, a buffer or a state:

- `low(inp, p, n)`: the number in the `n` bits from bit `p` on. `first`, `end`, `clen`, `sym`: the canonical code of RFC 1951 3.2.2 for given lengths, and the code at the head of a window of bits.
- `body`: literals, matches and the end code from a bit on, with two codes. `stored`, `dynamic`, `block`, `blocks`: the kinds of blocks and their sequence. `deflated` is a deflate stream, `zlibbed` a zlib stream with its header and its Adler-32 checksum.

What is proved with them:

- **The result is the one the format defines.** `Ok(v)` holds exactly the bytes that `deflated` (or `zlibbed`) gives, which is a function of the input: there is no other result.
- **An error comes exactly when there is no result**, with the right one of the four reasons, and with exactly the bytes that come before the failure. A stream that breaks two rules gives the reason of the first.
- **The tables are the code.** For every window of 15 bits, `find` gives the symbol and the length of the canonical code at its head, and says that there is none exactly when there is none. A set of lengths is refused exactly when it is not a complete code (or, as in the origin, a code with no length above 1).
- **No input makes it stop or run on**: every access is in bounds, no number overflows, and every loop ends.

The input must have at most 2^59 bytes (`small`), so that positions of bits fit in 64 bits.

**What is not proved:** that the specification is what the RFCs mean. It was written from their text, and the comparison with the origin below supports it.

## What was changed, and why

- **Codes longer than ten bits are found by arithmetic**, with the first code of each length and the symbols in the order of their codes, instead of a tree inside a shared array. The table for the first ten bits is as in the origin.
- **A fast loop that stops where it must.** Like the origin's `decompress_fast`, a loop (`quick`) decodes the codes that the first table gives, and leaves everything else (long codes, the end of a block, every kind of error) to the plain step (`one`). Both are proved to follow the same specification, so there is no input for which it matters which of them ran.
- **The checksum takes eight bytes at a time** with three multiplications, and reduces its two sums once for 5,552 bytes. The origin (the crate `adler2`) keeps four sums side by side.
- **A match is appended in blocks.** What stands from its first byte on is appended again while more than that is missing (`copy`), so a match that overlaps itself doubles with every step; a match of distance 1 is one `resize`. A stored block is one `extend_from_slice`.
- **The output is a `Vec` that grows.** The origin decodes into a buffer that it doubles and fills with zeros, so the output of an error is followed by zeros there. Here it ends where decoding ended.

## What was left out

- Decoding a stream in pieces (`inflate::stream`, `decompress` with `TINFL_FLAG_HAS_MORE_INPUT`), into a ring buffer, or into a slice.
- The flags that ignore the checksum or stop at a block boundary.
- Compression.

## Tests

The test suite is declared in `package.json` and run by `gotgan test` on `tests/driver.bmb`.

- `tests/cases.txt`: the origin's own tests that apply to the port, 37 cases, each under its name. Left out: `test_partial_continue` and `test_rewind_and_resume` (streams in pieces), the parts of `test_state` that reset a state, the chunks of `test_decompress_slice_iter_to_slice`, and the first half of `decompress_zlib` (a ring buffer).
- `tests/reference.txt`: 2,401 cases with the results of the origin crate, written by `tests/reference`: texts of seven kinds compressed at eleven levels with five strategies and with flushes, streams written bit by bit with random codes, and random bytes; many of them cut short, damaged, followed by more bytes, or decoded with a limit.

In the comparison there was no difference, and none in 110,000 further random cases (`more` of `tests/reference`) with inputs of up to 100,000 bytes, nor in 50,000 others after the fast loop was added, nor in 100,000 others after matches were appended in blocks. No test found a mistake in the package: they first ran when all of it was proved, and all of them passed.

## Proof cost

187 definitions, 2,500 obligations, 53.3 million units of solver resource. All 187 are proved with each of five solver seeds (`bmb stability`).

**How strong the contracts and the tests are** was measured on the first version of the package, before the fast loop and the faster checksum; the contracts of the four functions have not changed since. `bmb mutate` made 620 one-place changes of the functions. The proof refused 607. All 13 it accepted were read, and none changes a result: capacities of vectors (3), values that are never read (5), and bounds where both ways give the same value (5). Of the 607, 417 were refused because the solver did not decide them. 600 of the 607 do change a result. Of those 600, the origin's tests in `cases.txt` miss 261, and the 2,401 cases in `reference.txt` miss 28. Most of the 28 need a match more than 1,536 bytes back; the rest are exact bounds and rare shapes: a checksum that passes through 65521, a block whose code has one symbol, table sizes and a window size just past the allowed ones, and the kind of a rare error.

**Speed.** Time of `decompress_to_vec_zlib` over the origin's, on one x86-64 machine, neither built for a particular CPU:

| Input | First version | With the fast loop | Now |
| --- | ---: | ---: | ---: |
| 4 MiB of program text | 2.06 | 1.37 | 0.96 |
| 4 MiB of random letters (almost only literals) | 1.67 | 1.11 | 1.09 |
| 4 MiB of random bytes (stored blocks) | 6.06 | 1.89 | 1.10 |
| 16 MiB of long repeats (long matches) | 2.73 | about 1.8 to 2.1 | 0.52 |
| 4,096 streams of 200 bytes each | 2.87 | 1.16 | 0.91 |

The last step is the appending of whole blocks to the output, which `Vec` could not do before. On the long repeats the port is faster because it doubles the block it appends, while the origin copies a match that overlaps itself in small steps.
