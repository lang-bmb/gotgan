//! Writes `reference.txt`: gzip data, and what the origin reads in it, in gotgan's format
//! `ARGS|STDIN|STDOUT`. The data is written as pieces with a space between them, each the bytes in
//! hexadecimal, `zN` for N bytes of 0 or `yN` for N letters y. What is read is one line for each
//! member: the position after it and its output in hexadecimal. After them comes `end` or the error.
//! Compressed data that the origin's decoder for whole inputs refuses is the error `Body`, also when
//! its decoder for streams reads on and finds the wrong checksum.
use flate2::{bufread::GzDecoder, Compression, GzBuilder};
use miniz_oxide::inflate::TINFLStatus;
use std::collections::BTreeSet;
use std::io::{ErrorKind, Read, Write};

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn run_of(a: &[u8], i: usize) -> usize {
    if a[i] != 0 && a[i] != b'y' {
        return 0;
    }
    a[i..].iter().take_while(|&&b| b == a[i]).count()
}

fn pack(a: &[u8]) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < a.len() {
        let n = run_of(a, i);
        if n >= 4 {
            out.push(format!("{}{n}", if a[i] == 0 { 'z' } else { 'y' }));
            i += n;
        } else {
            let mut j = i + 1;
            while j < a.len() && run_of(a, j) < 4 {
                j += 1;
            }
            out.push(hex(&a[i..j]));
            i = j;
        }
    }
    out.join(" ")
}

fn why(e: &std::io::Error) -> &'static str {
    let t = e.to_string();
    if e.kind() == ErrorKind::UnexpectedEof {
        return "Short";
    }
    for (part, name) in [
        ("invalid gzip header", "Header"),
        ("field too long", "Long"),
        ("matching checksum", "Checksum"),
        ("corrupt deflate stream", "Body"),
    ] {
        if t.contains(part) {
            return name;
        }
    }
    panic!("{e:?}")
}

fn read(a: &[u8]) -> String {
    let mut out = String::new();
    let mut rest = a;
    loop {
        let mut d = GzDecoder::new(rest);
        let body = *d.get_ref();
        let mut data = Vec::new();
        if let Err(e) = d.read_to_end(&mut data) {
            let whole = miniz_oxide::inflate::decompress_to_vec(body);
            if d.header().is_some() && whole.is_err_and(|w| w.status == TINFLStatus::Failed) {
                return out + "Body";
            }
            return out + why(&e);
        }
        rest = d.into_inner();
        out += &format!("{} {}\n", a.len() - rest.len(), hex(&data));
        if rest.is_empty() {
            return out + "end";
        }
    }
}

struct Rng(u64);
impl Rng {
    fn next(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n
    }
}

/// A member with the fields that the flags name, written by hand.
fn by_hand(flags: u8, extra: usize, name: usize, comment: usize, good: bool, data: &[u8]) -> Vec<u8> {
    let mut v = vec![31, 139, 8, flags, 1, 2, 3, 4, 0, 255];
    if flags & 4 != 0 {
        v.extend((extra as u16).to_le_bytes());
        v.extend((0..extra).map(|i| (i % 7) as u8));
    }
    if flags & 8 != 0 {
        v.extend(vec![b'y'; name]);
        v.push(0);
    }
    if flags & 16 != 0 {
        v.extend(vec![b'y'; comment]);
        v.push(0);
    }
    if flags & 2 != 0 {
        let c = crc32fast::hash(&v) as u16 ^ if good { 0 } else { 256 };
        v.extend(c.to_le_bytes());
    }
    let mut e = flate2::write::DeflateEncoder::new(Vec::new(), Compression::new(6));
    e.write_all(data).unwrap();
    v.extend(e.finish().unwrap());
    v.extend(crc32fast::hash(data).to_le_bytes());
    v.extend((data.len() as u32).to_le_bytes());
    v
}

fn main() {
    let mut r = Rng(0x9e3779b97f4a7c15);
    let mut all: Vec<Vec<u8>> = vec![vec![], vec![31], vec![31, 139], vec![0; 9], vec![0; 10]];
    let text = b"the quick brown fox jumps over the lazy dog, the quick brown fox";
    for flags in 0..=255u8 {
        all.push(by_hand(flags, 5, 3, 4, true, &text[..flags as usize % 64]));
    }
    for (e, n, c, good) in [(0, 0, 0, true), (300, 0, 1, true), (0, 1, 0, false), (65535, 2, 2, true), (1, 65535, 65535, true), (1, 65536, 1, true), (1, 1, 65536, true), (256, 2, 2, false)] {
        for flags in [2, 4, 8, 16, 30] {
            all.push(by_hand(flags, e, n, c, good, text));
        }
    }
    let whole = by_hand(30, 5, 3, 4, true, text);
    for i in 0..whole.len() {
        all.push(whole[..i].to_vec());
        for x in [1u8, 128] {
            let mut v = whole.clone();
            v[i] ^= x;
            all.push(v);
        }
        let mut v = whole.clone();
        v[i] = r.next(256) as u8;
        all.push(v);
    }
    for level in 0..10 {
        for size in [0, 1, 40, 3000] {
            let data: Vec<u8> = (0..size).map(|_| b"abcde\0\xff "[r.next(8)]).collect();
            let mut e = GzBuilder::new().filename("a.txt").write(Vec::new(), Compression::new(level));
            e.write_all(&data).unwrap();
            let one = e.finish().unwrap();
            let mut two = one.clone();
            two.extend(by_hand(0, 0, 0, 0, true, text));
            all.push(two.clone());
            two.push(0);
            all.push(two);
            let mut cut = one.clone();
            cut.truncate(r.next(one.len()));
            all.push(cut);
            all.push(one);
        }
    }
    let mut seen = BTreeSet::new();
    for a in all {
        if seen.insert(a.clone()) {
            println!("|{}|{}", pack(&a), read(&a).replace('\n', "\\n"));
        }
    }
}
