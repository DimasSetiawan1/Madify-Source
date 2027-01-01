//! Font bitmap 5x7 untuk backend non-Windows.
//!
//! Backend GDI memakai font sistem lewat GDI+; di sini belum ada rasterisasi
//! TrueType, jadi huruf digambar dari tabel bitmap. Tujuannya bukan tipografi
//! akhir, melainkan supaya teks benar-benar terbaca sehingga tata letak dan
//! warna bisa diverifikasi di Linux.
//!
//! Setiap glyph 5 kolom x 7 baris. Satu byte = satu kolom, bit 0 = baris atas.

use super::soft_raster::Bitmap;
use crate::plat::Rect;

/// Lebar satu glyph dalam piksel (5 kolom gambar + 1 kolom jarak).
pub const CELL_W: i32 = 6;
/// Tinggi glyph dalam piksel.
pub const CELL_H: i32 = 7;

/// Glyph untuk kode ASCII 32..=126, masing-masing 5 byte kolom.
const GLYPHS: [[u8; 5]; 95] = [
    [0x00, 0x00, 0x00, 0x00, 0x00], // spasi
    [0x00, 0x00, 0x5F, 0x00, 0x00], // !
    [0x00, 0x07, 0x00, 0x07, 0x00], // "
    [0x14, 0x7F, 0x14, 0x7F, 0x14], // #
    [0x24, 0x2A, 0x7F, 0x2A, 0x12], // $
    [0x23, 0x13, 0x08, 0x64, 0x62], // %
    [0x36, 0x49, 0x55, 0x22, 0x50], // &
    [0x00, 0x05, 0x03, 0x00, 0x00], // '
    [0x00, 0x1C, 0x22, 0x41, 0x00], // (
    [0x00, 0x41, 0x22, 0x1C, 0x00], // )
    [0x14, 0x08, 0x3E, 0x08, 0x14], // *
    [0x08, 0x08, 0x3E, 0x08, 0x08], // +
    [0x00, 0x50, 0x30, 0x00, 0x00], // ,
    [0x08, 0x08, 0x08, 0x08, 0x08], // -
    [0x00, 0x60, 0x60, 0x00, 0x00], // .
    [0x20, 0x10, 0x08, 0x04, 0x02], // /
    [0x3E, 0x51, 0x49, 0x45, 0x3E], // 0
    [0x00, 0x42, 0x7F, 0x40, 0x00], // 1
    [0x42, 0x61, 0x51, 0x49, 0x46], // 2
    [0x21, 0x41, 0x45, 0x4B, 0x31], // 3
    [0x18, 0x14, 0x12, 0x7F, 0x10], // 4
    [0x27, 0x45, 0x45, 0x45, 0x39], // 5
    [0x3C, 0x4A, 0x49, 0x49, 0x30], // 6
    [0x01, 0x71, 0x09, 0x05, 0x03], // 7
    [0x36, 0x49, 0x49, 0x49, 0x36], // 8
    [0x06, 0x49, 0x49, 0x29, 0x1E], // 9
    [0x00, 0x36, 0x36, 0x00, 0x00], // :
    [0x00, 0x56, 0x36, 0x00, 0x00], // ;
    [0x08, 0x14, 0x22, 0x41, 0x00], // <
    [0x14, 0x14, 0x14, 0x14, 0x14], // =
    [0x00, 0x41, 0x22, 0x14, 0x08], // >
    [0x02, 0x01, 0x51, 0x09, 0x06], // ?
    [0x32, 0x49, 0x79, 0x41, 0x3E], // @
    [0x7E, 0x11, 0x11, 0x11, 0x7E], // A
    [0x7F, 0x49, 0x49, 0x49, 0x36], // B
    [0x3E, 0x41, 0x41, 0x41, 0x22], // C
    [0x7F, 0x41, 0x41, 0x22, 0x1C], // D
    [0x7F, 0x49, 0x49, 0x49, 0x41], // E
    [0x7F, 0x09, 0x09, 0x09, 0x01], // F
    [0x3E, 0x41, 0x49, 0x49, 0x7A], // G
    [0x7F, 0x08, 0x08, 0x08, 0x7F], // H
    [0x00, 0x41, 0x7F, 0x41, 0x00], // I
    [0x20, 0x40, 0x41, 0x3F, 0x01], // J
    [0x7F, 0x08, 0x14, 0x22, 0x41], // K
    [0x7F, 0x40, 0x40, 0x40, 0x40], // L
    [0x7F, 0x02, 0x0C, 0x02, 0x7F], // M
    [0x7F, 0x04, 0x08, 0x10, 0x7F], // N
    [0x3E, 0x41, 0x41, 0x41, 0x3E], // O
    [0x7F, 0x09, 0x09, 0x09, 0x06], // P
    [0x3E, 0x41, 0x51, 0x21, 0x5E], // Q
    [0x7F, 0x09, 0x19, 0x29, 0x46], // R
    [0x46, 0x49, 0x49, 0x49, 0x31], // S
    [0x01, 0x01, 0x7F, 0x01, 0x01], // T
    [0x3F, 0x40, 0x40, 0x40, 0x3F], // U
    [0x1F, 0x20, 0x40, 0x20, 0x1F], // V
    [0x3F, 0x40, 0x38, 0x40, 0x3F], // W
    [0x63, 0x14, 0x08, 0x14, 0x63], // X
    [0x07, 0x08, 0x70, 0x08, 0x07], // Y
    [0x61, 0x51, 0x49, 0x45, 0x43], // Z
    [0x00, 0x7F, 0x41, 0x41, 0x00], // [
    [0x02, 0x04, 0x08, 0x10, 0x20], // backslash
    [0x00, 0x41, 0x41, 0x7F, 0x00], // ]
    [0x04, 0x02, 0x01, 0x02, 0x04], // ^
    [0x40, 0x40, 0x40, 0x40, 0x40], // _
    [0x00, 0x01, 0x02, 0x04, 0x00], // `
    [0x20, 0x54, 0x54, 0x54, 0x78], // a
    [0x7F, 0x48, 0x44, 0x44, 0x38], // b
    [0x38, 0x44, 0x44, 0x44, 0x20], // c
    [0x38, 0x44, 0x44, 0x48, 0x7F], // d
    [0x38, 0x54, 0x54, 0x54, 0x18], // e
    [0x08, 0x7E, 0x09, 0x01, 0x02], // f
    [0x0C, 0x52, 0x52, 0x52, 0x3E], // g
    [0x7F, 0x08, 0x04, 0x04, 0x78], // h
    [0x00, 0x44, 0x7D, 0x40, 0x00], // i
    [0x20, 0x40, 0x44, 0x3D, 0x00], // j
    [0x7F, 0x10, 0x28, 0x44, 0x00], // k
    [0x00, 0x41, 0x7F, 0x40, 0x00], // l
    [0x7C, 0x04, 0x18, 0x04, 0x78], // m
    [0x7C, 0x08, 0x04, 0x04, 0x78], // n
    [0x38, 0x44, 0x44, 0x44, 0x38], // o
    [0x7C, 0x14, 0x14, 0x14, 0x08], // p
    [0x08, 0x14, 0x14, 0x18, 0x7C], // q
    [0x7C, 0x08, 0x04, 0x04, 0x08], // r
    [0x48, 0x54, 0x54, 0x54, 0x20], // s
    [0x04, 0x3F, 0x44, 0x40, 0x20], // t
    [0x3C, 0x40, 0x40, 0x20, 0x7C], // u
    [0x1C, 0x20, 0x40, 0x20, 0x1C], // v
    [0x3C, 0x40, 0x30, 0x40, 0x3C], // w
    [0x44, 0x28, 0x10, 0x28, 0x44], // x
    [0x0C, 0x50, 0x50, 0x50, 0x3C], // y
    [0x44, 0x64, 0x54, 0x4C, 0x44], // z
    [0x00, 0x08, 0x36, 0x41, 0x00], // {
    [0x00, 0x00, 0x7F, 0x00, 0x00], // |
    [0x00, 0x41, 0x36, 0x08, 0x00], // }
    [0x08, 0x08, 0x2A, 0x1C, 0x08], // ~
];

