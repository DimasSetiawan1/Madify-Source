//! Dekoder PNG minimal, murni Rust tanpa dependency.
//!
//! Backend GDI memakai GDI+ untuk membaca gambar; di OS lain belum ada pustaka
//! gambar, padahal semua aset Madify (logo, ikon, wallpaper) berbentuk PNG.
//! Modul ini menutup celah itu: cukup untuk berkas yang benar-benar dipakai
//! aplikasi, bukan dekoder PNG serba bisa.
//!
//! Yang didukung:
//! - kedalaman 8 bit, tanpa interlace (Adam7 belum)
//! - tipe warna 0 (abu), 2 (RGB), 3 (palet + tRNS), 4 (abu+alfa), 6 (RGBA)
//! - kelima filter baris (0-4) dan inflate zlib penuh (stored, fixed, dynamic)
//!
//! Yang sengaja belum: 16 bit, interlace, dan koreksi gamma/warna. Aset Madify
//! tidak memakai semuanya, dan menambahkannya tanpa kebutuhan hanya menambah
//! kode yang tak teruji.

/// Hasil decode: ukuran dan piksel ARGB (`0xAARRGGBB`), baris demi baris.
pub struct Png {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u32>,
}

fn be32(d: &[u8]) -> u32 {
    u32::from_be_bytes([d[0], d[1], d[2], d[3]])
}

