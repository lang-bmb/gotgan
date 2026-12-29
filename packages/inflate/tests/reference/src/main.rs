//! Writes `tests/reference.txt` (gotgan's case format, as `tests/cases.txt`)
//! with the expected results computed by the origin crate `miniz_oxide` 0.9.1:
//! texts of several kinds compressed at several levels and with every strategy,
//! streams written bit by bit with random codes, and all of these cut short,
//! damaged or decoded with a limit.
//!
//!     cargo run --release --manifest-path tests/reference/Cargo.toml > tests/reference.txt
//!
//! With `cases` as the argument it writes the expected results of the inputs of
//! the origin's own tests, and with `more SEED COUNT` COUNT lines of random
//! cases (`OP LIMIT HEX|RESULT`) for a longer comparison.

use miniz_oxide::deflate::core::{
    compress, create_comp_flags_from_zip_params, CompressorOxide, TDEFLFlush, TDEFLStatus,
};
use miniz_oxide::inflate::core::{decompress, inflate_flags as f, DecompressorOxide};
use miniz_oxide::inflate::{
    decompress_to_vec_with_limit, decompress_to_vec_zlib_with_limit, TINFLStatus,
};

/// SplitMix64.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

/// The result as the driver writes it. The output before a failure is the part
/// the origin's decoder says it has written.
fn result(zlib: bool, data: &[u8], limit: Option<usize>) -> String {
    let max = limit.unwrap_or(usize::MAX);
    let r = if zlib {
        decompress_to_vec_zlib_with_limit(data, max)
    } else {
        decompress_to_vec_with_limit(data, max)
    };
    match r {
        Ok(v) => format!("ok {}", bytes(&v)),
        Err(e) => {
            let name = match e.status {
                TINFLStatus::Failed => "data",
                TINFLStatus::FailedCannotMakeProgress => "short",
                TINFLStatus::HasMoreOutput => "limit",
                TINFLStatus::Adler32Mismatch => "checksum",
                other => panic!("status {other:?}"),
            };
            let mut out = vec![0u8; limit.unwrap_or(1 << 22).min(1 << 22)];
            let mut flags = f::TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF;
            if zlib {
                flags |= f::TINFL_FLAG_PARSE_ZLIB_HEADER | f::TINFL_FLAG_COMPUTE_ADLER32;
            }
            let (status, _, n) =
                decompress(&mut DecompressorOxide::new(), data, &mut out, 0, flags);
            assert_eq!(status, e.status);
            assert_eq!(out[..n], e.output[..n]);
            format!("{name} {}", bytes(&out[..n]))
        }
    }
}

fn bytes(v: &[u8]) -> String {
    if v.len() <= 64 {
        format!("{} {}", v.len(), hex(v))
    } else {
        let h = v
            .iter()
            .fold(0u64, |h, &b| (h * 257 + b as u64 + 1) % 4294967291);
        format!("{} {h}", v.len())
    }
}

fn hex(v: &[u8]) -> String {
    v.iter().map(|b| format!("{b:02x}")).collect()
}

fn escape(v: &[u8]) -> String {
    v.iter()
        .map(|&b| {
            if b.is_ascii_alphanumeric() {
                (b as char).to_string()
            } else {
                format!("\\x{b:02x}")
            }
        })
        .collect()
}

struct Case {
    zlib: bool,
    limit: Option<usize>,
    data: Vec<u8>,
}

impl Case {
    fn args(&self) -> String {
        let op = if self.zlib { "zlib" } else { "raw" };
        match self.limit {
            Some(n) => format!("{op} {n}"),
            None => op.to_string(),
        }
    }

    fn line(&self) -> String {
        let r = result(self.zlib, &self.data, self.limit);
        format!("{}|{}|{}", self.args(), escape(&self.data), r)
    }
}