/// Kolom bitmap untuk satu karakter; `None` bila di luar ASCII yang didukung.
fn glyph(ch: char) -> Option<&'static [u8; 5]> {
    let code = ch as u32;
    if (32..=126).contains(&code) {
        Some(&GLYPHS[(code - 32) as usize])
    } else {
        icon(code)
    }
}

/// Bentuk ikon untuk glyph font ikon (Unicode Private Use Area) yang dipakai UI.
///
/// Di Windows ikon berasal dari font "Segoe MDL2 Assets"; di sini tidak ada font
/// itu, jadi bentuknya digambar sendiri dari tabel bitmap yang sama. Hanya ikon
/// yang benar-benar dipakai Madify yang dibuat — sisanya jatuh ke kotak pengganti,
/// jadi tidak ada glyph yang hilang tanpa jejak.
const ICONS: [(u32, [u8; 5]); 64] = [
    (0xE706, [0x0E, 0x1F, 0x1F, 0x11, 0x0E]), // mode warna (kontras)
    (0xE708, [0x0C, 0x1E, 0x13, 0x01, 0x00]), // tidur (bulan sabit)
    (0xE70F, [0x1F, 0x15, 0x15, 0x15, 0x1F]), // server
    (0xE710, [0x04, 0x04, 0x1F, 0x04, 0x04]), // tambah (+)
    (0xE711, [0x11, 0x0A, 0x04, 0x0A, 0x11]), // batal / tutup (x)
    (0xE712, [0x15, 0x15, 0x15, 0x15, 0x15]), // menu (garis tiga)
    (0xE713, [0x04, 0x0E, 0x15, 0x0E, 0x04]), // pengaturan (roda gigi)
    (0xE716, [0x00, 0x14, 0x1E, 0x0F, 0x05]), // kilat (cepat)
    (0xE718, [0x00, 0x03, 0x0F, 0x03, 0x00]), // sematkan (pin)
    (0xE719, [0x1E, 0x15, 0x15, 0x15, 0x1E]), // toko (tas)
    (0xE721, [0x06, 0x09, 0x09, 0x19, 0x06]), // mesin pencari
    (0xE727, [0x06, 0x0A, 0x07, 0x0A, 0x06]), // privat (topeng)
    (0xE72A, [0x04, 0x04, 0x15, 0x0E, 0x04]), // maju (panah kanan)
    (0xE72B, [0x04, 0x0E, 0x15, 0x04, 0x04]), // mundur (panah kiri)
    (0xE72C, [0x0E, 0x11, 0x11, 0x09, 0x02]), // muat ulang
    (0xE72D, [0x1C, 0x02, 0x07, 0x02, 0x1C]), // bagikan
    (0xE72E, [0x1E, 0x15, 0x1D, 0x15, 0x1E]), // gembok (https)
    (0xE733, [0x18, 0x0C, 0x03, 0x05, 0x02]), // kunci pas
    (0xE734, [0x04, 0x0A, 0x11, 0x0A, 0x04]), // bintang kosong
    (0xE735, [0x04, 0x0E, 0x1F, 0x0E, 0x04]), // bintang penuh
    (0xE736, [0x1F, 0x11, 0x1F, 0x11, 0x1F]), // mode baca (buku)
    (0xE738, [0x04, 0x02, 0x01, 0x02, 0x04]), // lipat (chevron)
    (0xE73E, [0x08, 0x10, 0x08, 0x04, 0x02]), // centang
    (0xE740, [0x1B, 0x11, 0x04, 0x11, 0x1B]), // layar penuh
    (0xE749, [0x0C, 0x17, 0x1D, 0x17, 0x0C]), // cetak
    (0xE74D, [0x0E, 0x13, 0x1F, 0x13, 0x0E]), // tempat sampah
    (0xE74F, [0x04, 0x0E, 0x1F, 0x04, 0x0A]), // suara dibisukan
    (0xE765, [0x0E, 0x11, 0x1F, 0x11, 0x0E]), // pintasan (papan tombol)
    (0xE767, [0x04, 0x0E, 0x1F, 0x00, 0x0E]), // suara menyala
    (0xE768, [0x1F, 0x0E, 0x04, 0x00, 0x00]), // lanjut (play)
    (0xE769, [0x00, 0x1F, 0x00, 0x1F, 0x00]), // jeda (pause)
    (0xE771, [0x18, 0x1C, 0x0F, 0x05, 0x03]), // tema (kuas)
    (0xE774, [0x0E, 0x15, 0x1F, 0x15, 0x0E]), // globe (DNS)
    (0xE77A, [0x06, 0x03, 0x0D, 0x03, 0x02]), // lepas sematan
    (0xE77B, [0x10, 0x1A, 0x1F, 0x1A, 0x10]), // akun (orang)
    (0xE790, [0x0F, 0x09, 0x19, 0x09, 0x0F]), // tampilan (layar)
    (0xE7A7, [0x0E, 0x11, 0x15, 0x11, 0x02]), // buka lagi tab tertutup
    (0xE7BA, [0x1C, 0x12, 0x11, 0x12, 0x1C]), // peringatan (segitiga)
    (0xE7E8, [0x0E, 0x11, 0x12, 0x11, 0x0E]), // keluar (daya)
    (0xE7F8, [0x1F, 0x11, 0x15, 0x11, 0x1F]), // sistem
    (0xE81C, [0x0E, 0x11, 0x17, 0x15, 0x0A]), // riwayat (jam)
    (0xE894, [0x03, 0x0C, 0x18, 0x0C, 0x03]), // hapus data (sapu)
    (0xE895, [0x08, 0x0E, 0x1F, 0x0E, 0x08]), // pemberitahuan (lonceng)
    (0xE896, [0x10, 0x14, 0x1F, 0x14, 0x10]), // unduhan (panah turun)
    (0xE8A7, [0x00, 0x10, 0x09, 0x05, 0x03]), // buka (panah keluar)
    (0xE8AC, [0x10, 0x18, 0x0C, 0x02, 0x07]), // ganti nama (pena)
    (0xE8B5, [0x18, 0x14, 0x17, 0x14, 0x18]), // impor (panah masuk)
    (0xE8B7, [0x0E, 0x11, 0x11, 0x11, 0x0E]), // folder
    (0xE8B9, [0x1F, 0x13, 0x11, 0x1B, 0x1F]), // pilih gambar
    (0xE8BB, [0x1B, 0x1F, 0x04, 0x1F, 0x1B]), // tutup (x tebal)
    (0xE8C8, [0x1C, 0x14, 0x1F, 0x01, 0x07]), // duplikat (salin)
    (0xE8FD, [0x1F, 0x1F, 0x11, 0x11, 0x1F]), // tab vertikal
    (0xE916, [0x11, 0x1B, 0x1F, 0x1B, 0x11]), // pewaktu (jam pasir)
    (0xE91B, [0x1F, 0x19, 0x15, 0x19, 0x1F]), // wallpaper (gambar)
    (0xE921, [0x04, 0x04, 0x04, 0x04, 0x04]), // perkecil
    (0xE922, [0x1F, 0x13, 0x13, 0x13, 0x1F]), // perbesar (jendela)
    (0xE946, [0x0E, 0x11, 0x15, 0x11, 0x0E]), // tentang (info)
    (0xE950, [0x0E, 0x1F, 0x1B, 0x1F, 0x0E]), // memori (chip)
    (0xEA18, [0x06, 0x0F, 0x1F, 0x0F, 0x06]), // perisai (privasi)
    (0xEA3B, [0x07, 0x02, 0x07, 0x02, 0x07]), // grup / warna
    (0xEA86, [0x04, 0x0E, 0x1F, 0x1F, 0x04]), // ekstensi (keping)
    (0xEC4A, [0x0E, 0x11, 0x15, 0x19, 0x0E]), // performa (meteran)
    (0xECAD, [0x0C, 0x1E, 0x1F, 0x1E, 0x0C]), // bara (api)
    (0xF2B7, [0x1C, 0x0A, 0x09, 0x0A, 0x1C]), // bahasa
];

