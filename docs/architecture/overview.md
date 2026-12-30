# Arsitektur AlurStudio — Peta Crate & Arah Dependensi

Status: active

Dokumen ini memetakan seluruh crate aktif maupun terencana di repositori AlurStudio, batas tanggung jawabnya, serta aturan arah dependensi satu arah untuk mendukung pertumbuhan di **Tingkat 4** (modular multi-crate application) menuju **Tingkat 5** (large-scale, plugin architecture).

---

## 1. Peta Crate

### Crate Aktif (`members` di `Cargo.toml`)

| Crate | Status | Dependensi Internal | Tanggung Jawab |
|---|---|---|---|
| `crates/capcut-core` | `active` | *(tidak ada — 0 deps)* | Fondasi domain murni: identitas aplikasi (`AlurStudio`), token warna/tema (`LVColor`), metrik tata letak, navigasi, katalog *Voice filters* & *Voice characters*, serta DTO proyek/media/speed/transform bebas-UI. |
| `crates/timeline` | `active` | `capcut-core` | Model timeline non-destruktif bebas-UI: multi-track, clip, linkage, marker, evaluator (`TimelineEvaluator`), operasi edit undo/redo (`EditCommand`), `EditorWorkspaceState`, `project_store`, katalog fitur, serta modul domain (`auto_adjust`, `auto_removal`, `custom_removal`, `enhance_quality`, `stabilize`, `scene_detect`, `screen_record`). |
| `crates/media` | `active` | `capcut-core` | Engine media bebas-UI: `RgbaFrame`, `RepaintNotifier`, `ChildHandle`, trait `MediaProbe`/`VideoDecoder`/`FrameCache`, parser header murni (MP4/MOV, WAV, PNG/JPEG/BMP/WebP), decode FFmpeg & thumbnail, scrub frame cache, seek worker, dan video slot (termasuk *reverse playback windows*). |
| `crates/audio` | `active` | `capcut-core`, `media` | Engine audio bebas-UI: trait `AudioEngine`/`AudioSink`/`AudioEffect`, lookahead master limiter DSP & *scrub grain shaper*, VU metering `dBToRatio`, waveform peak folder 2100 Hz, mixer stereo multi-track (`Fill channel`), filter reader FFmpeg, dan playback/scrub audio. |
| `crates/capcut-app` | `active` | `capcut-core`, `timeline`, `media`, `audio` | Shell aplikasi desktop native (`alurstudio`), rendering UI (`egui`/`eframe`) modular (`editor/*`), adaptor GUI untuk `media`/`audio`, integrasi jendela OS, dan komposisi workspace. |

### Crate Terencana (Kerangka `README.md` saja, belum masuk `Cargo.toml`)

| Crate | Status | Lapisan | Tanggung Jawab Singkat |
|---|---|---|---|
| `crates/plugin-api` | `planned` | Kontrak | Trait stabil, manifest, versi ABI, dan batas sandbox plugin pihak ketiga. |
| `crates/text` | `planned` | Engine | Tata letak teks, font shaping, styling, subtitle/captions, dan animasi teks. |
| `crates/effects` | `planned` | Engine | Efek visual, color grading, transisi, masking, dan registri parameter efek. |
| `crates/render` | `planned` | Engine | Render graph DAG, GPU/CPU compositing, manajemen frame pool, dan sinkronisasi preview. |
| `crates/project` | `planned` | Persistensi | Skema berkas proyek berversi, serialisasi atomik, migrasi skema, dan autosave. |
| `crates/export` | `planned` | Pipeline | Orkestrasi render offline, encoding video/audio, muxing, preset ekspor, dan antrean job. |
| `crates/cli` | `planned` | Entrypoint | Antarmuka baris perintah headless untuk inspeksi, validasi, dan batch rendering tanpa GUI. |

---

## 2. Arah Dependensi (Satu Arah)

Dependensi wajib mengalir **dari lapisan atas ke lapisan bawah** (`app / cli -> fitur -> core`) dan **tidak pernah sebaliknya**.