/// A text of one of several kinds with about n bytes.
fn text(r: &mut Rng, n: usize) -> Vec<u8> {
    const WORDS: [&str; 16] = [
        "the ",
        "bit ",
        "code ",
        "length ",
        "of ",
        "a ",
        "block ",
        "and ",
        "table ",
        "distance ",
        "is ",
        "input",
        "output",
        ", ",
        ".\n",
        "0123456789",
    ];
    let mut v = Vec::new();
    let kind = r.below(7);
    let few = 1 + r.below(20);
    while v.len() < n {
        match kind {
            0 => v.extend_from_slice(WORDS[r.below(16)].as_bytes()),
            1 => v.push(r.next() as u8),
            2 => v.push(b'a' + r.below(few) as u8),
            3 => {
                let b = r.next() as u8;
                let k = 1 + r.below(600);
                v.resize(v.len() + k, b);
            }
            4 => v.push((v.len() / 7) as u8 ^ (v.len() >> 5) as u8),
            5 => {
                let lead = r.below(8);
                v.push((r.next() as u8) >> lead);
            }
            _ => {
                if v.is_empty() || r.below(3) == 0 {
                    let k = 1 + r.below(12);
                    v.extend((0..k).map(|_| r.next() as u8));
                } else {
                    let d = 1 + r.below(v.len());
                    let k = 3 + r.below(300);
                    for _ in 0..k {
                        v.push(v[v.len() - d]);
                    }
                }
            }
        }
    }
    v
}

/// The origin's compressor, at a level and with a strategy, with a flush now and then.
fn squeeze(r: &mut Rng, t: &[u8], zlib: bool) -> Vec<u8> {
    let level = r.below(11) as i32;
    let strategy = if r.below(2) == 0 {
        0
    } else {
        r.below(5) as i32
    };
    let bits = if zlib { 15 } else { -15 };
    let mut c = CompressorOxide::new(create_comp_flags_from_zip_params(level, bits, strategy));
    let mut out = vec![0u8; t.len() * 2 + 4096];
    let (mut i, mut o) = (0, 0);
    let parts = if r.below(4) == 0 { 1 + r.below(4) } else { 0 };
    for _ in 0..parts {
        let k = r.below(t.len() - i + 1);
        let flush = [TDEFLFlush::Sync, TDEFLFlush::Full, TDEFLFlush::None][r.below(3)];
        let (s, a, b) = compress(&mut c, &t[i..i + k], &mut out[o..], flush);
        assert_eq!(s, TDEFLStatus::Okay);
        i += a;
        o += b;
    }
    let (s, _, b) = compress(&mut c, &t[i..], &mut out[o..], TDEFLFlush::Finish);
    assert_eq!(s, TDEFLStatus::Done);
    out.truncate(o + b);
    out
}

/// Writes bits, the lowest first.
#[derive(Default)]
struct Bits {
    out: Vec<u8>,
    used: u32,
}

impl Bits {
    fn put(&mut self, x: u32, n: u32) {
        for i in 0..n {
            if self.used % 8 == 0 {
                self.out.push(0);
            }
            *self.out.last_mut().unwrap() |= ((x >> i & 1) as u8) << (self.used % 8);
            self.used += 1;
        }
    }

    /// A code, the highest bit first.
    fn code(&mut self, c: (u32, u32)) {
        for i in (0..c.1).rev() {
            self.put(c.0 >> i & 1, 1);
        }
    }
}

/// The lengths of a random complete code for k of n symbols, none longer than max.
fn random_lengths(r: &mut Rng, n: usize, k: usize, max: u8) -> Vec<u8> {
    let mut leaves: Vec<u8> = vec![0];
    let deep = r.below(3) == 0;
    while leaves.len() < k {
        let i = if deep {
            leaves.len() - 1
        } else {
            r.below(leaves.len())
        };
        let i = if leaves[i] < max {
            i
        } else {
            leaves.iter().position(|&l| l < max).unwrap()
        };
        let l = leaves[i] + 1;
        leaves[i] = l;
        leaves.push(l);
    }
    if k == 1 {
        leaves[0] = 1;
    }
    let mut v = vec![0; n];
    for l in leaves {
        loop {
            let s = r.below(n);
            if v[s] == 0 {
                v[s] = l;
                break;
            }
        }
    }
    v
}

/// The codes of RFC 1951 3.2.2 for the lengths.
fn codes(l: &[u8]) -> Vec<(u32, u32)> {
    let mut next = [0u32; 17];
    for n in 1..17 {
        let c = if n == 1 {
            0
        } else {
            l.iter().filter(|&&x| x as usize == n - 1).count() as u32
        };
        next[n] = (next[n - 1] + c) << 1;
    }
    l.iter()
        .map(|&n| {
            if n == 0 {
                (0, 0)
            } else {
                next[n as usize] += 1;
                (next[n as usize] - 1, n as u32)
            }
        })
        .collect()
}

const ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

fn extra_of_length(s: usize) -> u32 {
    if s < 265 || s >= 285 {
        0
    } else {
        (s as u32 - 261) / 4
    }
}

fn extra_of_distance(s: usize) -> u32 {
    if s < 4 || s >= 30 {
        0
    } else {
        s as u32 / 2 - 1
    }
}

/// Literals and matches with the given codes, and the end code when it has one.
fn body(r: &mut Rng, b: &mut Bits, lit: &[(u32, u32)], dist: &[(u32, u32)], n: usize) {
    let known: Vec<usize> = (0..lit.len()).filter(|&s| lit[s].1 > 0).collect();
    let plain: Vec<usize> = known.iter().copied().filter(|&s| s < 256).collect();
    let far: Vec<usize> = (0..dist.len()).filter(|&s| dist[s].1 > 0).collect();
    for i in 0..n {
        let s = if i < 4 && !plain.is_empty() {
            plain[r.below(plain.len())]
        } else {
            known[r.below(known.len())]
        };
        if s == 256 {
            continue;
        }
        b.code(lit[s]);
        if s > 256 && !far.is_empty() {
            b.put(r.next() as u32, extra_of_length(s));
            let near = far[r.below(far.len()).min(r.below(far.len()))];
            b.code(dist[near]);
            let e = extra_of_distance(near);
            b.put(if r.below(2) == 0 { 0 } else { r.next() as u32 }, e);
        }
    }
    if lit.len() > 256 {
        b.code(lit[256]);
    }
}

/// A stream of blocks of every kind, most of them right.
fn written(r: &mut Rng) -> Vec<u8> {
    let mut b = Bits::default();
    let blocks = 1 + r.below(3);
    for i in 0..blocks {
        b.put((i + 1 == blocks) as u32, 1);
        let kind = [0, 1, 2, 2, 2, 2, 2, 2][r.below(8)];
        b.put(kind, 2);
        let n = r.below(60);
        if kind == 0 {
            b.used += (8 - b.used % 8) % 8;
            let k = r.below(80) as u32;
            b.put(k, 16);
            b.put(k ^ if r.below(20) == 0 { 0xfffe } else { 0xffff }, 16);
            for _ in 0..k {
                b.put(r.next() as u32 & 255, 8);
            }
        } else if kind == 1 {
            let l: Vec<u8> = (0..288)
                .map(|s| {
                    if s < 144 {
                        8
                    } else if s < 256 {
                        9
                    } else if s < 280 {
                        7
                    } else {
                        8
                    }
                })
                .collect();
            let top = if r.below(4) == 0 { 288 } else { 286 };
            let far = if r.below(8) == 0 { 32 } else { 1 + r.below(30) };
            body(r, &mut b, &codes(&l)[..top], &codes(&[5; 32])[..far], n);
        } else {
            let nl = 257 + r.below(30);
            let nd = 1 + r.below(30);
            let k = 2 + if r.below(2) == 0 {
                r.below(12)
            } else {
                r.below(nl - 1)
            };
            let mut lit = random_lengths(r, nl, k, 15);
            if lit[256] == 0 {
                let s = lit.iter().position(|&x| x > 0).unwrap();
                lit.swap(s, 256);
            }
            let kd = 1 + r.below(nd);
            let dist = random_lengths(r, nd, kd, 15);
            let mut all = lit.clone();
            all.extend(&dist);
            if r.below(16) == 0 {
                let i = r.below(all.len());
                all[i] = r.below(16) as u8;
            }
            describe(r, &mut b, &all, nl, nd);
            body(r, &mut b, &codes(&lit), &codes(&dist), n);
        }
    }
    b.out
}

