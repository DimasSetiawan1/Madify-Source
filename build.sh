#!/usr/bin/env bash
# Bangun Madify untuk Windows atau Linux dari satu perintah.
#
#   ./build.sh                 # target = OS tempat kamu menjalankannya
#   ./build.sh windows         # build Windows (Madify.exe ke dist/)
#   ./build.sh linux           # build Linux (madify ke dist/)
#   ./build.sh linux -t        # jalankan test dulu, baru build
#
# Cross-build butuh target rustup terpasang, misalnya:
#   rustup target add x86_64-unknown-linux-gnu
#   rustup target add x86_64-pc-windows-msvc
set -euo pipefail

cd "$(dirname "$0")"

# OS tempat skrip ini jalan, dipakai sebagai target bawaan.
case "$(uname -s)" in
    MINGW*|MSYS*|CYGWIN*) HOST=windows ;;
    Linux*) HOST=linux ;;
    *) echo "OS tidak dikenal: $(uname -s)" >&2; exit 1 ;;
esac

TARGET=$HOST
TEST=0
for arg in "$@"; do
    case "$arg" in
        windows|linux) TARGET=$arg ;;
        -t|--test)     TEST=1 ;;
        -h|--help)     sed -n '3,11p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
        *) echo "argumen tidak dikenal: $arg" >&2; exit 1 ;;
    esac
done

# Triple per target. Nama file hasil juga beda: .exe vs tanpa ekstensi.
# Linux dari Windows memakai musl, bukan GNU: musl membawa libc sendiri di dalam
# `rustlib/.../self-contained` dan bisa di-link oleh rust-lld bawaan rustup, jadi
# ELF tetap bisa dibuat tanpa memasang linker GNU. Hasilnya statis, bisa langsung
# dijalankan di distro Linux mana pun.
#
# Nama hasil Linux sengaja `madify-linux`, bukan `madify`: di MSYS/git-bash, `cp`
# menambahkan akhiran `.exe` saat membuka nama tanpa ekstensi, lalu mencocokkannya
# tanpa peduli huruf besar/kecil. Akibatnya `cp ... dist/madify` menimpa
# `dist/Madify.exe` dan artefak Windows hilang. Nama yang tidak bertabrakan
# menghindari jebakan itu seluruhnya.
case "$TARGET" in
    windows) TRIPLE=x86_64-pc-windows-msvc; ARTIFACT=madify.exe; OUT=Madify.exe ;;
    linux)
        if [ "$HOST" = windows ]; then
            TRIPLE=x86_64-unknown-linux-musl
        else
            TRIPLE=x86_64-unknown-linux-gnu
        fi
        ARTIFACT=madify; OUT=madify-linux ;;
esac

# Build native tidak perlu --target; sekaligus menghindari folder target terpisah.
EXTRA=()
if [ "$TARGET" != "$HOST" ]; then
    if ! rustup target list --installed | grep -qx "$TRIPLE"; then
        echo "Target $TRIPLE belum terpasang. Jalankan: rustup target add $TRIPLE" >&2
        exit 1
    fi
    EXTRA=(--target "$TRIPLE")
fi
BUILD_ARGS=(--release -p madify "${EXTRA[@]}")
SETUP_ARGS=(--release -p madify-setup "${EXTRA[@]}")

# Nama folder lokal jangan sampai bocor ke biner rilis. crt-static hanya relevan
# untuk Windows: Windows bersih belum punya vcruntime140.dll, sedangkan ucrt sudah ada.
# Di git-bash/MSYS, `pwd` memberi path gaya Unix yang tidak dimengerti rustc native,
# jadi pakai `pwd -W` (path Windows) bila tersedia.
HERE=$(pwd -W 2>/dev/null || pwd)
CARGO_HOME_DIR=${CARGO_HOME:-$HOME/.cargo}
if command -v cygpath >/dev/null 2>&1; then
    CARGO_HOME_DIR=$(cygpath -m "$CARGO_HOME_DIR" 2>/dev/null || echo "$CARGO_HOME_DIR")
fi
REMAPPED="--remap-path-prefix=$CARGO_HOME_DIR=cargo --remap-path-prefix=$HERE=madify"
if [ "$TARGET" = windows ]; then
    export RUSTFLAGS="-C target-feature=+crt-static -C link-arg=/NODEFAULTLIB:libucrt.lib -C link-arg=/DEFAULTLIB:ucrt.lib $REMAPPED"
