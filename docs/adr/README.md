# Architecture Decision Records (ADR)

Status: active

Menyimpan catatan keputusan arsitektur penting AlurStudio beserta konteks, alternatif yang dipertimbangkan, dan konsekuensinya pada fase **Tingkat 4 (5 crate aktif)** menuju **Tingkat 5 (plugin architecture)**.

## Keputusan Arsitektur Inti yang Berlaku

1. **Workspace 5 Crate Aktif & Dependensi Satu Arah**: `crates/capcut-app` → crate fitur (`crates/timeline`, `crates/media`, `crates/audio`) → `crates/capcut-core` (`0` dependensi internal/eksternal). Rincian peta crate dan grafik dependensi terdokumentasi di [overview.md](../architecture/overview.md).
2. **Isolasi Trait di Perbatasan Komponen**: komunikasi lintas crate menggunakan kontrak trait stabil (`TimelineEvaluator`, `EditCommand`, `MediaProbe`, `VideoDecoder`, `FrameCache`, `AudioEffect`, `AudioSink`, `AudioEngine`) agar implementasi backend OS/FFmpeg/GUI dapat diganti tanpa merusak domain inti.
3. **Disiplin Dependensi & Aktivasi Crate Bertahap**: crate `planned` tidak dimasukkan ke `Cargo.toml` sebelum implementasi nyatanya dimulai; penamaan `capcut-core`/`capcut-app` dipertahankan hingga migrasi prefix `alur-` dijalankan sebagai tugas terpisah.
4. **Kompatibilitas Lintas Platform untuk 4 Crate Bebas-UI**: kode khusus Windows (`winmm`, `CREATE_NO_WINDOW`, Win32 API) diproteksi `#[cfg(target_os = "windows")]` agar `capcut-core`, `timeline`, `media`, dan `audio` lolos kompilasi & pengujian dengan 0 warning di Linux/macOS (lihat [guides/README.md](../guides/README.md)).

## Konvensi Penulisan ADR Baru

- **Penamaan berkas**: `NNNN-judul-singkat.md` (mis. `0001-plugin-api-abi.md`).
- **Struktur minimal**: *Status*, *Konteks*, *Keputusan*, *Alternatif yang Dipertimbangkan*, dan *Konsekuensi*.
- **Pemicu ADR**: aktivasi crate `planned` baru ke `Cargo.toml`, perubahan kontrak trait lintas crate, penambahan dependensi eksternal signifikan, atau migrasi penamaan crate.