/// The head of a block with its own codes: the lengths, with repeats at random.
fn describe(r: &mut Rng, b: &mut Bits, all: &[u8], nl: usize, nd: usize) {
    let mut runs: Vec<(usize, u32, u32)> = Vec::new();
    let mut i = 0;
    while i < all.len() {
        let same = all[i..].iter().take_while(|&&x| x == all[i]).count();
        if all[i] == 0 && same >= 11 && r.below(8) > 0 {
            let k = 11 + r.below(same.min(138) - 10);
            runs.push((18, k as u32 - 11, 7));
            i += k;
        } else if all[i] == 0 && same >= 3 && r.below(8) > 0 {
            let k = 3 + r.below(same.min(10) - 2);
            runs.push((17, k as u32 - 3, 3));
            i += k;
        } else if i > 0 && all[i] == all[i - 1] && same >= 3 && r.below(8) > 0 {
            let k = 3 + r.below(same.min(6) - 2);
            runs.push((16, k as u32 - 3, 2));
            i += k;
        } else {
            runs.push((all[i] as usize, 0, 0));
            i += 1;
        }
    }
    if r.below(24) == 0 {
        let s = 16 + r.below(3);
        let k = r.below(runs.len() + 1);
        runs.insert(k, (s, r.next() as u32 & 3, [2, 3, 7][s - 16]));
    }
    let mut need = [false; 19];
    runs.iter().for_each(|x| need[x.0] = true);
    let used = need.iter().filter(|&&x| x).count().max(2);
    let shape = random_lengths(r, used, used, 7);
    let mut meta = [0u8; 19];
    let mut next = 0;
    for s in (0..19).filter(|&s| need[s]) {
        meta[s] = shape[next];
        next += 1;
    }
    if next < used {
        let s = (0..19).find(|&s| !need[s]).unwrap();
        meta[s] = shape[next];
    }
    let last = ORDER.iter().rposition(|&s| meta[s] > 0).unwrap() + 1;
    let h = last.max(4);
    let h = h + r.below(19 - h + 1);
    b.put(nl as u32 - 257, 5);
    b.put(nd as u32 - 1, 5);
    b.put(h as u32 - 4, 4);
    for &s in &ORDER[..h] {
        b.put(meta[s] as u32, 3);
    }
    let c = codes(&meta);
    for (s, x, n) in runs {
        b.code(c[s]);
        b.put(x, n);
    }
}

fn adler(v: &[u8]) -> u32 {
    let (a, b) = v.iter().fold((1u32, 0u32), |(a, b), &x| {
        let a = (a + x as u32) % 65521;
        (a, (b + a) % 65521)
    });
    b << 16 | a
}

/// One random case.
fn random(r: &mut Rng, size: usize) -> Case {
    let mut zlib = r.below(3) == 0;
    let mut data = match r.below(8) {
        0..=3 => {
            let n = r.below(size);
            let t = text(r, n);
            squeeze(r, &t, zlib)
        }
        4..=6 => {
            let d = written(r);
            match decompress_to_vec_with_limit(&d, 1 << 22) {
                Ok(v) if zlib => {
                    let cm: u32 = 8 + 16 * r.below(8) as u32;
                    let fl = 64 * r.below(4) as u32;
                    let fl = fl + (31 - (cm * 256 + fl) % 31) % 31;
                    let mut z = vec![cm as u8, fl as u8];
                    z.extend(d);
                    z.extend(adler(&v).to_be_bytes());
                    z
                }
                _ => {
                    zlib = false;
                    d
                }
            }
        }
        _ => (0..r.below(60)).map(|_| r.next() as u8).collect(),
    };
    match r.below(6) {
        0 if !data.is_empty() => {
            let i = r.below(data.len());
            data[i] ^= 1 << r.below(8);
        }
        1 => {
            let k = r.below(data.len() + 1);
            data.truncate(k);
        }
        2 => {
            for _ in 0..1 + r.below(5) {
                data.push(r.next() as u8);
            }
        }
        _ => {}
    }
    let whole = if zlib {
        decompress_to_vec_zlib_with_limit(&data, 1 << 22)
    } else {
        decompress_to_vec_with_limit(&data, 1 << 22)
    };
    let limit = match (whole, r.below(4)) {
        (Ok(v), 0) => Some(
            [
                v.len(),
                v.len().saturating_sub(1),
                v.len() + 1,
                r.below(v.len() + 1),
            ][r.below(4)],
        ),
        (Err(e), _) if e.status == TINFLStatus::HasMoreOutput => Some(r.below(5000)),
        _ => None,
    };
    Case { zlib, limit, data }
}

