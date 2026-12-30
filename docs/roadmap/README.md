# Roadmap — Jalur Evolusi AlurStudio

Status: active

Memetakan tahapan pengembangan fitur dan jalur evolusi arsitektur AlurStudio yang saat ini berada di **Tingkat 4 (Modular Multi-Crate Application — 5 crate aktif)** menuju **Tingkat 5 (Large-Scale, Plugin Architecture)**. Lihat [overview.md](../architecture/overview.md) dan [architecture/README.md](../architecture/README.md) untuk peta arsitektur lengkap.

## Fase Saat Ini — Tingkat 4 (Aktif)

- **5 Crate Aktif di `Cargo.toml`**:
  - `crates/capcut-core` — fondasi domain murni (`0` dependensi internal/eksternal).
  - `crates/timeline` ([README.md](../../crates/timeline/README.md)) — model timeline non-destruktif, evaluator, persistensi proyek, katalog fitur, dan algoritma domain bebas-UI.
  - `crates/media` ([README.md](../../crates/media/README.md)) — probing pure-Rust/FFmpeg, decode, scrub cache, seek worker, dan video slot.
  - `crates/audio` ([README.md](../../crates/audio/README.md)) — lookahead limiter DSP, metering `dBToRatio`, waveform 2100 Hz, mixer stereo multi-track, dan playback/scrub.
  - `crates/capcut-app` — shell aplikasi desktop native (`alurstudio`, `egui`/`eframe`).
- **Fokus Penguatan Berjalan**:
  - Paritas fitur editor desktop Windows (timeline, inspector, audio, teks/caption, task center, ekspor).
  - Stabilitas lintas platform 0 warning & cakupan unit test edge-case pada 4 crate inti bebas-UI (panduan uji di [guides/README.md](../guides/README.md)).

## Fase Berikutnya — Menuju Tingkat 5 (Terencana)

Crate berikut berstatus `planned` (kerangka `README.md` saja, belum masuk `Cargo.toml`) dan diaktifkan bertahap saat pemicu arsitektur terpenuhi:

- **Engine Terpisah**: `crates/render` ([README.md](../../crates/render/README.md)), `crates/effects` ([README.md](../../crates/effects/README.md)), dan `crates/text` ([README.md](../../crates/text/README.md)).
- **Pipeline & Persistensi Terpisah**: `crates/project` ([README.md](../../crates/project/README.md)) dan `crates/export` ([README.md](../../crates/export/README.md)).
- **Ekosistem Plugin & Headless CLI**: `crates/plugin-api` ([README.md](../../crates/plugin-api/README.md)) untuk kontrak ekstensi pihak ketiga stabil, serta `crates/cli` ([README.md](../../crates/cli/README.md)) untuk validasi/batch render tanpa GUI.
- **Migrasi Penamaan Terpisah**: penyelarasan prefix crate `capcut-` ke `alur-` setelah batas modul stabil.
