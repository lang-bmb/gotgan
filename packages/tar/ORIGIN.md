# Origin of the `tar` package

## Source

- Crate: `tar` 0.4.47 (crates.io), "A Rust implementation of a TAR file reader and writer."
- Repository: <https://github.com/composefs/tar-rs>, commit `345f692523563e3c57f204b936aa97c75320b610` (from the crate's `.cargo_vcs_info.json`).
- Files read: `src/archive.rs` (the order of the members), `src/header.rs` (numbers and names), `src/pax.rs`, `src/entry.rs` and `src/entry_type.rs`.
- Licence of the origin: `MIT OR Apache-2.0`. Its texts are kept unchanged in [`LICENSE-MIT-origin`](LICENSE-MIT-origin) and [`LICENSE-APACHE-origin`](LICENSE-APACHE-origin). The port itself is under the repository's MIT licence.

## What was ported

| Origin (Rust) | Port (BMB, `src/tar.bmb`) |
| --- | --- |
| `Archive::entries` and its iterator | `entry(s, at)`: the member at a position of an archive in memory; the member's `next` is the position of the one after it |
| `Entry::path_bytes` | `path` |
| `Entry::link_name_bytes` | `link_name` |
| `EntryType::as_byte`, `Entry::size`, `raw_header_position`, `raw_file_position` | the fields `kind`, `start`, `end` and `at` of `Entry` |
| the check on the components of a name in `Entry::unpack_in` | `is_inside` |

## Contracts

- `entry` gives exactly what `walk` says, a specification of the format: a header's checksum (summed over unsigned bytes or, as some old programs did, signed ones), its size in octal or binary, the GNU headers `L` and `K` and the pax header `x` that speak of the member after them, and which of eight errors ends the reading. Its data and its names are inside the archive, and `next` is after `at`, so reading goes on to an end.
- `path` and `link_name` give the long name when there is one, and otherwise the header's, after the prefix of the ustar form.
- `is_inside` is true exactly when the name is not empty, does not begin with `/`, holds no byte 0 and has no component `..`.

**What `is_inside` does not say.** It speaks of the text of a name. A symbolic link that an earlier member made can still lead out of the directory; who writes files must look at that too, as the origin does when it unpacks.

**Proof cost** (the compiler of 2026-12-29, Z3 4.15.4): 32 definitions, 430 obligations, total rlimit 2,788,453, the largest single query 67,549. The largest definition is `entry` with 564,841.

**Wrong versions.** Of the 530 one-place changes `bmb mutate` makes, 465 give a wrong answer or end the program on the tests below, and the proof refuses every one. 2 are proved and mean the same: a test against a length that cannot be, and a loop that goes round once more for nothing. The proof refuses the other 63, which the tests do not tell apart: a third are in the binary form of a size, of which the tests hold only small ones and ones past the end.

## Writing (`src/tar_write.bmb`)

`archive(items)` gives the archive of files and directories in the ustar form, as the origin's `Builder` does with `Header::new_ustar`: mode 644 or 755, and 0 for the owner and the time, so that the same items always give the same bytes.

- **What is written is read back.** The contract is `reads_from`: the specification of the reading side, `walk`, gives the items in their order, with their names, kinds and data, and then the end. It holds for every list of items whose names have 1 to 100 bytes and no 0, and whose files are under 8 GiB; for any other list, and only then, the result is `None`.
- **Every byte is determined.** `formed` says the rest: the zeros behind the data of each item, and the two blocks of 0 at the end. Reading does not look at these bytes, so `reads_from` alone would leave them open.
- `tests/write.txt` holds 182 lists and the archive the origin writes of each (`tests/reference/src/bin/write.rs`). The bytes are the same.
- Proof cost: 43 definitions, 466 obligations, total rlimit 6,822,230, the largest single query 401,841.

## What was changed, and why

- **The archive is in memory.** The origin reads a stream, so it gives a member whose data is cut off and fails later, when the data is read or passed over. Here that member is the error `Truncated` at once.
- **White space around a number** is ASCII white space. The origin also takes away the rest of Unicode's.
- **An absolute name is not inside.** The origin drops the `/` it begins with and unpacks it below the directory.

## What was left out

Writing long names (over 100 bytes), links, times, owners and permissions; unpacking to files, sparse files (the kind `S`, the error `Sparse`), and reading the fields for times, owners and permissions. A global pax header (`g`) is given as a member, as in the origin.

## Speed

Reading every member of an archive that is in memory, with its name, in microseconds for one member, least of nine runs.

| Archive | origin | this package | ratio |
| --- | --- | --- | --- |
| 1,000 members, short names | 0.446 | 0.358 | 0.8 |
| 100 members, short names, 64 KiB each | 3.053 | 0.352 | 0.12 |
| 1,000 members, GNU long names | 0.829 | 0.81 | 0.98 |
| 1,000 members, pax long names | 1.921 | 1.074 | 0.56 |

The origin reads a stream and copies the data it passes over, which is what the members of 64 KiB show; this package only computes where the next header is.

## Tests

`gotgan test` builds `tests/driver.bmb` with the package and runs the 790 cases of `tests/reference.txt`. A case is an archive, its zeros counted instead of written, and what is read in it: every member with its kind, its data's place, its two names and whether the name stays inside, then the end or the error. They are an archive of the origin's own builder; archives cut at the ends of their parts; 19 names in three forms, with and without a prefix; 22 sizes and 54 checksums; the four headers that speak of the next member alone and in every pair, in three forms; 30 texts of pax records; and 400 archives made at random with a few bytes changed. The expected output was computed by the origin crate (`tests/reference/`, a Cargo program depending on `tar = "=0.4.47"`), but for whether a name stays inside, which the program finds from the components of Rust's `Path`.
