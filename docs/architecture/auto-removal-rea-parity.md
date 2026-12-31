# Video > Remove BG > Auto removal — REA & Rust Anything Parity Architecture

Status: active

Dokumen ini mencatat arsitektur, kontrak domain, bukti REA (`CapCut Desktop 10.0.0.4298`), verifikasi `rust-anything`, serta pipeline neural video matting lokal untuk fitur **`Video > Remove BG > Auto removal`** di **AlurStudio**.

---

## 1. Bukti REA (`CapCut Desktop 10.0.0.4298`)

Diekstrak langsung dari `VECreator.dll` (`VideoMattingView` / `capcut_remove_bg_1.qml`) dan `Resources/po/en.po`:

| Elemen UI / Perilaku | Sumber CapCut 10.0 | Implementasi AlurStudio |
|---|---|---|
| Label baris & checkbox | `pc_new_remove_background_auto` = `"Auto removal"` + badge Pro diamond + tooltip `"Hide"` saat dicentang | `crates/capcut-app/src/video_inspector.rs` (`render_auto_removal_section`) |
| Progress inline | `capcut_remove_bg_1.qml:132-148`: `KPending` -> `"Queued for processing"`, `KRunning` -> `"Processing XX%"` (persentase bulat), `KFinished` -> `""` | `crates/timeline/src/auto_removal.rs` (`format_auto_removal_summary`) |
| Visibilitas sub-baris `Stroke ▾` | `capcut_remove_bg_1.qml:248`: `visible: root.enableMattingStroke && aiMattingGroup.checked` (tersembunyi saat `Auto removal` belum dicentang, muncul seketika saat dicentang) | `should_show_auto_removal_stroke` di `crates/timeline/src/auto_removal.rs` & `video_inspector.rs` |
| Header Player (`TaskCenterComboBox.qml`) | `"Applying 1 feature... ▾"` + dropdown `"Auto removal"` + progress ring + tombol batal `[×]`, lalu kembali ke `"Player-Timeline 01"` | `TaskCenterCancelTarget::AutoRemoval` di `crates/capcut-app/src/editor/player.rs` |
| Banner header klip Timeline | `"Applying Auto removal..."` pada clip header selama proses berjalan | `AUTO_REMOVAL_CLIP_BANNER` di `crates/capcut-app/src/editor/timeline.rs` |
| Toast selesai (`VEToast` putih di atas Timeline) | `pc_smart_keying_process_completed` = `"Auto cutout completed"` | `AUTO_REMOVAL_COMPLETED_TOAST` di `crates/capcut-app/src/editor/video_basic_workers.rs` |
| Sinkronisasi Timeline Quick Toolbar | Tombol `Remove background` (`tl_auto_removal`) & popup `Feather`/`Expand` berbagi state `clip.quick_tools.auto_removal` | `crates/capcut-app/src/editor/timeline.rs` & `timeline_toolbar.rs` |

---

## 2. Verifikasi Matematika Domain via `rust-anything`

Seluruh fungsi domain murni di `crates/timeline/src/auto_removal.rs` diverifikasi 100% (**1.223 / 1.223 recorded cases exact match**) terhadap spesifikasi referensi JS menggunakan `rust-anything` (`bridge` + `record`):

- `format_auto_removal_summary` & `format_auto_removal_task_desc`
- `should_show_auto_removal_stroke`
- `compute_rvm_downsample_ratio` (`clamp(512 / max(w, h), 0.25, 1.0)`)
- `compute_auto_removal_process_dims` (resolusi genap aman untuk `libx264` + batas sisi terpanjang 1280px)
- `map_auto_removal_progress` (pemetaan monoton `1..=10%` bootstrap + `11..=99%` inferensi, atau `1..=99%` saat runtime sudah terpasang)
- `refine_matte_alpha` (`Feather 0..=100` & `Expand -20..=20`)
- `composite_matte_pixel_rgb` & `composite_matte_frame` (komposit cutout premultiplied + outline `Stroke` opsional + RGBA lossless untuk foto)

---

## 3. Arsitektur Neural Video Matting (Tanpa Dependensi Crate Eksternal Baru)

Sesuai aturan `AGENTS.md` (zero dependensi baru di `Cargo.toml` dan arah dependensi satu arah `capcut-app -> timeline/media -> capcut-core`):

