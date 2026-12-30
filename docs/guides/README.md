# Guides — Panduan Build & Test AlurStudio

Status: active

Panduan ringkas untuk setup lingkungan lokal, kompilasi, dan pengujian AlurStudio baik untuk workspace penuh di Windows maupun 4 crate domain/engine bebas-UI di lingkungan non-Windows (Linux/macOS).

---

## 1. Prasyarat

- **Toolchain Rust (Edition 2024)**:
  - **Workspace penuh** (termasuk `crates/capcut-app` dengan `eframe`/`egui 0.38`): memerlukan **`rustc >= 1.95`** (disarankan via `rustup`).
  - **4 crate inti bebas-UI** (`capcut-core`, `timeline`, `media`, `audio`): tidak bergantung pada `eframe`/`egui` sehingga dapat dikompilasi dan diuji tanpa toolchain terbaru (terverifikasi pada `rustc 1.93.1+`).
- **FFmpeg & FFprobe** di `PATH`: diperlukan saat runtime decode/ekspor media serta pengujian filter `-af` di `crates/audio`.

---

## 2. Build & Test Workspace Penuh (Windows — Target Utama Desktop)

Jalankan perintah berikut dari root repositori menggunakan PowerShell:

```powershell
# Verifikasi kompilasi, target test, dan seluruh unit test (0 warning)
$env:RUSTFLAGS = "-D warnings"
cargo check --workspace
cargo check --workspace --tests
cargo test --workspace

# (Opsional) Clippy pada seluruh target
cargo clippy --workspace --all-targets
```

Menjalankan aplikasi desktop (`alurstudio`) atau membuat binary rilis:

```powershell
# Mode pengembangan
cargo run -p capcut-desktop-app --bin alurstudio

# Mode rilis (LTO thin + strip symbols sesuai Cargo.toml)
cargo build --release -p capcut-desktop-app --bin alurstudio
```

---

## 3. Verifikasi 4 Crate Inti di Non-Windows (Linux / macOS)

Keempat crate bebas-UI (`capcut-core`, `timeline`, `media`, `audio`) mengisolasi kode khusus Windows (seperti `winmm` di `crates/audio` dan `CREATE_NO_WINDOW` di `crates/media`) di balik `#[cfg(target_os = "windows")]`, sehingga dapat dikembangkan dan diuji cepat di Linux/macOS dengan **0 warning**:

```bash
# Cek kompilasi + target test + seluruh unit test 4 crate inti (0 warning)
RUSTFLAGS="-D warnings" cargo check -p capcut-core -p timeline -p media -p audio
RUSTFLAGS="-D warnings" cargo check -p capcut-core -p timeline -p media -p audio --tests
RUSTFLAGS="-D warnings" cargo test -p capcut-core -p timeline -p media -p audio
```

Verifikasi cepat per crate saat mengerjakan PR terfokus:

```bash
RUSTFLAGS="-D warnings" cargo test -p capcut-core
RUSTFLAGS="-D warnings" cargo test -p timeline
RUSTFLAGS="-D warnings" cargo test -p media
RUSTFLAGS="-D warnings" cargo test -p audio
```

> **Catatan `--workspace` di non-Windows**: Untuk menjalankan `cargo check --workspace` (termasuk `crates/capcut-app`) di Linux/macOS, pastikan toolchain aktif minimal **`rustc >= 1.95`** (syarat `eframe`/`egui 0.38`) serta pustaka grafis/windowing OS yang dibutuhkan `eframe`/`glow` tersedia.

---

## 4. Checklist Singkat Sebelum Membuka Pull Request

- Mulai dari branch baru di atas `origin/main` terbaru dan jaga 1 PR = 1 perubahan kecil yang fokus.
- Jaga arah dependensi satu arah (`capcut-app -> crate fitur -> capcut-core`; lihat [overview.md](../architecture/overview.md)).
- Jangan mengubah `Cargo.toml`/`Cargo.lock` atau menambah dependensi baru tanpa persetujuan ruang lingkup tugas.
- Pastikan `cargo check` dan `cargo test` lolos **0 error, 0 warning**.