```text
                +-----------------------------------------------+
                |               Lapisan Entrypoint              |
                |    capcut-app (GUI)          cli (Headless)   |
                +-------------------+-------------------+-------+
                                    |                   |
                                    v                   v
                +-----------------------------------------------+
                |               Lapisan Pipeline                |
                |             export            project         |
                +-------------------+-------------------+-------+
                                    |                   |
                                    v                   v
                +-----------------------------------------------+
                |            Lapisan Engine & Fitur             |
                |     render          audio          effects    |
                |     media           text           timeline   |
                +-------------------+---------------------------+
                                    |
                                    v
                +-----------------------------------------------+
                |           Lapisan Kontrak & Fondasi           |
                |      plugin-api (trait)   -->   capcut-core   |
                +-----------------------------------------------+
```

### Detail Aturan Dependensi

1. **`capcut-core` adalah akar (zero internal dependencies)**:
   - Tidak boleh bergantung pada `capcut-app`, `cli`, crate UI (`egui`/`eframe`), atau crate fitur mana pun.
2. **Grafik dependensi aktual (5 crate aktif di `Cargo.toml` saat ini)**:
   - `timeline` → `capcut-core`
   - `media` → `capcut-core`
   - `audio` → `capcut-core`, `media`
   - `capcut-app` → `capcut-core`, `timeline`, `media`, `audio`
3. **Target batas dependensi saat crate `planned` (Tingkat 5) diaktifkan**:
   - `plugin-api` → `capcut-core` (trait dan tipe DTO stabil untuk crate bawaan maupun plugin eksternal)
   - `text` → `capcut-core`
   - `effects` → `capcut-core`, `plugin-api`
   - `audio` → `capcut-core`, `media` (opsional `timeline` bila integrasi evaluasi audio dipindahkan)
   - `render` → `capcut-core`, `timeline`, `media`, `effects`, `text` (via trait)
   - `project` → `capcut-core`, `timeline`
   - `export` → `capcut-core`, `timeline`, `render`, `audio`, `media` (via trait)
4. **Entrypoint (`capcut-app` dan `cli`) bersifat komposisional**:
   - Menyambungkan implementasi konkret ke trait perbatasan (*dependency injection*).
   - `cli` **tidak boleh** bergantung pada `capcut-app` agar tetap dapat dijalankan headless di server/CI.

---

## 3. Batas Trait Antar Komponen

Untuk menjaga fleksibilitas pergantian backend (FFmpeg, `wgpu`, codec native OS, atau plugin WASM/FFI), setiap perbatasan crate wajib menggunakan trait:

| Perbatasan | Contoh Trait | Tujuan Isolasi |
|---|---|---|
| Media Decode/Encode | `MediaProbe`, `VideoDecoder`, `AudioDecoder`, `VideoEncoder`, `Muxer` | Memisahkan kontrak frame dari backend FFmpeg atau akselerasi hardware OS. |
| Rendering | `Renderer`, `RenderBackend`, `RenderTarget` | Memungkinkan GPU (`wgpu`) dan software fallback/golden test berjalan di bawah API yang sama. |
| Audio | `AudioEngine`, `AudioSink`, `AudioEffect` | Memisahkan DSP & mixing dari perangkat audio OS (WASAPI, CoreAudio, ALSA). |
| Efek & Plugin | `VisualEffect`, `TransitionProcessor`, `Plugin` | Menyamakan perlakuan efek bawaan dan plugin pihak ketiga. |
| Tipografi | `TextLayoutEngine`, `TextRasterizer` | Memisahkan shaping/layout teks dari renderer frame. |
| Persistensi | `ProjectStore`, `SchemaMigration` | Mendukung penyimpanan lokal maupun sinkronisasi cloud tanpa mengubah model timeline. |

---

## 4. Transisi Menuju Tingkat 4 & 5

- Penamaan crate aktif (`capcut-core`, `capcut-app`) dipertahankan selama fase kerangka ini; migrasi penamaan ke prefix `alur-` akan dijalankan sebagai tugas terpisah.
- Setiap crate `planned` baru hanya boleh ditambahkan ke `members` di `Cargo.toml` setelah implementasi nyatanya dimulai (bukan kerangka kosong), memenuhi pemicu pemecahan crate (ukuran/kompleksitas modul, kebutuhan pakai ulang lintas binary, isolasi dependensi berat/native, kematangan kontrak trait, stabilitas API plugin, atau waktu kompilasi inkremental — selaras panduan lokal `AGENTS.md` yang tidak dilacak di git), serta lolos `cargo check` dan unit test dengan 0 warning.
