//! Writes `reference.txt`: two texts, one a line, and the origin's Hamming distance (`-` where it
//! gives an error), Levenshtein distance and optimal string alignment distance of them, in gotgan's
//! format `ARGS|STDIN|STDOUT`.
use strsim::{hamming, levenshtein, osa_distance};

fn case(a: &str, b: &str) {
    let h = hamming(a, b).map_or("-".to_string(), |n| n.to_string());
    println!("|{a}\\n{b}|{h} {} {}", levenshtein(a, b), osa_distance(a, b));
}

fn main() {
    // The pairs of the origin's own tests and documentation (`src/lib.rs`).
    for (a, b) in [
        ("", ""),
        ("hamming", "hamming"),
        ("hamming", "hammers"),
        ("hamming", "h香mmüng"),
        ("ham", "hamming"),
        ("Friedrich Nietzs", "Jean-Paul Sartre"),
        ("levenshtein", "levenshtein"),
        ("kitten", "sitting"),
        ("hello, world", "bye, world"),
        ("öঙ香", "abc"),
        ("abc", "öঙ香"),
        (
            "The quick brown fox jumped over the angry dog.",
            "Lorem ipsum dolor sit amet, dicta latine an eam.",
        ),
        ("", "sitting"),
        ("kitten", ""),
        ("damerau", "damerau"),
        ("", "damerau"),
        ("damerau", ""),
        ("ca", "abc"),
        ("ab", "bca"),
        ("damerau", "aderua"),
        ("aderua", "damerau"),
        ("damerau", "aderuaxyz"),
        ("aderuaxyz", "damerau"),
        ("Stewart", "Colbert"),
        ("abcdefghijkl", "bacedfgihjlk"),
        ("foobar", "ofobar"),
        ("specter", "spectre"),
        ("a cat", "an abct"),
        ("levenshtein", "löwenbräu"),
    ] {
        case(a, b);
    }
    // Texts made at random: over few characters, so that they agree in many places, of one to four
    // bytes each; every other second text is the first with a few places changed.
    let mut x = 88172645463325252u64;
    let mut next = |n: u64| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x % n
    };
    let all: Vec<char> = "ab c\u{7f}éß\u{7ff}\u{800}香\u{ffff}\u{10000}🦀\u{10ffff}".chars().collect();
    for i in 0..600 {
        let few = [2, 3, 5, all.len() as u64][i % 4];
        let long = if i % 50 == 49 { 200 } else { 12 };
        let mut pick = |n: u64| all[(next(n)) as usize];
        let mut text = |n: usize| (0..n).map(|_| pick(few)).collect::<Vec<char>>();
        let a = text((i * 7) % (long + 1));
        let mut b = if i % 2 == 0 { text((i * 11) % (long + 1)) } else { a.clone() };
        if i % 2 == 1 {
            for _ in 0..1 + i % 4 {
                let at = next(b.len() as u64 + 1) as usize;
                match next(4) {
                    0 => b.insert(at, 'a'),
                    1 if at < b.len() => drop(b.remove(at)),
                    2 if at < b.len() => b[at] = 'b',
                    _ if at + 1 < b.len() => b.swap(at, at + 1),
                    _ => {}
                }
            }
        }
        case(&a.iter().collect::<String>(), &b.iter().collect::<String>());
    }
}
