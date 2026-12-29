//! Writes `reference.txt`: an archive, and what the origin reads in it, in gotgan's format
//! `ARGS|STDIN|STDOUT`. An archive is written as pieces with a space between them, each the bytes in
//! hexadecimal or `zN` for N bytes of 0. What is read is one line for each member: its kind (the type
//! byte), where its data begins and ends, its name and the name it links to (`-` for none) in
//! hexadecimal, and `in` or `out`, whether the name stays inside a directory. After them comes `end`
//! or the error.
use std::io::Cursor;
use tar::{Archive, Builder, EntryType, Header};

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn pack(a: &[u8]) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < a.len() {
        let zeros = a[i..].iter().take_while(|&&b| b == 0).count();
        if zeros >= 4 {
            out.push(format!("z{zeros}"));
            i += zeros;
        } else {
            let mut j = i + zeros;
            while j < a.len() && !a[j..].starts_with(&[0; 4]) {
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
    for (part, name) in [
        ("checksum mismatch", "Checksum"),
        ("entire block", "Block"),
        ("numeric field", "Number"),
        ("two long name", "Twice"),
        ("two pax", "Twice"),
        ("describing a future", "Alone"),
        ("pax global", "Between"),
        ("EOF during skip", "Truncated"),
        ("size overflow", "Truncated"),
        ("sparse", "Sparse"),
    ] {
        if t.contains(part) {
            return name;
        }
    }
    panic!("another error: {t}")
}

/// By the components of the name as the origin's `unpack_in` takes them, but a root is refused.
fn inside(name: &[u8]) -> bool {
    use std::os::unix::ffi::OsStrExt;
    use std::path::{Component, Path};
    !name.is_empty()
        && !name.contains(&0)
        && Path::new(std::ffi::OsStr::from_bytes(name))
            .components()
            .all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
}

fn case(a: &[u8]) {
    let mut out = String::new();
    let mut archive = Archive::new(Cursor::new(a));
    for e in archive.entries().unwrap() {
        match e {
            Err(e) => {
                out.push_str(why(&e));
                break;
            }
            Ok(e) => {
                let (start, size) = (e.raw_file_position(), e.size());
                // The origin reads a stream and sees only later that the data is cut off.
                if size > a.len() as u64 - start {
                    out.push_str("Truncated");
                    break;
                }
                let name = e.path_bytes();
                out.push_str(&format!(
                    "{} {} {} {} {} {}\\n",
                    e.header().entry_type().as_byte(),
                    start,
                    start + size,
                    hex(&name),
                    e.link_name_bytes().map_or("-".to_string(), |l| hex(&l)),
                    if inside(&name) { "in" } else { "out" }
                ));
            }
        }
    }
    if out.is_empty() || out.ends_with("\\n") {
        out.push_str("end");
    }
    println!("|{}|{}", pack(a), out);
}

fn sum(h: &mut [u8]) {
    h[148..156].fill(b' ');
    let s: u32 = h.iter().map(|&b| b as u32).sum();
    h[148..156].copy_from_slice(format!("{s:06o}\0 ").as_bytes());
}

fn block(form: u8, kind: u8, name: &[u8], link: &[u8], data: &[u8]) -> Vec<u8> {
    let mut h = vec![0u8; 512];
    let n = name.len().min(100);
    h[..n].copy_from_slice(&name[..n]);
    h[124..136].copy_from_slice(format!("{:011o}\0", data.len()).as_bytes());
    h[156] = kind;
    let n = link.len().min(100);
    h[157..157 + n].copy_from_slice(&link[..n]);
    match form {
        1 => h[257..265].copy_from_slice(b"ustar\x0000"),
        2 => h[257..265].copy_from_slice(b"ustar  \0"),
        _ => {}
    }
    sum(&mut h);
    h.extend_from_slice(data);
    h.resize(h.len().div_ceil(512) * 512, 0);
    h
}

fn record(key: &str, value: &str) -> Vec<u8> {
    let rest = format!(" {key}={value}\n");
    let mut n = rest.len() + 1;
    while n != rest.len() + n.to_string().len() {
        n += 1;
    }
    format!("{n}{rest}").into_bytes()
}

fn main() {
    // Archives that the origin's own builder writes.
    let mut b = Builder::new(Vec::new());
    for (name, kind, data) in [
        ("a.txt", EntryType::Regular, &b"hello"[..]),
        ("dir/", EntryType::Directory, b""),
        ("dir/b", EntryType::Regular, &[7; 512]),
        ("dir/c", EntryType::Regular, &[8; 513]),
    ] {
        let mut h = Header::new_gnu();
        h.set_entry_type(kind);
        h.set_size(data.len() as u64);
        b.append_data(&mut h, name, data).unwrap();
    }
    let mut h = Header::new_gnu();
    h.set_entry_type(EntryType::Symlink);
    h.set_size(0);
    b.append_link(&mut h, "to", "a.txt").unwrap();
    b.append_link(&mut h, "x".repeat(150), "y/".repeat(80)).unwrap();
    let mut h = Header::new_ustar();
    h.set_size(3);
    b.append_data(&mut h, format!("{}/{}", "p".repeat(90), "q".repeat(60)), &b"abc"[..]).unwrap();
    case(&b.into_inner().unwrap());

    // The end of an archive, and what is cut off.
    case(b"");
    case(&[0; 512]);
    case(&[0; 1024]);
    case(&[0; 100]);
    let one = block(1, b'0', b"f", b"", b"0123456789");
    for n in [1, 511, 512, 521, 522, 523, 1023, 1024] {
        case(&one[..n]);
    }
    let two = [one.clone(), one.clone()].concat();
    for n in [1025, 1535, 1536, 1546, 2048] {
        case(&two[..n]);
    }
    case(&[one.clone(), vec![0; 512], one.clone()].concat());

    // Names: which stay inside, and the ustar form's prefix.
    for name in [
        &b"a"[..], b"/a", b"..", b"../a", b"a/..", b"a/../b", b"a/..b", b"a../b", b"...", b".", b"./a", b"a//b", b"a/./..", b"a/", b"",
        b"..a", b"a\\..\\b", b"\xff\xfe", b"a b\nc",
    ] {
        for form in [0, 1, 2] {
            case(&block(form, b'0', name, b"", b""));
            let mut h = block(form, b'0', name, b"l", b"");
            h[345..349].copy_from_slice(b"pre\0");
            sum(&mut h[..512]);
            case(&h);
        }
    }
    let mut h = block(1, b'2', &[b'n'; 100], &[b'k'; 100], b"");
    h[345..500].fill(b'p');
    sum(&mut h[..512]);
    case(&h);

    // Numbers: the size and the checksum.
    let sizes: [&[u8]; 22] = [
        &b"00000000012\0"[..], b"         12\0", b"12          ", b" 12 \0 99   ", b"+12\0        ", b"+\0          ", b"++1\0        ", b"\0           ",
        b"            ", b"18\0         ", b"-1\0         ", b"777777777777", b"1 2\0        ", b"\t\n\x0b\x0c\r12\0   ", b"0x12\0       ", b"\x80\0\0\0\0\0\0\0\0\0\0\x0a",
        b"\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff", b"\x80\x01\0\0\0\0\0\0\0\0\0\x0a", b"\x80\0\0\0\x7f\xff\xff\xff\xff\xff\xff\xff", b"\x80\0\0\0\x01\0\0\0\0\0\0\0",
        b"\xff\0\0\0\0\0\0\0\0\0\x02\0", b"00000000013\0",
    ];
    for z in sizes {
        let mut h = block(1, b'0', b"f", b"", b"0123456789");
        h[124..136].fill(0);
        h[124..124 + z.len()].copy_from_slice(z);
        sum(&mut h[..512]);
        case(&h);
    }
    for form in [&b"%o"[..], b" %o", b"%o  ", b"+%o", b"%o\0x", b"-%o", b"\0%o", b"", b"8"] {
        let mut h = block(1, b'0', b"f\x80\xff", b"", b"");
        h[148..156].fill(b' ');
        let s: i64 = h[..512].iter().map(|&b| b as i64).sum();
        for off in [0, 1, -1, -256, -512, -768] {
            let t = String::from_utf8_lossy(form).replace("%o", &format!("{:o}", s + off)).into_bytes();
            let mut g = h.clone();
            g[148..156].fill(0);
            let n = t.len().min(8);
            g[148..148 + n].copy_from_slice(&t[..n]);
            case(&g);
        }
    }

    // Headers that speak of the member after them: alone, twice, in every order, in each form.
    let long = "d/".repeat(70);
    let pax = [record("path", "from/pax"), record("size", "3"), record("linkpath", "lp")].concat();
    let datas: [(u8, Vec<u8>); 4] = [
        (b'L', format!("{long}n\0").into_bytes()),
        (b'K', format!("{long}k").into_bytes()),
        (b'x', pax),
        (b'g', record("path", "global")),
    ];
    let file = |form| block(form, b'0', b"f", b"t", b"0123456789");
    for form in [0, 1, 2] {
        for (k, d) in &datas {
            let first = block(form, *k, b"e", b"", d);
            case(&first);
            case(&[first.clone(), file(form)].concat());
            for (k2, d2) in &datas {
                let second = block(form, *k2, b"e", b"", d2);
                case(&[first.clone(), second.clone(), file(form)].concat());
                case(&[first.clone(), second.clone(), first.clone(), file(form)].concat());
            }
        }
    }

    // Pax records: good ones, broken ones, and what follows them.
    let texts: [&[u8]; 30] = [
        b"", b"\n", b"9 path=p\n", b"10 path=p\n", b"9 path=p", b"8 path=p\n", b"+9 path=p\n", b"09 path=p\n", b"010 path=p\n", b" path=p\n", b"x path=p\n9 path=q\n",
        b"\n9 path=q\n", b"9 path=p\n9 path=q\n", b"9 size=4\n", b"9 size=x\n", b"10 size=+4\n", b"8 size=\n", b"9 path q\n9 path=q\n", b"x\n9 size=4\n", b"9 size=4\nx\n", b"9 path=p\n9 size=4\n",
        b"5 a=b\n9 size=4\n", b"6 a=b\n9 size=4\n", b"8 path=\n", b"13 path=a=b=c\n", b"28 size=184467440737095516\n", b"29 size=18446744073709551615\n", b"29 size=18446744073709551616\n",
        b"99999999999999999999 path=p\n9 path=q\n", b"7 path=\n13 linkpath=l\n",
    ];
    for t in texts {
        case(&[block(1, b'x', b"e", b"", t), file(1), file(1)].concat());
        case(&[block(1, b'x', b"e", b"", t), block(2, b'L', b"e", b"", b"long\0"), file(1)].concat());
    }

    // Archives of a few members, with a few bytes changed and the checksum mostly set right again.
    let mut x = 88172645463325252u64;
    let mut next = |n: u64| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x % n
    };
    for _ in 0..400 {
        let mut a = Vec::new();
        let mut heads = Vec::new();
        for _ in 0..1 + next(3) {
            heads.push(a.len());
            let form = next(3) as u8;
            let kind = b"00\x00125xLKg7"[next(11) as usize];
            let data = match kind {
                b'x' => [record("path", "p/x"), record("size", &next(20).to_string())].concat(),
                b'L' | b'K' => b"some/long/name\0"[..next(16) as usize].to_vec(),
                _ => vec![65; next(30) as usize],
            };
            a.extend(block(form, kind, b"dir/name", b"ln", &data));
        }
        for _ in 0..next(3) {
            let h = heads[next(heads.len() as u64) as usize];
            let at = [next(8), 124 + next(12), 148 + next(8), 156, 257 + next(8), 345, 512 + next(20)][next(7) as usize] as usize;
            let last = a.len() - 1;
            a[(h + at).min(last)] = b"\0 0179/.=\n\x80\xffaL"[next(14) as usize];
            if next(4) > 0 {
                sum(&mut a[h..h + 512]);
            }
        }
        let cut = if next(5) == 0 { next(a.len() as u64 + 1) as usize } else { a.len() };
        // A sparse file is not read by the port.
        case(&a[..cut]);
    }
}
