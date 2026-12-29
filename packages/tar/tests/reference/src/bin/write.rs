//! Writes `write.txt`: items, one on a line (`d` or `f`, the name and the data in hexadecimal), and the
//! archive the origin writes of them, in hexadecimal with `zN ` for N bytes of 0; `none` when a name is
//! empty, longer than 100 bytes or holds a 0. The format is gotgan's `ARGS|STDIN|STDOUT`.
use tar::{Builder, EntryType, Header};

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn pack(a: &[u8]) -> String {
    let mut out = String::new();
    let mut zeros = 0;
    for &b in a.iter().chain(&[1]) {
        if b == 0 {
            zeros += 1;
            continue;
        }
        if zeros > 0 {
            out += &format!("z{zeros} ");
            zeros = 0;
        }
        out += &format!("{b:02x}");
    }
    out.truncate(out.len() - 2);
    out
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

type Item = (bool, Vec<u8>, Vec<u8>);

fn archive(v: &[Item]) -> Vec<u8> {
    let mut b = Builder::new(Vec::new());
    for (dir, name, data) in v {
        let mut h = Header::new_ustar();
        h.as_mut_bytes()[..name.len()].copy_from_slice(name);
        h.set_entry_type(if *dir { EntryType::Directory } else { EntryType::Regular });
        h.set_mode(if *dir { 0o755 } else { 0o644 });
        h.set_uid(0);
        h.set_gid(0);
        h.set_mtime(0);
        let data: &[u8] = if *dir { &[] } else { data };
        h.set_size(data.len() as u64);
        h.set_cksum();
        b.append(&h, data).unwrap();
    }
    b.into_inner().unwrap()
}

fn main() {
    let mut r = Rng(0x2545f4914f6cdd1d);
    let mut all: Vec<Vec<Item>> = vec![vec![]];
    for n in [0, 1, 2, 99, 100, 101, 156] {
        all.push(vec![(false, vec![b'n'; n], b"x".to_vec())]);
        all.push(vec![(true, b"ok/".to_vec(), vec![]), (true, vec![200; n], b"left".to_vec())]);
    }
    all.push(vec![(false, b"a\0b".to_vec(), vec![])]);
    for n in [0, 1, 7, 8, 9, 63, 64, 65, 511, 512, 513, 1023, 1024, 1025, 4096, 5000] {
        all.push(vec![(false, b"data".to_vec(), (0..n).map(|i| (i % 251) as u8).collect()), (false, b"next".to_vec(), vec![1])]);
    }
    for _ in 0..150 {
        let mut v = Vec::new();
        for _ in 0..r.next(5) {
            let n = 1 + r.next(100);
            let name = (0..n).map(|_| 1 + r.next(255) as u8).collect();
            let m = [r.next(20), r.next(1500)][r.next(2)];
            v.push((r.next(4) == 0, name, (0..m).map(|_| r.next(256) as u8).collect()));
        }
        all.push(v);
    }
    for v in all {
        let fit = v.iter().all(|(_, n, _)| (1..=100).contains(&n.len()) && !n.contains(&0));
        let out = if fit { pack(&archive(&v)) } else { "none".into() };
        let items: Vec<String> = v.iter().map(|(d, n, x)| format!("{} {} {}", if *d { 'd' } else { 'f' }, hex(n), hex(x))).collect();
        println!("|{}|{out}", items.join("\\n"));
    }
}
