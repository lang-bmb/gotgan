# Origin of the `gzip` package

## Source

- Crate: `flate2` 1.2.0 (crates.io), its reading of gzip data.
- Repository: <https://github.com/rust-lang/flate2-rs>, commit `276a1738d93312383925dcd51b61f09aa1e15c94` (from the crate's `.cargo_vcs_info.json`).
- Files read: `src/gz/mod.rs` (the header) and `src/gz/bufread.rs` (the order of the parts, the checksum, several members).
- Licence of the origin: `MIT OR Apache-2.0`. Its texts are kept unchanged in [`LICENSE-MIT-origin`](LICENSE-MIT-origin) and [`LICENSE-APACHE-origin`](LICENSE-APACHE-origin). The port itself is under the repository's MIT licence.

The compressed data itself is read by the package [`inflate`](../inflate), as the origin leaves it to `miniz_oxide`.

## What was ported

| Origin (Rust) | Port (BMB, `src/gzip.bmb`) |
| --- | --- |
| `bufread::GzDecoder` | `member(s, a, max)`: the member at a position of data in memory; `next` is the position after it |
| `bufread::MultiGzDecoder` | `member` called again at `next`, up to the end of the data (as `tests/driver.bmb` does) |
| `GzHeaderParser::parse` | `header` |

## Contracts

- `member` gives a member exactly when `is_member` holds: the header is right, the compressed data that begins after it gives this output by the specification in `inflate`, and the CRC-32 and the length after it are those of the output. The specification follows RFC 1952.
- An error says which of these does not hold (`is_failed`), with the output so far.
- `header` gives where the compressed data begins: after ten bytes, the extra field, the name, the comment and the header's own checksum, each when its flag is set.

**Proof cost** (the compiler of 2026-12-29, Z3 4.15.4): 7 definitions, 115 obligations, total rlimit 5,386,856, the largest single query 500,748. The largest definition is `skip_fields` with 4,096,117. The proofs of `inflate` are used, not repeated.

## What was changed, and why

- **The data is in memory, and the most bytes of output are given.** The origin reads a stream. Data that would give more is the error `Body(Limit)`.
- **The name of an error.** Compressed data with a match that reaches before the beginning of the output is the error `Body` here. The origin's decoder for streams gives 0 for such bytes and then finds that the checksum is wrong; its decoder for whole inputs refuses the data, as here.

## Comparison with the origin

`tests/reference.txt` holds 766 inputs and what the origin reads in them: every value of the flags, long and empty fields, each byte of a member changed in three ways, each cut of it, ten levels of compression, several members and bytes after them. The program that writes it is `tests/reference`. The package gives the same answer on all of them.

## What was left out

Writing, the fields of the header (name, comment, time, system), and reading from a stream.
