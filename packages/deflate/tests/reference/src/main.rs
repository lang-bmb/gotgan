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

    fn symbol(&mut self, a: &[u32], s: usize) {
        self.code(number(a, s), a[s]);
    }

    fn bytes(&self) -> Vec<u8> {
        self.0.chunks(8).map(|c| c.iter().enumerate().map(|(i, &b)| (b as u8) << i).sum()).collect()
    }
}

/// The code of the symbol s: the codes are given out by length and then by symbol (RFC 1951 3.2.2).
fn number(a: &[u32], s: usize) -> usize {
    (0..a.len()).filter(|&t| a[t] > 0 && (a[t], t) < (a[s], s)).map(|t| 1 << (a[s] - a[t])).sum()
}

/// The symbols that stand for a length and a distance, with the bits behind them.
fn parts(n: usize, k: usize) -> [(usize, usize, u32); 2] {
    let l = LEN.iter().rposition(|x| x.0 <= n).unwrap();
    // The distance symbols: 0 to 3, then two for each number of extra bits.
    let (mut base, mut extra, mut s) = (1, 0, 0);
    while base + (1 << extra) <= k {
        base += 1 << extra;
        s += 1;
        extra = if s < 4 { 0 } else { s as u32 / 2 - 1 };
    }
    [(257 + l, n - LEN[l].0, LEN[l].1), (s, k - base, extra)]
}

/// The lengths of a code for symbols that come so often. The two trees that weigh least are joined until one is
/// left; a symbol goes before a tree of the same weight, and otherwise what was there first. A tree is the list of
/// its symbols with their depths. Then the lengths over max are made shorter and others longer until they fit.
fn lengths(freq: &[usize], max: u32) -> Vec<u32> {
    let mut a = vec![0; freq.len()];
    let mut symbols: Vec<usize> = (0..freq.len()).filter(|&s| freq[s] > 0).collect();
    symbols.sort_by_key(|&s| freq[s]);
    if let [s] = symbols[..] {
        a[s] = 1;
    }
    let mut trees: Vec<(usize, bool, usize, Vec<(usize, u32)>)> =
        symbols.iter().enumerate().map(|(i, &s)| (freq[s], true, i, vec![(s, 0)])).collect();
    let mut made = 0;
    while trees.len() > 1 {
        trees.sort_by_key(|t| (t.0, !t.1, t.2));
        let (x, y) = (trees.remove(0), trees.remove(0));
        let both = x.3.iter().chain(&y.3).map(|&(s, n)| (s, n + 1)).collect();
        trees.push((x.0 + y.0, false, made, both));
        made += 1;
        if trees.len() == 1 {
            let mut many = vec![0usize; max as usize + 1];
            for &(_, n) in &trees[0].3 {
                many[n.min(max) as usize] += 1;
            }
            while many.iter().enumerate().skip(1).map(|(n, m)| m << (max as usize - n)).sum::<usize>() > 1 << max {
                let n = (1..max as usize).rev().find(|&n| many[n] > 0).unwrap();
                many[max as usize] -= 1;
                many[n] -= 1;
                many[n + 1] += 2;
            }
            let all = (1..=max).rev().flat_map(|n| vec![n; many[n as usize]]);
            for (&s, n) in symbols.iter().zip(all) {
                a[s] = n;
            }
        }
    }
    a
}

/// The lengths without the zeros at the end.
fn trimmed(mut a: Vec<u32>, least: usize) -> Vec<u32> {
    while a.len() > least && a.last() == Some(&0) {
        a.pop();
    }
    a
}

fn counts(of: impl Iterator<Item = usize>, n: usize) -> Vec<usize> {
    let mut c = vec![0; n];
    of.for_each(|s| c[s] += 1);
    c
}

