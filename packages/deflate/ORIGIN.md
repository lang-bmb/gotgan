# Origin of the `deflate` package

## Source

- Crate: `miniz_oxide` 0.9.1 (crates.io), "DEFLATE compression and decompression library rewritten in Rust based on miniz". Its decompression is the package [`inflate`](../inflate); this one stands for its compression.
- Repository: <https://github.com/Frommi/miniz_oxide/tree/master/miniz_oxide>, commit `4e582392df3a739d2b0dfd2c537dc33e8942be38`.
- The format: RFC 1951.
- Licence of the origin: `MIT OR Zlib OR Apache-2.0`. The licence texts are kept unchanged in `LICENSE-MIT-origin`, `LICENSE-ZLIB-origin` and `LICENSE-APACHE-origin`.

It is not a port line by line. The origin's `compress_to_vec` has eleven levels and chooses among kinds of blocks; the format leaves that choice free, and so the bytes differ. What is the same is what matters to a reader: the origin's decoder gives the data back.

## What there is

| Function | What it does |
| --- | --- |
| `deflate::compress(d)` | the data `d` as deflate data: one block with the fixed codes (RFC 1951 3.2.6) |
| `deflate::append(out, d)` | the same behind the bytes that `out` holds, for formats that wrap deflate data |

At each place the last place with the same hash of three bytes is tried, at most 32,768 back. If three bytes or more are the same, they become a copy of up to 258 bytes; otherwise the byte is written as it is. The same data always gives the same bytes.

## What is proved

- `compress` gives bytes that the specification of `inflate` reads as `d`: `inflate::deflated(r, d.len())` is `Done` with the output `d`. That is the specification `inflate::decompress_to_vec_with_limit` is proved to follow, so decompressing gives the data back for every `d` of up to 4,294,967,294 bytes.
- `reads_back` says so for a block at any byte, and `holds_on` that it stays so when more bytes are written behind it.
- Nothing is proved about how short the output is.

## What was left out

Blocks with their own codes (RFC 1951 3.2.7), blocks that are stored, searching more than one place, levels, zlib data and streams. A block with the fixed codes takes at most nine bits for a byte, so data that cannot be compressed grows by up to an eighth; `gzip_compress::compress` in the package [`gzip`](../gzip) then stores it instead.

## Size and time

Against `compress_to_vec` of the origin at level 1, on one machine, the best of seven runs of a program that reads its input and writes the result:

| Data | Bytes | This package | Origin, level 1 |
| --- | --- | --- | --- |
| source text | 4,660,961 | 1,570,362 bytes, 47 ms | 1,365,572 bytes, 46 ms |
| test data in hexadecimal | 3,872,919 | 1,836,179 bytes, 36 ms | 1,350,796 bytes, 34 ms |
| an executable | 510,552 | 282,772 bytes, 12 ms | 251,706 bytes, 10 ms |
| random bytes | 8,000,000 | 8,435,362 bytes, 273 ms | 8,007,406 bytes, 64 ms |
| zeros | 8,000,000 | 77,522 bytes, 40 ms | 36,573 bytes, 14 ms |

## Tests

`tests/reference.txt` holds 526 inputs and their output: every length of a copy, distances around every base, overlapping copies, and texts of few letters. `tests/reference/` is the Cargo program that made it. It builds the output in another way, bit by bit and with the symbols found by search, and has the origin decode each one.