/// Decode PNG menjadi piksel ARGB. `None` bila berkas tidak sah atau memakai
/// fitur yang belum didukung.
pub fn decode(data: &[u8]) -> Option<Png> {
    if data.len() < 8 || &data[..8] != b"\x89PNG\r\n\x1a\n" {
        return None;
    }
    let (mut w, mut h) = (0i32, 0i32);
    let (mut depth, mut ctype, mut interlace) = (0u8, 0u8, 0u8);
    let mut ihdr = false;
    let mut idat: Vec<u8> = Vec::new();
    let mut plte: Vec<(u8, u8, u8)> = Vec::new();
    let mut trns: Vec<u8> = Vec::new();

    let mut i = 8;
    while i + 8 <= data.len() {
        let len = be32(&data[i..]) as usize;
        // Panjang chunk harus masuk akal: cegah alokasi/berhenti di luar buffer.
        if i + 12 + len > data.len() {
            return None;
        }
        let kind = &data[i + 4..i + 8];
        let body = &data[i + 8..i + 8 + len];
        match kind {
            b"IHDR" => {
                if body.len() < 13 {
                    return None;
                }
                w = be32(body) as i32;
                h = be32(&body[4..]) as i32;
                depth = body[8];
                ctype = body[9];
                interlace = body[12];
                ihdr = true;
            }
            b"PLTE" => plte = body.chunks_exact(3).map(|c| (c[0], c[1], c[2])).collect(),
            b"tRNS" => trns = body.to_vec(),
            b"IDAT" => idat.extend_from_slice(body),
            b"IEND" => break,
            _ => {}
        }
        i += 12 + len;
    }
    if !ihdr || w <= 0 || h <= 0 || interlace != 0 || depth != 8 {
        return None;
    }
    let ch = match ctype {
        0 => 1,
        2 => 3,
        3 => 1,
        4 => 2,
        6 => 4,
        _ => return None,
    };
    // Batasi ukuran supaya berkas rusak tidak meminta alokasi raksasa.
    if w as i64 * h as i64 > 64 * 1024 * 1024 {
        return None;
    }

    let raw = inflate(&idat)?;
    let stride = w as usize * ch;
    if raw.len() < (stride + 1) * h as usize {
        return None;
    }

    let mut px = vec![0u32; (w as usize) * (h as usize)];
    let mut prev = vec![0u8; stride];
    let mut cur = vec![0u8; stride];
    for y in 0..h as usize {
        let base = y * (stride + 1);
        let ft = raw[base];
        cur.copy_from_slice(&raw[base + 1..base + 1 + stride]);
        unfilter(ft, &mut cur, &prev, ch)?;
        for x in 0..w as usize {
            let p = &cur[x * ch..x * ch + ch];
            let (r, g, b, a) = match ctype {
                0 => (p[0], p[0], p[0], 0xff),
                2 => (p[0], p[1], p[2], 0xff),
                4 => (p[0], p[0], p[0], p[1]),
                6 => (p[0], p[1], p[2], p[3]),
                _ => {
                    let (r, g, b) = *plte.get(p[0] as usize)?;
                    (r, g, b, trns.get(p[0] as usize).copied().unwrap_or(0xff))
                }
            };
            px[y * w as usize + x] =
                (a as u32) << 24 | (r as u32) << 16 | (g as u32) << 8 | b as u32;
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    Some(Png { w, h, px })
}

/// Balikkan filter baris PNG (tipe 0-4) menjadi byte mentah.
fn unfilter(ft: u8, cur: &mut [u8], prev: &[u8], bpp: usize) -> Option<()> {
    match ft {
        0 => {}
        1 => {
            for i in bpp..cur.len() {
                cur[i] = cur[i].wrapping_add(cur[i - bpp]);
            }
        }
        2 => {
            for i in 0..cur.len() {
                cur[i] = cur[i].wrapping_add(prev[i]);
            }
        }
        3 => {
            for i in 0..cur.len() {
                let left = if i >= bpp { cur[i - bpp] as u16 } else { 0 };
                cur[i] = cur[i].wrapping_add(((left + prev[i] as u16) / 2) as u8);
            }
        }
        4 => {
            for i in 0..cur.len() {
                let a = if i >= bpp { cur[i - bpp] as i16 } else { 0 };
                let b = prev[i] as i16;
                let c = if i >= bpp { prev[i - bpp] as i16 } else { 0 };
                // Prediktor Paeth: pilih a/b/c yang paling dekat ke a+b-c.
                let p = a + b - c;
                let (pa, pb, pc) = ((p - a).abs(), (p - b).abs(), (p - c).abs());
                let pred = if pa <= pb && pa <= pc {
                    a
                } else if pb <= pc {
                    b
                } else {
                    c
                };
                cur[i] = cur[i].wrapping_add(pred as u8);
            }
        }
        _ => return None,
    }
    Some(())
}

/// Pembaca bit LSB-first untuk stream deflate.
struct Bits<'a> {
    data: &'a [u8],
    pos: usize,
    bit: u32,
    nbits: u32,
}

impl<'a> Bits<'a> {
    fn bits(&mut self, n: u32) -> Option<u32> {
        if n == 0 {
            return Some(0);
        }
        while self.nbits < n {
            let b = *self.data.get(self.pos)?;
            self.pos += 1;
            self.bit |= (b as u32) << self.nbits;
            self.nbits += 8;
        }
        let v = self.bit & ((1u32 << n) - 1);
        self.bit >>= n;
        self.nbits -= n;
        Some(v)
    }

    /// Buang sisa bit supaya pembacaan berikutnya jatuh di batas byte.
    fn align(&mut self) {
        self.bit = 0;
        self.nbits = 0;
    }

    /// Satu byte utuh; dipakai blok "stored".
    fn byte(&mut self) -> Option<u8> {
        if self.nbits >= 8 {
            let v = self.bit as u8;
            self.bit >>= 8;
            self.nbits -= 8;
            return Some(v);
        }
        let b = *self.data.get(self.pos)?;
        self.pos += 1;
        Some(b)
    }
}

/// Tabel Huffman kanonik: jumlah kode per panjang + simbol terurut.
struct Huff {
    count: [u16; 16],
    symbol: Vec<u16>,
}

impl Huff {
    fn new(lengths: &[u8]) -> Option<Self> {
        let mut count = [0u16; 16];
        for &l in lengths {
            if l as usize > 15 {
                return None;
            }
            count[l as usize] += 1;
        }
        count[0] = 0;
        let mut offs = [0u16; 16];
        for i in 1..16 {
            offs[i] = offs[i - 1] + count[i - 1];
        }
        let mut symbol = vec![0u16; lengths.len()];
        for (i, &l) in lengths.iter().enumerate() {
            if l != 0 {
                let at = offs[l as usize] as usize;
                if at >= symbol.len() {
                    return None;
                }
                symbol[at] = i as u16;
                offs[l as usize] += 1;
            }
        }
        Some(Self { count, symbol })
    }

    /// Baca satu kode Huffman bit demi bit (algoritma kanonik ala puff.c).
    fn decode(&self, b: &mut Bits) -> Option<u16> {
        let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
        for len in 1..16 {
            code |= b.bits(1)? as i32;
            let count = self.count[len] as i32;
            if code - first < count {
                return self.symbol.get((index + (code - first)) as usize).copied();
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        None
    }
}

/// Dekompres zlib/deflate menjadi byte mentah.
fn inflate(data: &[u8]) -> Option<Vec<u8>> {
    if data.len() < 6 {
        return None;
    }
    // Header zlib: metode deflate (8) dan checksum header yang sah.
    if data[0] & 0x0f != 8 || (u16::from(data[0]) << 8 | u16::from(data[1])) % 31 != 0 {
        return None;
    }
    let mut b = Bits { data, pos: 2, bit: 0, nbits: 0 };
    let mut out = Vec::new();
    loop {
        let last = b.bits(1)?;
        match b.bits(2)? {
            0 => {
                b.align();
                let len = b.bits(16)? as usize;
                let nlen = b.bits(16)? as usize;
                if len != (!nlen & 0xffff) {
                    return None;
                }
                for _ in 0..len {
                    out.push(b.byte()?);
                }
            }
            1 => {
                let (lit, dist) = fixed();
                codes(&mut b, &lit, &dist, &mut out)?;
            }
            2 => {
                let (lit, dist) = dynamic(&mut b)?;
                codes(&mut b, &lit, &dist, &mut out)?;
            }
            _ => return None,
        }
        if last == 1 {
            return Some(out);
        }
    }
}

const LEN_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LEN_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];

/// Tabel Huffman tetap (blok deflate tipe 1).
fn fixed() -> (Huff, Huff) {
    let mut l = [0u8; 288];
    for (i, v) in l.iter_mut().enumerate() {
        *v = match i {
            0..=143 => 8,
            144..=255 => 9,
            256..=279 => 7,
            _ => 8,
        };
    }
    let d = [5u8; 30];
    (Huff::new(&l).unwrap(), Huff::new(&d).unwrap())
}

/// Tabel Huffman dinamis (blok deflate tipe 2).
fn dynamic(b: &mut Bits) -> Option<(Huff, Huff)> {
    let hlit = b.bits(5)? as usize + 257;
    let hdist = b.bits(5)? as usize + 1;
    let hclen = b.bits(4)? as usize + 4;
    // Urutan panjang kode alfabet kode-panjang, sesuai RFC 1951.
    const ORD: [usize; 19] = [
        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
    ];
    let mut cl = [0u8; 19];
    for i in 0..hclen {
        cl[ORD[i]] = b.bits(3)? as u8;
    }
    let ch = Huff::new(&cl)?;

    let total = hlit + hdist;
    let mut lens = vec![0u8; total];
    let mut i = 0;
    while i < total {
        match ch.decode(b)? {
            sym @ 0..=15 => {
                lens[i] = sym as u8;
                i += 1;
            }
            16 => {
                if i == 0 {
                    return None;
                }
                let prev = lens[i - 1];
                let n = 3 + b.bits(2)? as usize;
                if i + n > total {
                    return None;
                }
                for _ in 0..n {
                    lens[i] = prev;
                    i += 1;
                }
            }
            17 => {
                let n = 3 + b.bits(3)? as usize;
                if i + n > total {
                    return None;
                }
                i += n;
            }
            18 => {
                let n = 11 + b.bits(7)? as usize;
                if i + n > total {
                    return None;
                }
                i += n;
            }
            _ => return None,
        }
    }
    Some((Huff::new(&lens[..hlit])?, Huff::new(&lens[hlit..])?))
}

/// Terjemahkan kode-kode Huffman menjadi byte, termasuk salinan LZ77.
fn codes(b: &mut Bits, lit: &Huff, dist: &Huff, out: &mut Vec<u8>) -> Option<()> {
    loop {
        let sym = lit.decode(b)?;
        match sym {
            0..=255 => out.push(sym as u8),
            256 => return Some(()),
            _ => {
                let i = (sym - 257) as usize;
                if i >= LEN_BASE.len() {
                    return None;
                }
                let len = LEN_BASE[i] as usize + b.bits(LEN_EXTRA[i] as u32)? as usize;
                let ds = dist.decode(b)? as usize;
                if ds >= DIST_BASE.len() {
                    return None;
                }
                let d = DIST_BASE[ds] as usize + b.bits(DIST_EXTRA[ds] as u32)? as usize;
                if d == 0 || d > out.len() {
                    return None;
                }
                // Jarak bisa lebih pendek dari panjang: salinan tumpang tindih,
                // jadi dibaca sambil ditulis (persis seperti perilaku deflate).
                let start = out.len() - d;
                for k in 0..len {
                    let v = out[start + k];
                    out.push(v);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bangun PNG kecil dengan filter baris tertentu, memakai blok stored.
    fn png_with_filter(w: usize, h: usize, ctype: u8, rows: &[Vec<u8>], ft: u8) -> Vec<u8> {
        let mut raw = Vec::new();
        for (y, row) in rows.iter().enumerate() {
            raw.push(ft);
            let prev: &[u8] = if y == 0 { &[] } else { &rows[y - 1] };
            let bpp = row.len() / w;
            for (i, v) in row.iter().enumerate() {
                // Nilai filter dihitung dari data asli, seperti encoder sungguhan.
                let left = if i >= bpp { row[i - bpp] } else { 0 };
                let up = if prev.is_empty() { 0 } else { prev[i] };
                let ul = if prev.is_empty() || i < bpp { 0 } else { prev[i - bpp] };
                let f = match ft {
                    0 => 0,
                    1 => left,
                    2 => up,
                    3 => ((left as u16 + up as u16) / 2) as u8,
                    _ => {
                        let p = left as i16 + up as i16 - ul as i16;
                        let (pa, pb, pc) = ((p - left as i16).abs(), (p - up as i16).abs(), (p - ul as i16).abs());
                        if pa <= pb && pa <= pc { left } else if pb <= pc { up } else { ul }
                    }
                };
                raw.push(v.wrapping_sub(f));
            }
        }
        let mut z = vec![0x78, 0x01];
        let parts: Vec<&[u8]> = raw.chunks(65535).collect();
        let total = parts.len().max(1);
        for (i, part) in parts.iter().enumerate() {
            z.push(if i + 1 == total { 0x01 } else { 0x00 });
            z.extend_from_slice(&(part.len() as u16).to_le_bytes());
            z.extend_from_slice(&(!(part.len() as u16)).to_le_bytes());
            z.extend_from_slice(part);
        }
        z.extend_from_slice(&adler(&raw).to_be_bytes());

        let mut out = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(&(w as u32).to_be_bytes());
        ihdr.extend_from_slice(&(h as u32).to_be_bytes());
        ihdr.extend_from_slice(&[8, ctype, 0, 0, 0]);
        put_chunk(&mut out, b"IHDR", &ihdr);
        put_chunk(&mut out, b"IDAT", &z);
        put_chunk(&mut out, b"IEND", &[]);
        out
    }

    fn adler(d: &[u8]) -> u32 {
        let (mut a, mut b) = (1u32, 0u32);
        for x in d {
            a = (a + *x as u32) % 65521;
            b = (b + a) % 65521;
        }
        (b << 16) | a
    }

    fn put_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(data);
        let mut c = !0u32;
        for byte in kind.iter().chain(data.iter()) {
            c ^= *byte as u32;
            for _ in 0..8 {
                let m = (c & 1).wrapping_neg();
                c = (c >> 1) ^ (0xedb8_8320 & m);
            }
        }
        out.extend_from_slice(&(!c).to_be_bytes());
    }

    #[test]
    fn kelima_filter_menghasilkan_piksel_sama() {
        // 4x3 RGB: pola yang membuat setiap filter punya nilai berbeda.
        let rows: Vec<Vec<u8>> = vec![
            vec![10, 20, 30, 40, 50, 60, 70, 80, 90, 5, 6, 7],
            vec![11, 21, 31, 41, 51, 61, 71, 81, 91, 8, 9, 10],
            vec![200, 100, 50, 25, 12, 6, 3, 1, 0, 255, 128, 64],
        ];
        for ft in 0..=4 {
            let data = png_with_filter(4, 3, 2, &rows, ft);
            let p = decode(&data).unwrap_or_else(|| panic!("filter {ft} gagal decode"));
            assert_eq!((p.w, p.h), (4, 3), "filter {ft}");
            for y in 0..3usize {
                for x in 0..4usize {
                    let (r, g, b) = (rows[y][x * 3], rows[y][x * 3 + 1], rows[y][x * 3 + 2]);
                    let want = 0xff00_0000 | (r as u32) << 16 | (g as u32) << 8 | b as u32;
                    assert_eq!(p.px[y * 4 + x], want, "filter {ft} piksel ({x},{y})");
                }
            }
        }
    }

    #[test]
    fn rgba_dan_abu_dengan_alfa_terbaca() {
        // RGBA 2x1: alfa dipertahankan.
        let rows = vec![vec![1, 2, 3, 128, 4, 5, 6, 255]];
        let p = decode(&png_with_filter(2, 1, 6, &rows, 0)).unwrap();
        assert_eq!(p.px[0], 0x8001_0203);
        assert_eq!(p.px[1], 0xff04_0506);
        // Abu+alfa 2x1.
        let rows = vec![vec![77, 200, 88, 30]];
        let p = decode(&png_with_filter(2, 1, 4, &rows, 0)).unwrap();
        assert_eq!(p.px[0], 0xc84d_4d4d, "abu 77 dengan alfa 200");
        assert_eq!(p.px[1], 0x1e58_5858);
    }

    #[test]
    fn berkas_rusak_ditolak_bukan_panik() {
        assert!(decode(b"").is_none());
        assert!(decode(b"bukan png sama sekali").is_none());
        // Tanda tangan sah tapi tanpa IHDR/IDAT.
        let mut d = b"\x89PNG\r\n\x1a\n".to_vec();
        put_chunk(&mut d, b"IEND", &[]);
        assert!(decode(&d).is_none());
        // IDAT berisi sampah.
        let mut d = b"\x89PNG\r\n\x1a\n".to_vec();
        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(&1u32.to_be_bytes());
        ihdr.extend_from_slice(&1u32.to_be_bytes());
        ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
        put_chunk(&mut d, b"IHDR", &ihdr);
        put_chunk(&mut d, b"IDAT", b"bukan deflate");
        assert!(decode(&d).is_none());
    }

    #[test]
    fn header_zlib_salah_ditolak() {
        // Metode kompresi bukan 8 (deflate).
        assert!(inflate(&[0x79, 0x9c, 1, 0, 0, 0]).is_none());
        // Checksum header (FCHECK) tidak habis dibagi 31.
        assert!(inflate(&[0x78, 0x9d, 1, 0, 0, 0]).is_none());
        // Terlalu pendek untuk header sekalipun.
        assert!(inflate(&[0x78]).is_none());
    }

    /// Aset sungguhan dipakai sebagai uji akhir: logo dan ikon adalah PNG RGBA
    /// yang dikompresi penuh (Huffman dinamis), bukan blok stored buatan test.
    ///
    /// Berkasnya ditanam saat kompilasi (`include_bytes!`), bukan dibaca saat
    /// runtime: test ini juga dijalankan lewat WSL, di mana path Windows pada
    /// `CARGO_MANIFEST_DIR` tidak bisa dibuka.
    #[test]
    fn aset_asli_terbaca() {
        for (name, data) in [
            ("logo.png", &include_bytes!("../../assets/logo.png")[..]),
            ("icon.png", &include_bytes!("../../assets/icon.png")[..]),
        ] {
            let p = decode(data).unwrap_or_else(|| panic!("{name} gagal decode"));
            assert_eq!((p.w, p.h), (512, 512), "{name}");
            // Ada piksel yang benar-benar terlihat, dan gambarnya tidak polos.
            let terlihat = p.px.iter().filter(|v| (*v >> 24) > 0).count();
            assert!(terlihat > 1000, "{name} hanya {terlihat} piksel terlihat");
            let unik = p.px.iter().collect::<std::collections::HashSet<_>>().len();
            assert!(unik > 16, "{name} hanya punya {unik} warna");
        }
    }
}