1. **Dynamic Win32 ONNX Runtime v19 Loader (`crates/capcut-app/src/editor/onnx_rvm.rs`)**
   - Memuat `%LOCALAPPDATA%\AlurStudio\matting\dml_1.19.2\onnxruntime.dll` (DirectML GPU superset, fallback CPU `onnxruntime.dll` `v1.19.2`, `ORT_API_VERSION = 19`) lewat Win32 `LoadLibraryW` + `GetProcAddress("OrtGetApiBase")`.
   - Seluruh indeks vtable `OrtApi` diverifikasi langsung dari `onnxruntime_c_api.h` resmi Microsoft (`v1.19.2`).
   - **Video**: menjalankan **Robust Video Matting (`rvm_mobilenetv3_fp32.onnx`)** secara stateful dengan recurrent GRU hidden states `(r1, r2, r3, r4)` antar frame untuk konsistensi temporal bebas flicker.
   - **Foto**: menjalankan **BiRefNet Lite FP16 (`birefnet_lite_fp16.onnx`, MIT License, `1024×1024`)** melalui sesi persisten DirectML GPU / CPU multi-thread untuk paritas 1:1 CapCut `10.1` (menjaga pakaian gelap, pixel art, avatar bergaya, hingga potret nyata), dengan fallback offline otomatis (`u2netp.onnx` -> `rvm_mobilenetv3_fp32.onnx` -> `compute_fallback_foreground_matte`).
2. **Streaming FFmpeg Pipeline & Persistent Cache (`crates/capcut-app/src/editor/auto_removal_engine.rs`)**
   - **Video**: `ffmpeg` decode `rgb24` -> inferensi RVM paralel per-chunk + cache mask `.gray` -> komposit `Feather`/`Expand`/`Stroke` -> `ffmpeg` `libx264` + `-c:a copy` ke `%LOCALAPPDATA%\AlurStudio\User Data\Cache\Projects\<draft_id>\Matting\rmbg_<sig>.mp4` secara atomik.
   - **Foto**: inferensi `BiRefNet_lite` `1024×1024` (dengan heartbeat progres halus `120 ms` + pembatalan instan) -> cache mask `rmask_p3_<base_sig>.gray` agar tweak `Stroke`/`Feather`/`Expand` tuntas dalam ~15 ms -> tulis lossless RGBA `.png` (`rmbg_p3_<sig>.png`) murni di Rust + handoff buffer RGBA langsung di RAM ke tekstur GPU.
   - Pembatalan kooperatif (`AtomicBool`) langsung menghentikan proses `ffmpeg` & worker.
3. **Integrasi Playback, Scrubbing, Export & Undo (`video_basic_workers.rs`, `player.rs`, `export_dialog.rs`)**
   - `resolve_clip_effective_video_path` otomatis menyajikan `rmbg_<sig>.mp4` untuk live playback & paused scrubbing, dan `auto_removal_photo_textures` memuat RGBA PNG transparan untuk klip Foto.
   - `export_dialog.rs` otomatis memakai `rmbg_<sig>.mp4` / `.png` saat export.
   - Uncheck segera mengembalikan video asli non-destruktif; re-check mengenai cache disk secara instan `O(1)` tanpa re-inferensi.

---

## 4. Ringkasan Pull Request

- **PR #820**: `crates/timeline/src/auto_removal.rs` + cache signature + undoable ops (terverifikasi 1.223 kasus `rust-anything`).
- **PR #821**: `crates/capcut-app/src/editor/onnx_rvm.rs` (Win32 dynamic ONNX Runtime v19 + RVM GRU session).
- **PR #822**: `crates/capcut-app/src/editor/auto_removal_engine.rs` (streaming video & RGBA photo matting engine).
- **PR #823**: Async worker, persistent cache, Player/Playback & Export routing.
- **PR #824**: `Video > Remove BG > Auto removal` Inspector UI, live `Processing XX%`, conditional `Stroke ▾` reveal, & Timeline quick-toolbar sync.
- **PR #825**: Player `TaskCenter` cancel `[×]`, Timeline `"Applying Auto removal..."` clip banner, & zero-warning cleanup.
- **PR #826**: Headless `egui` UI parity tests (`Stroke` visibility, `TaskCenter` cancel, Undo/Redo).
- **PR #827**: Real end-to-end RVM ONNX worker, disk cache, Player & Export tests.
- **PR #828**: Dokumentasi arsitektur & verifikasi penuh `--workspace`.