/// Cari bentuk ikon menurut kode glyph.
fn icon(code: u32) -> Option<&'static [u8; 5]> {
    ICONS.iter().find(|(c, _)| *c == code).map(|(_, g)| g)
}

/// Skala vertikal: tinggi glyph mendekati `px`.
pub fn scale_for(px: i32) -> i32 {
    (px / CELL_H).max(1)
}

/// Skala horizontal. Font bitmap 5x7 kalau diskalakan seragam jadi jauh lebih lebar
/// daripada font sistem: Segoe UI 14 px rata-rata sekitar 7 px per huruf, sedangkan
/// bitmap berskala seragam memberi 12 px. Akibatnya semua label melimpah dan
/// terpotong ("Only in M..."). Skala horizontal dipisah supaya lebarnya mendekati
/// font asli, bukan menyamai tingginya.
pub fn hscale_for(px: i32) -> i32 {
    (px / (CELL_W * 2)).max(1)
}

/// Lebar teks satu baris pada skala horizontal tertentu.
pub fn width_of(s: &str, hscale: i32) -> i32 {
    s.chars().count() as i32 * CELL_W * hscale.max(1)
}

/// Pendekkan `s` supaya muat selebar `max_w`, dengan akhiran "..." — meniru
/// `DT_END_ELLIPSIS` yang dipakai backend GDI. Tanpa ini teks panjang melimpah
/// keluar kotaknya dan menimpa elemen lain.
pub fn fit(s: &str, max_w: i32, hscale: i32) -> String {
    let hscale = hscale.max(1);
    let cw = CELL_W * hscale;
    if max_w <= 0 {
        return String::new();
    }
    if width_of(s, hscale) <= max_w {
        return s.to_string();
    }
    let muat = max_w / cw;
    // Terlalu sempit bahkan untuk "...": potong apa adanya.
    if muat <= 3 {
        return s.chars().take(muat.max(0) as usize).collect();
    }
    let mut out: String = s.chars().take((muat - 3) as usize).collect();
    out.push_str("...");
    out
}