/// The bits of a block that gives the steps in the codes a and b.
fn block(steps: &[Step], head: Bits, a: &[u32], b: &[u32]) -> Bits {
    let mut out = head;
    for t in steps {
        match *t {
            Step::Byte(x) => out.symbol(a, x),
            Step::Copy(n, k) => {
                let [x, y] = parts(n, k);
                out.symbol(a, x.0);
                out.number(x.1, x.2);
                out.symbol(b, y.0);
                out.number(y.1, y.2);
            }
        }
    }
    out.symbol(a, 256);
    out
}

/// The head of a block with codes of its own (RFC 1951 3.2.7). The repeating symbols are not used.
fn head(a: &[u32], b: &[u32]) -> Option<Bits> {
    let order = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
    let all: Vec<usize> = a.iter().chain(b).map(|&n| n as usize).collect();
    let c = lengths(&counts(all.iter().copied(), 19), 7);
    if c.iter().filter(|&&n| n > 0).count() < 2 {
        return None;
    }
    let given = trimmed(order.iter().map(|&s| c[s]).collect(), 4);
    let mut out = Bits(Vec::new());
    out.number(5, 3);
    out.number(a.len() - 257, 5);
    out.number(b.len() - 1, 5);
    out.number(given.len() - 4, 4);
    given.iter().for_each(|&n| out.number(n as usize, 3));
    all.iter().for_each(|&s| out.symbol(&c, s));
    Some(out)
}

enum Step {
    Byte(usize),
    Copy(usize, usize),
}

/// At each place the last place with the same hash of three bytes is tried, when it is at most 32768 back; three
/// bytes alike or more are a copy of up to 258.
fn steps(d: &[u8]) -> Vec<Step> {
    let mut last = std::collections::HashMap::new();
    let mut out = Vec::new();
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
            out.push(Step::Copy(n, k));
            i += n;
        } else {
            out.push(Step::Byte(d[i] as usize));
            i += 1;
        }
    }
    out
}

/// One block: with codes of its own where that is shorter, and otherwise with the fixed ones (RFC 1951 3.2.6).
pub fn compress(d: &[u8]) -> Vec<u8> {
    let steps = steps(d);
    let symbol = |t: &Step| match *t {
        Step::Byte(x) => x,
        Step::Copy(n, k) => parts(n, k)[0].0,
    };
    let distance = |t: &Step| match *t {
        Step::Byte(_) => None,
        Step::Copy(n, k) => Some(parts(n, k)[1].0),
    };
    let a = trimmed(lengths(&counts(steps.iter().map(symbol).chain([256]), 286), 15), 257);
    let b = trimmed(lengths(&counts(steps.iter().filter_map(distance), 30), 15), 1);
    let mut plain = Bits(Vec::new());
    plain.number(3, 3);
    let fixed: Vec<u32> = (0..288).map(|s| if s < 144 { 8 } else if s < 256 { 9 } else if s < 280 { 7 } else { 8 }).collect();
    let mut out = block(&steps, plain, &fixed, &[5; 32]);
    if let Some(h) = head(&a, &b) {
        let own = block(&steps, h, &a, &b);
        // The three bits of the kind are in both and do not matter.
        if own.0.len() < out.0.len() {
            out = own;
        }
    }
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
    // Letters that come as often as the numbers of Fibonacci say: the tree is deeper than a code may be.
    for n in [8, 14, 17, 18, 19] {
        let mut v = Vec::new();
        let (mut x, mut y) = (1, 1);
        for s in 0..n {
            v.extend(vec![97 + s as u8; x]);
            (x, y) = (y, x + y);
        }
        for i in (1..v.len()).rev() {
            v.swap(i, r.below(i as u64 + 1));
        }
        all.push(v);
    }
    // Every byte, some of them often.
    for n in 1..12 {
        all.push((0..300 * n).map(|_| (r.below(256) & r.below(256 >> (n % 5))) as u8).collect());
    }
    for d in all {
        println!("|{}|{}", pack(&d), pack(&compress(&d)));
    }
}
