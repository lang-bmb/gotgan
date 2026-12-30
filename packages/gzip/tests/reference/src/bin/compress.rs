//! Writes `compress.txt`: data, and the gzip member with the data compressed as the package `deflate`
//! does it (made by its reference program), or in one stored block when that is shorter; read back by
//! the origin. The form is that of `reference.txt`.
#[allow(dead_code)]
#[path = "../../../../../deflate/tests/reference/src/main.rs"]
mod deflate;

use flate2::read::GzDecoder;
use std::io::Read;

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

fn member(d: &[u8]) -> Vec<u8> {
    let mut v = vec![31, 139, 8, 0, 0, 0, 0, 0, 0, 255];
    let c = deflate::compress(d);
    if c.len() <= d.len() + 5 {
        v.extend(c);
    } else {
        v.push(1);
        v.extend((d.len() as u16).to_le_bytes());
        v.extend((!(d.len() as u16)).to_le_bytes());
        v.extend(d);
    }
    v.extend(crc32fast::hash(d).to_le_bytes());
    v.extend((d.len() as u32).to_le_bytes());
    let mut back = Vec::new();
    GzDecoder::new(&v[..]).read_to_end(&mut back).unwrap();
    assert!(back == d);
    v
}

fn main() {
    let mut all: Vec<Vec<u8>> = Vec::new();
    for n in [0, 1, 2, 3, 4, 258, 259, 5000] {
        all.push(vec![b'y'; n]);
        all.push(vec![0; n]);
        // Letters of nine bits, which a stored block holds in less.
        all.push((0..n).map(|i| 144 + (i * i / 7 + i) as u8 % 112).collect());
    }
    for n in 0..60usize {
        all.push((0..n * n).map(|i| (i * (n + 7) + i / 251) as u8).collect());
    }
    for d in all {
        println!("c|{}|{}", pack(&d), pack(&member(&d)));
    }
}