/// Gambar satu baris teks. Karakter di luar ASCII diganti kotak berongga.
///
/// Kotak pengganti itu penting: seluruh ikon UI Madify memakai glyph font ikon
/// (Unicode Private Use Area, mis. `\u{E790}`), yang tidak ada di tabel bitmap.
/// Kalau karakter seperti itu dilewati begitu saja, semua ikon hilang tanpa jejak
/// dan tata letaknya tampak rusak. Kotak berongga membuat posisinya tetap terlihat.
///
/// `bold` menambah ketebalan dengan menggambar glyph dua kali, digeser 1 px:
/// cukup untuk membedakan bobot pada layar tanpa hinting.
pub fn draw_text(
    b: &mut Bitmap,
    s: &str,
    x: i32,
    y: i32,
    hscale: i32,
    vscale: i32,
    argb: u32,
    bold: bool,
) {
    let hs = hscale.max(1);
    let vs = vscale.max(1);
    let mut cx = x;
    for ch in s.chars() {
        match glyph(ch) {
            Some(cols) => {
                for (col, bits) in cols.iter().enumerate() {
                    for row in 0..CELL_H {
                        if bits & (1 << row) == 0 {
                            continue;
                        }
                        let px = cx + col as i32 * hs;
                        let py = y + row * vs;
                        b.fill_rect(&Rect { left: px, top: py, right: px + hs, bottom: py + vs }, argb);
                        if bold {
                            b.fill_rect(&Rect { left: px + 1, top: py, right: px + 1 + hs, bottom: py + vs }, argb);
                        }
                    }
                }
            }
            None if ch == ' ' => {}
            None => draw_missing(b, cx, y, hs, vs, argb),
        }
        cx += CELL_W * hs;
    }
}

