//! Writes `write.txt`: data, and the gzip member of it in stored blocks (RFC 1951 3.2.4), made here
//! byte by byte and read back by the origin. The form is that of `reference.txt`.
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

fn wrap(d: &[u8]) -> Vec<u8> {
    let mut v = vec![31, 139, 8, 0, 0, 0, 0, 0, 0, 255];
    let mut parts: Vec<&[u8]> = d.chunks(65535).collect();
    if parts.is_empty() {
        parts.push(&[]);
    }
    for (i, p) in parts.iter().enumerate() {
        v.push((i + 1 == parts.len()) as u8);
        v.extend((p.len() as u16).to_le_bytes());
        v.extend((!(p.len() as u16)).to_le_bytes());
        v.extend(*p);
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
    for n in [0, 1, 2, 3, 4, 5, 255, 256, 257, 65534, 65535, 65536, 65537, 131069, 131070, 131071, 200000] {
        all.push(vec![b'y'; n]);
        all.push(vec![0; n]);
        let mut v = vec![b'y'; n];
        v.extend(b"end");
        all.push(v);
    }
    for n in 0..60usize {
        all.push((0..n * n).map(|i| (i * (n + 7) + i / 251) as u8).collect());
    }
    for d in all {
        println!("|{}|{}", pack(&d), pack(&wrap(&d)));
    }
}