elif [ "$TARGET" = linux ] && [ "$HOST" = windows ]; then
    # rust-lld ada di dalam toolchain rustup, jadi tidak butuh `cc` di PATH.
    export RUSTFLAGS="-C linker=rust-lld -C target-feature=+crt-static $REMAPPED"
else
    export RUSTFLAGS="$REMAPPED"
fi

mkdir -p dist
if [ "$TEST" -eq 1 ]; then
    echo "== test ($TARGET) =="
    if [ "$TARGET" = "$HOST" ]; then
        cargo test "${BUILD_ARGS[@]}"
    else
        # Cross-build: `cargo test` tidak bisa menjalankan ELF Linux di Windows
        # ("%1 is not a valid Win32 application"). Kompilasi dulu test-nya, lalu
        # jalankan tiap biner test lewat WSL. Tiap biner dicetak oleh `--no-run`;
        # baris "Executable ..." memberi jalur Windows yang dikonversi ke /mnt/<drive>/.
        LOG=$(mktemp)
        cargo test "${BUILD_ARGS[@]}" --no-run 2>&1 | tee "$LOG"
        if ! command -v wsl >/dev/null 2>&1; then
            echo "Test hasil cross-build hanya bisa dijalankan di Linux; install WSL atau jalankan ./build.sh di Linux." >&2
            rm -f "$LOG"
            exit 1
        fi
        RAN=0
        # Daftar biner dibaca dulu ke berkas: `wsl` ikut membaca stdin, jadi kalau
        # daftarnya dialirkan lewat pipe/process substitution, entri berikutnya
        # hilang dan hanya biner pertama yang benar-benar dijalankan.
        sed -n 's/^ *Executable .*(\(.*\))$/\1/p' "$LOG" | tr '\\' '/' > "$LOG.bins"
        while IFS= read -r exe; do
            # Jalurnya bisa absolut (E:\..) atau relatif (target\..); samakan dulu
            # ke absolut, baru ubah ke gaya WSL (/mnt/e/..).
            case "$exe" in
                [A-Za-z]:*) abs="$exe" ;;
                *) abs="$HERE\\$exe" ;;
            esac
            drive=$(printf '%s' "$abs" | cut -c1 | tr 'A-Z' 'a-z')
            rest=$(printf '%s' "$abs" | cut -c3- | tr '\\' '/')
            wsl -d "${MADIFY_WSL_DISTRO:-Debian}" -- "/mnt/$drive$rest" < /dev/null || { rm -f "$LOG" "$LOG.bins"; exit 1; }
            RAN=$((RAN + 1))
        done < "$LOG.bins"
        rm -f "$LOG" "$LOG.bins"
        if [ "$RAN" -eq 0 ]; then
            echo "Tidak ada biner test yang ditemukan; test tidak benar-benar dijalankan." >&2
            exit 1
        fi
    fi
fi

echo "== build ($TARGET) =="
cargo build "${BUILD_ARGS[@]}"

# Cari biner hasil build: ada di target/<triple>/release atau target/release.
if [ "$TARGET" = "$HOST" ]; then
    SRC="target/release/$ARTIFACT"
else
    SRC="target/$TRIPLE/release/$ARTIFACT"
fi
if [ ! -f "$SRC" ]; then
    echo "Hasil build tidak ditemukan: $SRC" >&2
    exit 1
fi
cp -f "$SRC" "dist/$OUT"
chmod +x "dist/$OUT" 2>/dev/null || true

# Pastikan salinan benar-benar ada dan utuh. Tanpa pemeriksaan ini, kegagalan
# salin di filesystem yang tidak peka huruf besar/kecil bisa lolos diam-diam.
if [ ! -f "dist/$OUT" ] || [ "$(wc -c < "dist/$OUT")" -ne "$(wc -c < "$SRC")" ]; then
    echo "Gagal menyalin hasil build ke dist/$OUT" >&2
    exit 1
fi

# Installer hanya ada untuk Windows, dan ia menanam dist/Madify.exe, jadi dibangun terakhir.
if [ "$TARGET" = windows ]; then
    echo "== installer =="
    cargo build "${SETUP_ARGS[@]}"
    if [ "$TARGET" = "$HOST" ]; then
        cp -f target/release/madify-setup.exe dist/Madify-Setup.exe
    else
        cp -f "target/$TRIPLE/release/madify-setup.exe" dist/Madify-Setup.exe
    fi
fi

echo "== hasil =="
ls -l dist/ | sed 's/^/  /'