/// Kotak berongga selebar 1 px sebagai pengganti karakter yang tidak punya glyph.
fn draw_missing(b: &mut Bitmap, x: i32, y: i32, hs: i32, vs: i32, argb: u32) {
    // Kotak di dalam sel glyph: 5 kolom, dengan margin 1 baris di atas dan bawah.
    let (w, h) = (5 * hs, 5 * vs);
    let top = y + vs;
    let bars = [
        (x, top, w, vs),
        (x, top + h - vs, w, vs),
        (x, top, hs, h),
        (x + w - hs, top, hs, h),
    ];
    for (left, top, rw, rh) in bars {
        b.fill_rect(&Rect { left, top, right: left + rw, bottom: top + rh }, argb);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bitmap(w: i32, h: i32) -> Bitmap {
        Bitmap::new(w, h)
    }

    fn lit(b: &Bitmap) -> usize {
        b.px.iter().filter(|v| **v & 0x00ff_ffff != 0).count()
    }

    #[test]
    fn huruf_berbeda_punya_bentuk_berbeda() {
        // 'I' sempit, 'M' penuh: jumlah piksel M harus lebih banyak, bukan sekadar sama.
        let mut a = bitmap(40, 20);
        draw_text(&mut a, "I", 1, 1, 2, 2, 0xffff_ffff, false);
        let mut m = bitmap(40, 20);
        draw_text(&mut m, "M", 1, 1, 2, 2, 0xffff_ffff, false);
        assert!(lit(&a) > 0, "I harus menggambar sesuatu");
        assert!(lit(&m) > lit(&a), "M harus lebih padat dari I");
    }

    #[test]
    fn spasi_tidak_menggambar_piksel() {
        let mut b = bitmap(40, 20);
        draw_text(&mut b, "   ", 1, 1, 2, 2, 0xffff_ffff, false);
        assert_eq!(lit(&b), 0);
    }

    #[test]
    fn teks_panjang_lebih_lebar() {
        assert!(width_of("Madify", 2) > width_of("Ma", 2));
        assert_eq!(width_of("abc", 1), 3 * CELL_W);
    }

    /// Lebar teks harus mendekati font sistem, bukan menyamai tingginya. Font bitmap
    /// yang diskalakan seragam jadi ~2x lebih lebar dari Segoe UI, sehingga label
    /// seperti "Only in Madify" terpotong jadi "Only in M...".
    #[test]
    fn skala_horizontal_lebih_sempit_dari_vertikal() {
        for px in [10, 12, 14, 18, 30, 42] {
            let (hs, vs) = (hscale_for(px), scale_for(px));
            assert!(hs <= vs, "px {px}: skala horizontal {hs} harus <= vertikal {vs}");
        }
        // 14 px: vertikal 2 (tinggi 14), horizontal 1 (6 px per huruf) — dekat font asli.
        assert_eq!((hscale_for(14), scale_for(14)), (1, 2));
        // 42 px (judul beranda): vertikal 6, horizontal 3.
        assert_eq!((hscale_for(42), scale_for(42)), (3, 6));
    }

    #[test]
    fn teks_terlalu_panjang_dipotong_dengan_titik() {
        // Muat 10 karakter pada skala 1 (lebar 60 px).
        let pendek = fit("Madify", 60, 1);
        assert_eq!(pendek, "Madify");
        let panjang = fit("Madify Browser Ringan", 60, 1);
        assert_eq!(panjang, "Madify ...");
        assert!(width_of(&panjang, 1) <= 60, "hasil potong harus muat");
        // Kotak sangat sempit: potong polos, tanpa "...".
        assert_eq!(fit("Madify", 2 * CELL_W, 1), "Ma");
        assert_eq!(fit("Madify", 0, 1), "");
    }

    #[test]
    fn karakter_di_luar_ascii_tidak_panic() {
        let mut b = bitmap(60, 20);
        draw_text(&mut b, "aé漢z", 1, 1, 1, 1, 0xffff_ffff, false);
        assert!(lit(&b) > 0, "karakter ASCII di sekitarnya tetap tergambar");
    }

    /// Ikon UI memakai glyph font ikon (Private Use Area). Glyph yang dipakai
    /// Madify punya bentuk nyata (bukan kotak), jadi ikon benar-benar terlihat.
    #[test]
    fn ikon_yang_dipakai_punya_bentuk_sendiri() {
        // Semua ikon di tabel harus menghasilkan piksel saat digambar.
        for (code, _) in ICONS {
            let mut b = bitmap(40, 20);
            let s = char::from_u32(code).expect("kode ikon harus valid");
            draw_text(&mut b, &s.to_string(), 1, 1, 1, 1, 0xffff_ffff, false);
            assert!(lit(&b) > 0, "ikon {code:#06x} tidak menggambar apa pun");
        }
        // Bintang kosong dan bintang penuh harus beda bentuk (dipakai bookmark).
        let mut kosong = bitmap(40, 20);
        draw_text(&mut kosong, "\u{E734}", 1, 1, 1, 1, 0xffff_ffff, false);
        let mut penuh = bitmap(40, 20);
        draw_text(&mut penuh, "\u{E735}", 1, 1, 1, 1, 0xffff_ffff, false);
        assert!(lit(&penuh) > lit(&kosong), "bintang penuh harus lebih padat");
        // Beberapa ikon berbeda harus menghasilkan bentuk berbeda.
        let bentuk = |s: &str| {
            let mut b = bitmap(20, 20);
            draw_text(&mut b, s, 1, 1, 1, 1, 0xffff_ffff, false);
            b.px
        };
        assert_ne!(bentuk("\u{E710}"), bentuk("\u{E711}"), "tambah dan batal harus beda");
        assert_ne!(bentuk("\u{E768}"), bentuk("\u{E769}"), "play dan pause harus beda");
    }

    /// Glyph PUA yang belum punya bentuk khusus tetap tampil sebagai kotak berongga,
    /// supaya tidak ada ikon yang hilang tanpa jejak.
    #[test]
    fn glyph_ikon_tak_dikenal_jadi_kotak_pengganti() {
        let mut b = bitmap(40, 20);
        // \u{E000} belum punya bentuk khusus di tabel ikon.
        draw_text(&mut b, "\u{E000}", 1, 1, 1, 1, 0xffff_ffff, false);
        assert!(lit(&b) > 0, "glyph tak dikenal harus tetap menghasilkan piksel");
        // Kotaknya berongga: bagian tengah tidak terisi.
        assert_eq!(b.get(3, 4), 0, "tengah kotak harus kosong");
        // Keempat sisinya terisi.
        assert_ne!(b.get(1, 2), 0, "sisi atas harus terisi");
        assert_ne!(b.get(1, 6), 0, "sisi bawah harus terisi");
        assert_ne!(b.get(1, 4), 0, "sisi kiri harus terisi");
        assert_ne!(b.get(5, 4), 0, "sisi kanan harus terisi");
    }

    /// Spasi tetap tidak menggambar apa pun, termasuk kotak pengganti.
    #[test]
    fn spasi_tetap_kosong_walau_ada_kotak_pengganti() {
        let mut b = bitmap(40, 20);
        draw_text(&mut b, " ", 1, 1, 1, 1, 0xffff_ffff, false);
        assert_eq!(lit(&b), 0, "spasi tidak boleh jadi kotak");
    }

    #[test]
    fn skala_membesar_sebanding() {
        let mut kecil = bitmap(60, 40);
        draw_text(&mut kecil, "Aa", 1, 1, 1, 1, 0xffff_ffff, false);
        let mut besar = bitmap(60, 40);
        draw_text(&mut besar, "Aa", 1, 1, 3, 3, 0xffff_ffff, false);
        assert!(lit(&besar) > lit(&kecil) * 4, "skala 3 harus jauh lebih banyak piksel");
    }

    #[test]
    fn glyph_dalam_batas_tabel() {
        for c in 32u8..=126 {
            assert!(glyph(c as char).is_some(), "kode {c} harus punya glyph");
        }
        assert!(glyph('漢').is_none());
    }
}
