<img src="docs/logo/logo-terang.png" alt="wemeet.bot" width="260">

Catatan rapat AI untuk Windows, tanpa bot di panggilan. wemeet.bot merekam rapat online (Zoom, Google Meet, Teams) dari mikrofon dan audio sistem, atau rapat tatap muka dari satu mikrofon. Transkripsi berjalan di komputer sendiri dengan Whisper. Rapat boleh berbahasa campuran, tetapi ringkasannya selalu dalam bahasa Indonesia.

## Fitur

- **Rekam**: rapat online (jalur Saya dan Mereka) atau tatap muka, dengan tujuan rekaman: rapat, belajar, seminar, wawancara, atau umum. Mikrofon bisa dimatikan kapan saja.
- **Transkrip**: Whisper lokal dengan deteksi bahasa per potongan. Mode Teliti (bawaan) atau Cepat. GPU dipakai lewat Vulkan bila tersedia. Model diunduh dari dalam aplikasi (Pengaturan > Transkripsi), bisa dilanjutkan bila terputus, dan foldernya bisa dipilih, misalnya di drive D.
- **Ringkasan dan Rangkuman lengkap**: disusun sesuai tujuan rekaman, bisa diunduh sebagai PDF. Catatan pribadi dan tanda momen dari saat merekam ikut dipertimbangkan.
- **Tanya rapat ini**: jawaban dengan tombol waktu ke bagian audio yang dirujuk.
- **Penyedia AI**: Groq, Gemini, OpenRouter, Cerebras, Claude, API kompatibel OpenAI, dan Ollama. Satu key bisa dipakai untuk beberapa model, dan tiap tugas punya urutan utama dan cadangan sendiri.
- **Impor** audio atau video (WAV, MP3, M4A, AAC, FLAC, OGG, MP4, MKV, WebM).
- **Aman**: key API disimpan di Windows Credential Manager, bukan di berkas. Rekaman ditulis bertahap sehingga bisa dipulihkan bila aplikasi tertutup mendadak. Setiap pengiriman ke luar komputer tercatat di log.

Belum ada: hapus otomatis audio lama dan tanda tangan kode untuk installer.

## Kebutuhan membangun

| Alat | Pasang dengan |
|---|---|
| Rust | `rustup update` |
| Visual Studio Build Tools (*Desktop development with C++*) | Installer Visual Studio |
| CMake | `winget install Kitware.CMake` |
| LLVM | `winget install LLVM.LLVM` |
| Git | `winget install Git.Git` |
| Vulkan SDK (opsional, untuk GPU) | https://vulkan.lunarg.com |
| Node.js (hanya bila tampilan di `ui` diubah) | `winget install OpenJS.NodeJS.LTS` |

Buka terminal baru setelah memasang.

## Menjalankan

wemeet.bot memakai whisper.cpp 1.9.6 dari `third_party\whisper.cpp`; versi bawaan crate `whisper-rs` jauh lebih lambat di Windows. Sekali saja:

```
git clone --depth 1 --branch v1.9.6 https://github.com/ggml-org/whisper.cpp third_party\whisper.cpp
```

Lalu dari folder proyek:

```
set "LIBCLANG_PATH=C:\Program Files\LLVM\bin"
cargo run --release -p wemeet
```

Tambahkan `--features vulkan` untuk transkripsi dengan GPU (Vulkan SDK harus terpasang). Kompilasi pertama butuh beberapa menit. Folder whisper.cpp lain bisa dipakai dengan `set WHISPER_CPP_DIR=D:\path\ke\whisper.cpp`.

Saat pertama dibuka tanpa model, aplikasi menawarkan mengunduhnya. Model juga bisa ditaruh manual (`.bin`) di folder `models`, atau di folder yang diatur lewat `WEMEET_MODELS`. Model yang disarankan: `ggml-large-v3-turbo-q5_0.bin` dengan GPU, `ggml-medium-q5_0.bin` tanpa GPU.

Variabel lingkungan opsional: `WEMEET_MODELS` (folder model), `WEMEET_RAPAT` (folder rapat, bawaannya `Dokumen\wemeet.bot\Rapat`), `WEMEET_CONFIG` (folder pengaturan).

## Membuat installer

```
cargo install tauri-cli --version "^2" --locked
cargo tauri build
```

Untuk versi dengan GPU, salin `vulkan-1.dll` dari `%VULKAN_SDK%\Bin` ke `src-tauri\vulkan`, lalu:

```
cargo tauri build --features vulkan --config src-tauri\tauri.vulkan.conf.json
```

`vulkan-1.dll` ikut terpasang di sebelah aplikasi, jadi Vulkan SDK hanya dibutuhkan di komputer pembuat; pengguna cukup memiliki driver GPU. Pemasang meminta folder tujuan, sehingga aplikasi bisa dipasang di drive lain; model, rekaman, dan pengaturan disimpan di subfolder `data` di dalam folder pemasangan, jadi semuanya satu folder. Folder `data` tidak ikut terhapus saat aplikasi dicopot. Saat dijalankan dari kode (`cargo run`), data tetap di lokasi bawaan Windows. Hasilnya `target\release\bundle\nsis\wemeet.bot_<versi>_x64-setup.exe`, dipasang per pengguna tanpa hak administrator. Installer belum ditandatangani, jadi SmartScreen menampilkan peringatan: pilih *More info*, lalu *Run anyway*.

Di komputer pengguna dibutuhkan Windows 10 atau 11 (64-bit). Pemasang memeriksa Microsoft Visual C++ Redistributable 2015-2022 (x64) dan mengunduhnya bila belum ada, sedangkan WebView2 ditangani oleh pemasang Tauri. Keduanya butuh internet saat pemasangan, dan Windows bisa meminta izin administrator untuk paket itu.

## Tampilan

Aplikasi memakai `ui\dist\index.html` yang sudah tersusun, jadi Node.js tidak diperlukan untuk menjalankan atau membangun. Setelah mengubah berkas di `ui\src`:

```
cd ui
npm ci
node build.mjs
```

## Struktur

```
crates/wemeet-core    Inti: audio, transkripsi, bahasa, ringkasan
crates/wemeet-probe   Alat uji transkripsi dari terminal
src-tauri             Aplikasi desktop (Tauri 2) dan pengaturan installer
ui                    Tampilan: src (sumber) dan dist (hasil susun)
vendor                whisper-rs-sys yang diarahkan ke whisper.cpp 1.9.6
```

## Tes

```
cargo test -p wemeet-core --features audio,whisper
cargo test -p wemeet
cargo clippy --workspace --all-targets
```
