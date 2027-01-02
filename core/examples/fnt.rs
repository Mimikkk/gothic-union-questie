fn main() {
    for f in std::env::args().skip(1) {
        let d = std::fs::read(&f).unwrap();
        let mut p = 0;
        let mut line = || {
            let e = p + d[p..].iter().position(|b| *b == b'\n').unwrap();
            let s = String::from_utf8_lossy(&d[p..e]).into_owned();
            p = e + 1;
            s
        };
        let (a, b) = (line(), line());
        let u = |i: usize| u32::from_le_bytes(d[p + i..p + i + 4].try_into().unwrap());
        let (h, n) = (u(0), u(4));
        let w = |c: u8| d[p + 8 + c as usize];
        let uv = |k: usize, c: u8| {
            let o = p + 8 + 256 + k * 2048 + c as usize * 8;
            (f32::from_bits(u(o - p)), f32::from_bits(u(o + 4 - p)))
        };
        println!("{f}: {a} {b} height {h} count {n} rest {}", d.len() - p - 8 - 256 - 4096);
        for c in [b'H', b'a', b'g', b' ', 0xB3, 0xEA] {
            let (s, t) = (uv(0, c), uv(1, c));
            println!("  {c}: width {} uv {:?} {:?} size {:.1} x {:.1} per 512", w(c), s, t, (t.0 - s.0) * 512.0, (t.1 - s.1) * 256.0);
        }
    }
}
