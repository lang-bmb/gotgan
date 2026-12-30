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
| `deflate::compress(d)` | the data `d` as deflate data: one block with codes made for it (RFC 1951 3.2.7), or with the fixed codes (3.2.6) where those are no longer |
| `deflate::append(out, d)` | the same behind the bytes that `out` holds, for formats that wrap deflate data. It gives the block it wrote, which the lemmas below take |

At each place the last place with the same hash of three bytes is tried, at most 32,768 back. If three bytes or more are the same, they become a copy of up to 258 bytes; otherwise the byte is written as it is. The same data always gives the same bytes.

The lengths of the codes come from Huffman's tree over how often each symbol comes. Where the tree is deeper than the format allows (15 bits, or 7 for the code that the lengths are written in), leaves are moved up and others down until the codes fit, as the origin does.

## What is proved

- `compress` gives bytes that the specification of `inflate` reads as `d`: `inflate::deflated(r, d.len())` is `Done` with the output `d`. That is the specification `inflate::decompress_to_vec_with_limit` is proved to follow, so decompressing gives the data back for every `d` of up to 4,294,967,294 bytes.
- `reads_back` says so for a block at any byte, and `holds_on` that it stays so when more bytes are written behind it.
- A code of any lengths that leave room for it is read back: `deflate_codes::read` says that where the code of a symbol stands, the decoder's specification reads that symbol, whatever comes behind it. The proofs of the steps and of the head rest on it, and so hold for the fixed codes and for all others.
- Nothing is proved about how short the output is, or that the tree is the best one. The unit `deflate_tree` only proves that it stays in its arrays; whether its lengths make a code, and whether every symbol that comes has one, is checked when the program runs, and the fixed codes are used if not. They were always a code in the tests. For the same reason `deflate_tree::depths`, how many leaves are at each depth, and `deflate_plan::shorter`, whether the codes made for the data take fewer bits than the fixed ones, have no contract about what they answer: they choose, and every choice is read back.

## What was left out

Blocks that are stored, more than one block, the repeating symbols for the lengths in the head (RFC 1951 3.2.7, symbols 16 to 18), searching more than one place, levels, zlib data and streams. Data that cannot be compressed grows by less than a thousandth; `gzip_compress::compress` in the package [`gzip`](../gzip) then stores it instead.

## Size and time

Against `compress_to_vec` of the origin at level 1, on one machine, the best of seven runs of a program that reads its input and writes the result:

| Data | Bytes | This package | Origin, level 1 |
| --- | --- | --- | --- |
| source text | 4,660,961 | 1,317,993 bytes, 43 ms | 1,365,572 bytes, 41 ms |
| test data in hexadecimal | 3,872,919 | 1,382,094 bytes, 39 ms | 1,350,796 bytes, 41 ms |
| an executable | 510,552 | 251,620 bytes, 9 ms | 251,706 bytes, 7 ms |
| random bytes | 8,000,000 | 8,005,048 bytes, 152 ms | 8,007,406 bytes, 77 ms |
| zeros | 8,000,000 | 34,933 bytes, 26 ms | 36,573 bytes, 20 ms |

Files of less than a thousand bytes come out about 4% larger than the origin's, because the lengths in the head are written one by one.
## Tests

`tests/reference.txt` holds 542 inputs and their output: every length of a copy, distances around every base, overlapping copies, texts of few letters, and letters that come as often as the numbers of Fibonacci say, whose tree is deeper than 15 bits. 123 of the outputs have codes of their own. `tests/reference/` is the Cargo program that made it. It builds the output in another way, bit by bit, with the symbols found by search, the tree as lists that are joined and each code counted out from the lengths, and has the origin decode each one.