fn origin_cases() {
    let hello: [u8; 20] = [
        120, 156, 243, 72, 205, 201, 201, 215, 81, 168, 202, 201, 76, 82, 4, 0, 27, 101, 4, 19,
    ];
    let show = |name: &str, zlib, limit, data: &[u8]| {
        println!("# {name}");
        println!(
            "{}",
            Case {
                zlib,
                limit,
                data: data.to_vec()
            }
            .line()
        );
    };
    show(
        "core.rs decompress_zlib, mod.rs decompress_vec, stream.rs test_state",
        true,
        None,
        &hello,
    );
    show(
        "mod.rs decompress_vec_with_high_limit",
        true,
        Some(100_000),
        &hello,
    );
    show(
        "mod.rs fail_to_decompress_with_limit",
        true,
        Some(8),
        &hello,
    );
    show(
        "mod.rs test_decompress_slice_iter_to_slice, the first slice",
        true,
        Some(12),
        &hello,
    );
    show(
        "mod.rs test_decompress_slice_iter_to_slice, the last slice",
        true,
        Some(3),
        &hello,
    );
    show(
        "core.rs empty_output_buffer_non_wrapping",
        true,
        Some(0),
        &hello,
    );
    let mut raw = vec![1, 12, 0, 243, 255];
    raw.extend(b"Hello, zlib!");
    show("core.rs raw_block", false, None, &raw);
    let wrapping = [
        0x73, 0x49, 0x4d, 0xcb, 0x49, 0x2c, 0x49, 0x55, 0x00, 0x11, 0x00,
    ];
    show(
        "core.rs empty_output_buffer_wrapping",
        false,
        Some(0),
        &wrapping,
    );
    let bogus: [(&[u8], bool); 14] = [
        (&[0x77, 0x85], true),
        (&[0x88, 0x98], true),
        (&[0x78, 0x98], true),
        (
            b"M\xff\xffM*\xad\xad\xad\xad\xad\xad\xad\xcd\xcd\xcdM",
            false,
        ),
        (b"\xdd\xff\xff*M\x94ffffffffff", false),
        (&[0, 0, 0, 0, 0], false),
        (&[3, 0], false),
        (&[6], false),
        (&[1, 1, 0, 0xfe, 0xff, 0], false),
        (&[4, 0, 0xfe, 0xff], false),
        (&[4, 0, 0x24, 0x49, 0], false),
        (
            &[
                4, 0x80, 0x49, 0x92, 0x24, 0x49, 0x92, 0x24, 0x71, 0xff, 0xff, 0x93, 0x11, 0,
            ],
            false,
        ),
        (&[2, 0x7e, 0xff, 0xff], false),
        (
            &[0x0c, 0xc0, 0x81, 0, 0, 0, 0, 0, 0x90, 0xff, 0x6b, 0x4, 0],
            false,
        ),
    ];
    for (data, zlib) in bogus {
        show("core.rs bogus_input", zlib, None, data);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() == 2 && args[1] == "cases" {
        return origin_cases();
    }
    if args.len() == 4 && args[1] == "more" {
        let mut r = Rng(args[2].parse().unwrap());
        for _ in 0..args[3].parse().unwrap() {
            let c = random(&mut r, 100_000);
            println!(
                "{} {} {}|{}",
                if c.zlib { "zlib" } else { "raw" },
                c.limit.unwrap_or(usize::MAX),
                hex(&c.data),
                result(c.zlib, &c.data, c.limit)
            );
        }
        return;
    }
    println!("# Expected results computed by the origin crate, miniz_oxide 0.9.1.");
    println!("# Generated by tests/reference. Same format as cases.txt.");
    let mut r = Rng(20261226);
    println!("# A match of the largest distance, and matches of the largest length.");
    let mut far: Vec<u8> = (0..16).map(|_| r.next() as u8).collect();
    far.resize(32768, 0);
    far.extend_from_within(..16);
    println!(
        "{}",
        Case {
            zlib: true,
            limit: None,
            data: miniz_oxide::deflate::compress_to_vec_zlib(&far, 9)
        }
        .line()
    );
    println!("# Random cases.");
    let mut n = 0;
    while n < 2400 {
        let c = random(&mut r, 1500);
        if c.data.len() <= 300 {
            println!("{}", c.line());
            n += 1;
        }
    }
}
