<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/logo-white.png">
    <img src="docs/images/logo.png" alt="Flux" width="460">
  </picture>
</p>

<p align="center">
  File manager terminal yang modern, ringan, dan mengutamakan keyboard untuk Linux, ditulis dengan Rust.
</p>

<p align="center">
  <a href="README.md">English</a> ·
  <a href="README.id.md"><b>Bahasa Indonesia</b></a>
</p>

<p align="center">
  <img alt="Lisensi: MIT" src="https://img.shields.io/badge/license-MIT-blue">
  <img alt="Rust 1.85+" src="https://img.shields.io/badge/rust-1.85%2B-orange">
  <img alt="Platform: Linux" src="https://img.shields.io/badge/platform-linux-lightgrey">
</p>

---

## Demo

<p align="center">
  <a href="docs/videos/demo.mp4">
    <img src="docs/images/screenshot-main.png" width="860" alt="Demo Flux: klik untuk memutar video">
  </a>
</p>
<p align="center"><em>Klik gambar di atas untuk memutar video demo.</em></p>

<p align="center">
  <img src="docs/images/screenshot-image-preview.png" width="860" alt="Flux menampilkan preview gambar langsung di terminal">
</p>

## Fitur

- **Tiga kolom**: direktori induk, direktori saat ini, dan preview langsung. Tata letak menyesuaikan
  ukuran terminal: di bawah 100 kolom kolom induk disembunyikan, di bawah 60 kolom preview
  disembunyikan, dan di bawah 40x8 muncul pesan "terminal too small" sebagai ganti tampilan yang rusak.
- **Preview kode dengan syntax highlighting** untuk Rust, Python, JavaScript/TypeScript, PHP
  (termasuk Blade), HTML/XML, CSS, JSON, TOML/INI/.env, YAML, Markdown, shell/Dockerfile, C/C++, Go,
  Java/Kotlin/C#, SQL, dan Lua. Warnanya mengikuti tema yang aktif.
- **Gambar langsung di terminal**: PNG, JPEG, GIF (frame pertama), WebP, dan BMP, dengan rotasi EXIF
  diterapkan. Memakai protokol Kitty, iTerm2, atau Sixel jika terminalmu mendukung, dan blok warna
  setengah-sel (jalan di terminal truecolor apa pun) jika tidak. Decode berjalan di thread terpisah.
- **Ikon** untuk file dan folder (Nerd Font), berwarna sesuai bahasa dan jenis file.
- **Lebar kolom bisa diatur**: lewat keyboard (`<` `>` `{` `}`) atau drag garis tepi kolom dengan mouse.
- **Operasi file yang aman**: copy, move, rename, delete, file baru, direktori baru. Tidak ada yang
  ditimpa diam-diam, penghapusan butuh konfirmasi, symlink tidak pernah diikuti saat copy atau
  delete, dan root filesystem serta home directory tidak bisa dihapus.
- **Bulk rename** dengan preview *lama → baru* secara langsung. Nama bentrok atau tidak valid
  menahan operasi sebelum ada file yang disentuh.
- **Pencarian langsung**: filter tanpa membedakan huruf besar/kecil, hasil cocok disorot.
- **Status Git** (`M` `A` `D` `R` `?` `U`) per file, tanda `•` untuk direktori yang berisi perubahan, dan
  nama branch. Query Git jalan di thread terpisah, jadi navigasi tidak pernah menunggu Git.
- **Bookmark** (tersimpan) dan **tab** (maksimal 9, masing-masing punya direktori, kursor, seleksi, dan urutan sendiri).
- **Buka dengan aplikasi default** (`o`, lewat `xdg-open`, tanpa shell).
- **Tiga tema**, dipilih lewat command line: *Modern Minimal*, *Nordic Dark*, *Cyberpunk*.
- Terminal dipulihkan saat keluar, saat error, dan saat panic.

## Tema

| Modern Minimal | Nordic Dark | Cyberpunk |
|:---:|:---:|:---:|
| <img src="docs/images/theme-modern-minimal.png" alt="Modern Minimal"> | <img src="docs/images/theme-nordic-dark.png" alt="Nordic Dark"> | <img src="docs/images/theme-cyberpunk.png" alt="Cyberpunk"> |
| charcoal netral, aksen pasir, border polos | biru tua, aksen frost, border membulat | ungu-hitam, magenta dan cyan, border ganda |

