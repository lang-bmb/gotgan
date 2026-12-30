//! Writes `reference.txt`: data, and what the port makes of it, made here in another way (bit by bit,
//! the symbols found by search) and read back by the origin. The form is `ARGS|STDIN|STDOUT`.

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

const LEN: [(usize, u32); 29] = [
    (3, 0), (4, 0), (5, 0), (6, 0), (7, 0), (8, 0), (9, 0), (10, 0), (11, 1), (13, 1), (15, 1), (17, 1), (19, 2), (23, 2),
    (27, 2), (31, 2), (35, 3), (43, 3), (51, 3), (59, 3), (67, 4), (83, 4), (99, 4), (115, 4), (131, 5), (163, 5),
    (195, 5), (227, 5), (258, 0),
];

/// The bits of the output, one by one.
struct Bits(Vec<bool>);

impl Bits {
    /// The n lowest bits of v, the lowest first (RFC 1951 3.1.1).
    fn number(&mut self, v: usize, n: u32) {
        self.0.extend((0..n).map(|i| v >> i & 1 == 1));
    }

    /// A Huffman code of n bits, its highest bit first.
    fn code(&mut self, v: usize, n: u32) {
        self.0.extend((0..n).rev().map(|i| v >> i & 1 == 1));
    }

    fn symbol(&mut self, s: usize) {
        match s {
            0..=143 => self.code(48 + s, 8),
            144..=255 => self.code(400 + s - 144, 9),
            256..=279 => self.code(s - 256, 7),
            _ => self.code(192 + s - 280, 8),
        }
    }

    fn copy(&mut self, n: usize, k: usize) {
        let l = LEN.iter().rposition(|x| x.0 <= n).unwrap();
        self.symbol(257 + l);
        self.number(n - LEN[l].0, LEN[l].1);
        // The distance symbols: 0 to 3, then two for each number of extra bits.
        let (mut base, mut extra, mut s) = (1, 0, 0);
        while base + (1 << extra) <= k {
            base += 1 << extra;
            s += 1;
            extra = if s < 4 { 0 } else { s as u32 / 2 - 1 };
        }
        self.code(s, 5);
        self.number(k - base, extra);
    }

    fn bytes(&self) -> Vec<u8> {
        self.0.chunks(8).map(|c| c.iter().enumerate().map(|(i, &b)| (b as u8) << i).sum()).collect()
    }
}

/// One block with the fixed codes. At each place the last place with the same hash of three bytes is
/// tried, when it is at most 32768 back; three bytes alike or more are a copy of up to 258.
pub fn compress(d: &[u8]) -> Vec<u8> {
    let mut last = std::collections::HashMap::new();
    let mut out = Bits(Vec::new());
    out.number(3, 3);
    let mut i = 0;
    while i < d.len() {
        let mut n = 0;
        let mut k = 0;
        if i + 3 <= d.len() {
            let x = u32::from_le_bytes([d[i], d[i + 1], d[i + 2], 0]).wrapping_mul(2654435769) >> 17;
            if let Some(j) = last.insert(x, i) {
                if i - j <= 32768 {
                    k = i - j;
                    n = (0..258.min(d.len() - i)).take_while(|&m| d[i + m] == d[j + m]).count();
                }
            }
        }
        if n >= 3 {
            out.copy(n, k);
            i += n;
        } else {
            out.symbol(d[i] as usize);
            i += 1;
        }
    }
    out.symbol(256);
    let v = out.bytes();
    assert!(miniz_oxide::inflate::decompress_to_vec(&v).unwrap() == d);
    v
}

/// Numbers that look random (the multiplier of Knuth's MMIX), the same on every run.
struct Next(u64);

impl Next {
    fn below(&mut self, n: u64) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 33) % n) as usize
    }
}

fn main() {
    let mut r = Next(1);
    let mut all: Vec<Vec<u8>> = vec![vec![], (0..=255).collect(), (0..=255).chain(0..=255).collect()];
    for n in [1, 2, 3, 4, 5, 6, 7, 257, 258, 259, 260, 261, 262, 516, 517, 518, 519, 65536, 100000] {
        all.push(vec![0; n]);
        let mut v = vec![b'y'; n];
        v.extend(b"end");
        all.push(v);
    }
    // A copy of every length from 3 to 258 and the ones just beyond.
    let word: Vec<u8> = (0..300).map(|_| r.below(256) as u8).collect();
    for n in 1..=262 {
        let mut v = word.clone();
        v.extend(&word[..n]);
        v.push(!word[n]);
        all.push(v);
    }
    // Copies from distances around each base, up to the window's end and one beyond. The bytes between are 0.
    for e in 0..=15 {
        for k in (1usize << e).saturating_sub(1)..=(1 << e) + 1 {
            for k in [k, k + (1 << e) / 2] {
                if (9..=32770).contains(&k) {
                    let mut v = b"distance".to_vec();
                    v.resize(k, 0);
                    v.extend(b"distance!");
                    all.push(v);
                }
            }
        }
    }
    // Few letters, so that copies overlap and hashes meet.
    for n in 0..150 {
        let m = 2 + n as u64 % 5;
        all.push((0..r.below(400)).map(|_| 97 + r.below(m) as u8).collect());
    }
    for d in all {
        println!("|{}|{}", pack(&d), pack(&compress(&d)));
    }
}
