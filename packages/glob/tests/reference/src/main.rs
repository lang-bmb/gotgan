//! What the origin crate answers to the lines `tests/driver.bmb` reads: `p` and a pattern, `n` and a name.
use glob::{MatchOptions, Pattern};
use std::io::Read;

fn main() {
    let mut s = String::new();
    std::io::stdin().read_to_string(&mut s).unwrap();
    let mut out = String::new();
    let mut last = Pattern::new("");
    for line in s.split_terminator('\n') {
        let text = line.get(1..).unwrap_or("");
        if line.starts_with('p') {
            last = Pattern::new(text);
            match &last {
                Ok(_) => out += "ok",
                Err(e) => {
                    let why = match e.msg {
                        m if m.starts_with("wildcards") => "wildcards",
                        m if m.starts_with("recursive") => "recursive",
                        _ => "set",
                    };
                    out += &format!("{}{why}", e.pos);
                }
            }
            out += " ";
            out += &Pattern::escape(text);
        }
        if line.starts_with('n') {
            match &last {
                Ok(p) => {
                    let sum: u32 = (0..8u32)
                        .filter(|m| {
                            let o = MatchOptions {
                                case_sensitive: m % 2 == 1,
                                require_literal_separator: m / 2 % 2 == 1,
                                require_literal_leading_dot: m / 4 == 1,
                            };
                            p.matches_with(text, o)
                        })
                        .map(|m| 1 << m)
                        .sum();
                    out += &sum.to_string();
                }
                Err(_) => out += "-",
            }
        }
        out += "\n";
    }
    print!("{out}");
}