## Kebutuhan

- Linux
- Terminal dengan warna 24-bit (kitty, alacritty, wezterm, foot, GNOME Terminal, Konsole, iTerm2, ...)
- [Nerd Font](https://www.nerdfonts.com) agar ikon tampil (atau set `icons = false`)
- Opsional: `git` (status Git) dan `xdg-open` (tombol `o`)
- Untuk build: Rust 1.85 atau lebih baru, dari <https://rustup.rs>

## Instalasi

```bash
git clone https://github.com/YOUR-USERNAME/flux.git
cd flux
./install.sh                 # build lalu pasang ke ~/.local/bin/flux
# untuk seluruh sistem: PREFIX=/usr/local sudo -E ./install.sh
```

Atau hanya dengan Cargo:

```bash
cargo install --path .       # terpasang di ~/.cargo/bin/flux
```

Pastikan folder tujuan instalasi ada di `PATH`.

## Penggunaan

```bash
flux                          # buka direktori saat ini dengan tema dari config
flux "Nordic Dark"            # pilih tema untuk sesi ini
flux Cyberpunk                # nama tema tidak membedakan huruf besar/kecil
flux nordic dark              # tanda kutip boleh dihilangkan
flux --dir ~/projects         # buka direktori tertentu
flux --list-themes            # tampilkan daftar tema
flux -h                       # semua yang bisa dilakukan Flux: opsi, tema, semua shortcut, file
```

Tema yang tidak dikenal menampilkan pesan error beserta daftar tema yang tersedia. Tema dari command
line hanya berlaku untuk sesi itu dan tidak mengubah config. Tekan `T` di dalam Flux untuk berganti tema.

## Shortcut keyboard

Tekan `?` di dalam Flux untuk daftar yang sama.

| Tombol | Fungsi |
|---|---|
| `↑` / `k`, `↓` / `j` | Pindahkan kursor |
| `Enter` / `l` / `→` | Buka direktori (pada file: fokus ke preview) |
| `Backspace` / `h` / `←` | Ke direktori induk |
| `Home` / `g`, `End` / `G` | Item pertama / terakhir |
| `PgUp` / `PgDn` | Pindah satu halaman |
| `Tab` | Fokus ke panel preview dan kembali (scroll dengan `↑↓`, `PgUp`, `PgDn`) |
| `Space` | Pilih item lalu turun satu baris |
| `a` | Pilih semua / batalkan semua |
| `/` | Cari (`Enter` mempertahankan filter, `Esc` menghapusnya) |
| `Esc` | Hapus pencarian, lalu hapus seleksi |
| `c` / `m` | Salin / pindahkan seleksi (atau item di kursor) ke clipboard |
| `p` | Tempel isi clipboard ke direktori saat ini |
| `r` | Ganti nama item di kursor |
| `R` | Bulk rename item yang dipilih |
| `d` / `Delete` | Hapus seleksi (atau item) setelah konfirmasi (`y` untuk setuju) |
| `n` / `N` | File baru / direktori baru |
| `o` | Buka item dengan aplikasi default |
| `.` | Tampilkan / sembunyikan file tersembunyi |
| `s` / `S` | Ganti kunci urutan (nama, ukuran, waktu ubah) / balik urutan |
| `T` | Ganti tema (hanya sesi ini) |
| `i` / `I` | Ikon nyala/mati / ganti protokol gambar (kitty, iterm2, sixel, halfblocks, off) |
| `<` / `>` | Persempit / perlebar kolom files (sisanya untuk preview) |
| `{` / `}` | Persempit / perlebar kolom parent |
| `=` | Kembalikan lebar kolom ke bawaan |
| `F5` / `Ctrl+R` | Muat ulang direktori |
| `Ctrl+T` / `Ctrl+W` | Tab baru / tutup tab |
| `]` / `[` | Tab berikutnya / sebelumnya |
| `b` | Buka bookmark (`Enter` pergi, `a` tambah yang sekarang, `d` hapus) |
| `B` | Bookmark direktori saat ini |
| `?` | Bantuan |
| `q` / `Ctrl+C` | Keluar |
| Mouse | Drag garis tepi kolom untuk mengubah lebar; klik memilih item; scroll menggulung daftar atau preview |

**Copy dan move** bekerja dua langkah, seperti clipboard: tekan `c` atau `m`, pindah ke folder tujuan,
lalu tekan `p`. Menempel di folder yang sama dengan sumbernya membuat `nama copy`, `nama copy 2`, dan
seterusnya. Pada kasus lain, tujuan yang sudah ada tidak pernah diganti: item dilewati dan alasannya ditampilkan.

### Bulk rename

Pilih file dengan `Space` (atau `a`), tekan `R`, lalu isi dua kolom (`Tab` untuk berpindah):

- **Find** terisi: setiap kemunculan teks itu di nama file diganti dengan **Replace**.
- **Find** kosong: **Replace** menjadi seluruh nama baru.
- **Replace** mengenali `{n}` (penghitung mulai dari 1), `{n:3}` (diberi nol di depan), `{name}`
  (nama tanpa ekstensi), dan `{ext}` (ekstensi tanpa titik).

Contoh: Find kosong, Replace `foto_{n:3}.{ext}` menghasilkan `foto_001.jpg`, `foto_002.jpg`, ...
Dialog menampilkan `lama → baru` saat kamu mengetik. Item yang bentrok atau tidak valid ditandai,
dan `Enter` menolak menerapkan sampai semuanya diperbaiki.

## Preview gambar

Flux memilih metode otomatis; tekan `I` untuk mencoba metode lain, atau atur `image_protocol` di config.

| Metode | Dipakai untuk |
|---|---|
| `kitty` | kitty, Ghostty |
| `iterm2` | WezTerm, iTerm2 |
| `sixel` | foot, xterm, mlterm |
| `halfblocks` | selain itu (Alacritty, GNOME Terminal, tmux, ...) |
| `none` | mematikan preview gambar |

## Konfigurasi

`~/.config/flux/config.toml` (atau `$XDG_CONFIG_HOME/flux/config.toml`; `FLUX_CONFIG_DIR` mengganti
direktorinya). File dibuat dengan nilai bawaan berikut jika belum ada:

```toml
[general]
default_theme = "Modern Minimal"   # "Modern Minimal", "Nordic Dark" atau "Cyberpunk"
show_hidden = false
opener = "xdg-open"                # program untuk tombol `o`: <opener> <path>, tanpa shell

[interface]
show_preview = true
show_git_status = true
icons = true                       # ikon Nerd Font
mouse = true                       # drag border, klik, scroll (Shift+drag tetap bisa memilih teks)
image_protocol = "auto"            # "auto", "kitty", "iterm2", "sixel", "halfblocks" atau "none"
```

Kunci yang hilang memakai nilai bawaan. File rusak, tipe nilai salah, atau nilai tidak dikenal
menampilkan peringatan di status bar dan Flux lanjut dengan nilai bawaan. **Flux tidak pernah
menulis ulang file config yang sudah ada.** Bookmark disimpan di sebelahnya, di `bookmarks.toml`.

## Arsitektur

```text
src/
├── main.rs        setup/pemulihan terminal, panic hook, event loop
├── lib.rs         library crate (dipakai binary dan tes)
├── cli.rs         argumen Clap dan teks -h
├── config.rs      config.toml dan bookmarks.toml
├── app.rs         state aplikasi dan operasinya (tanpa rendering)
├── input.rs       penanganan keyboard dan mouse; sumber tunggal tabel bantuan
├── icons.rs       tabel ikon Nerd Font
├── opener.rs      peluncur xdg-open terpisah (tanpa shell)
├── media/         decode gambar; encoder half-block, Kitty, iTerm2, dan Sixel
├── theme/         struct tema dan satu file per tema
├── filesystem/    navigasi, operasi, preview, syntax highlighting, pencarian, bulk rename
├── git/           status git lewat CLI git di thread terpisah
└── ui/            layout, panel, dialog, header/status/footer, helper teks
tests/             filesystem, app (lewat keyboard), rendering UI, gambar, tema, config, git
docs/              gambar dan video untuk README ini
```

Rendering adalah fungsi murni dari state aplikasi, logika filesystem tidak menyentuh UI, dan tema
hanya berisi warna: menambah tema cukup satu file baru di `src/theme/` dan satu baris di `Theme::all()`.

## Performa

Diukur pada build release di pseudo-terminal dengan direktori berisi 300 file: pemakaian CPU saat
idle 0,000 detik selama 6 detik (termasuk saat ada gambar di layar) dan memori sekitar 4–5 MB.
Event loop menunggu input dan hanya bangun untuk input, perubahan ukuran, query Git atau decode gambar
yang tertunda, dan pesan status yang kedaluwarsa. Direktori dipindai sekali per navigasi, preview
di-cache dan dibatasi 64 KiB, dan hanya baris yang terlihat yang dibangun. Angka ini berasal dari satu
mesin; ukur sendiri di mesinmu jika penting.

## Batasan yang diketahui

- Waktu ditampilkan dalam UTC (pustaka standar tidak punya dukungan zona waktu).
- Penghapusan bersifat permanen; belum ada integrasi tempat sampah.
- Bulk rename menolak rantai dan tukar-nama (mengganti `a` menjadi nama file lain yang juga dipilih).
- Pencarian memfilter berdasarkan nama di direktori saat ini saja (tidak rekursif).
- Syntax highlighting adalah tokenizer sederhana per baris, bukan parser penuh, sehingga konstruksi
  yang tidak lazim (template bersarang, heredoc) bisa salah warna.
- Gambar: SVG, AVIF, HEIC, dan TIFF tidak didekode; GIF animasi hanya menampilkan frame pertama;
  file di atas 100 MiB tidak dipreview. Di dalam tmux gambar memakai half-block.
- Saat mouse aktif, memilih teks di terminal perlu menahan Shift (`mouse = false` untuk mematikan).
  Lebar kolom hanya berlaku per sesi dan tidak disimpan.
- Belum ada peluncur editor bawaan.

## Pemecahan masalah

- **Warna terlihat salah atau pudar**: terminal atau multiplexer tidak mengumumkan dukungan truecolor.
  Coba `export COLORTERM=truecolor`; di tmux tambahkan `set -ga terminal-overrides ",*256col*:Tc"`.
- **Kotak kosong sebagai ganti ikon**: pakai Nerd Font di terminalmu, atau matikan ikon dengan `i` / `icons = false`.
- **Gambar terlihat kasar atau tidak muncul**: Flux salah menebak terminalmu. Tekan `I` untuk berganti
  kitty / iterm2 / sixel / halfblocks / off, lalu simpan yang berhasil di `image_protocol`.
- **Gambar tertinggal di layar setelah ditinggalkan** (jarang, terminal Sixel/iTerm2): tekan `F5`.
- **Penanda Git tidak muncul**: cek `git --version`, pastikan direktori ada di dalam repositori, dan
  `show_git_status` bernilai `true`.
- **"Terminal too small"**: perbesar jendela minimal 40x8.
- **Peringatan config di status bar**: Flux memakai nilai bawaan; perbaiki file yang disebut di pesan.
  File itu tidak pernah diubah otomatis.
- **Terminal berantakan** setelah `SIGKILL`: jalankan `reset`. Keluar normal, error, dan panic
  memulihkan terminal secara otomatis.

## Pengembangan

```bash
cargo fmt --check
cargo clippy --all-targets --all-features
cargo test
cargo build --release
```

Rangkaian tes memakai direktori sementara untuk setiap tes filesystem dan merender UI asli ke
terminal di memori. Tes integrasi Git dilewati otomatis jika `git` tidak terpasang.

### Menambahkan screenshot dan video sendiri

Taruh screenshot di [`docs/images/`](docs/images) dan video di [`docs/videos/`](docs/videos) dengan
nama file yang tercantum di README masing-masing folder, lalu README ini otomatis memakainya.

## Lisensi

MIT, lihat [LICENSE](LICENSE).
