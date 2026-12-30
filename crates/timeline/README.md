# timeline

Status: active

## Tanggung Jawab
Model data domain timeline non-destruktif bebas-UI untuk AlurStudio: manajemen multi-track & clip, evaluasi komposisi berbasis waktu, operasi penyuntingan undo/redo, persistensi proyek, katalog aset/efek/teks, serta algoritma domain bebas-UI.

## Modul Publik Saat Ini (`src/lib.rs`)

### Inti Timeline, Evaluasi & Persistensi
- `workspace`: `EditorWorkspaceState` (state utama timeline/proyek, caption clips, undo/redo, seleksi, zoom multi-jam).
- `track`: header & konfigurasi Main/Overlay/Audio track (`lock`, `hide`, `mute`, tinggi track, ukuran waveform, `TimelineToolState`).
- `clip`: `TimelineClip`, `ClipExtendedMeta`, `ClipQuickTools`, rentang waktu sumber/timeline, dan properti dasar clip.
- `evaluator`: trait `TimelineEvaluator`, resolusi layer video/audio aktif, lookahead transisi, navigasi titik potong (`prev/next_cut_point`), dan dimensi kanvas.
- `edit_ops`: operasi edit non-destruktif (tambah, trim, split, magnet/ripple, freeze, reverse, mirror, rotate, hapus, undo/redo), trait `EditCommand`, serta konstanta (`PHOTO_MAX_DURATION_SECS`, `TIMELINE_MIN_CLIP_DURATION_SECS`, `FREEZE_DEFAULT_DURATION_SECS`, `FreezeClipOutcome`).
- `clip_menu_ops`: operasi menu konteks clip timeline beserta undo.
- `linkage`: pengaturan & perilaku *Main track linkage* (penautan overlay/audio/caption terhadap Main Track).
- `markers`: marker timeline & clip-scoped (warna, navigasi O(log n), split, dan undo).
- `transcript_edit`: model dokumen *Transcript-based editing* (`TranscriptDocument`, `TranscriptWord`, deteksi `Hesitation`/`Repetition`/`Pause` dinamis, potong/pulihkan/salin/tempel/koreksi kata tersinkronisasi 1:1 ke clip timeline beserta undo/redo atomik & sinkronisasi caption).
- `project_store`: serialisasi/deserialisasi proyek, pemulihan `.bak`, rename, duplikasi, serta trash/restore.

### Operasi Domain Inspector
- `transform_ops`: transformasi spasial, keyframe, alignment/distribusi multi-clip, crop/rotasi, dan UV stabilisasi.
- `video_basic_ops`: operasi inspector `Video > Basic` (blend, relight, opacity, dan kontrol dasar video).
- `audio_basic_ops`: operasi inspector `Audio > Basic / Speed / Voice changer` (volume, fade, normalisasi `-23 LUFS`, fill channel, reduce noise, enhance/isolate voice, audio translator).
- `text_basic_ops` & `text_font_size`: styling teks/caption, spasi karakter/baris, title case, keyframe warna, dan penskalaan ukuran font linier.

### Algoritma Domain Bebas-UI
- `auto_adjust`: pipeline warna `VideoVHDRPipelineV4` multi-thread & filter FFmpeg.
- `auto_removal` & `custom_removal`: pemrosesan matte *Auto removal*, kuas/penghapus *Custom removal*, dan propagasi tepi objek.
- `enhance_quality`: parameter kalibrasi & preview sharpening `Enhance quality`.
- `stabilize`: estimasi gerak robust & parser `.trf` vidstab.
- `scene_detect`: deteksi potongan adegan (*Split scenes*: hard cut, dissolve, fade-through-black).
- `screen_record`: geometri area tangkap genap, countdown, trim range, dan hit-test *Screen recorder*.

### Katalog & Pustaka Fitur
- `audio_library`, `effects_library`, `filters_library`, `transitions_library`, `sticker_library`, `templates_library`, `text_library`, `font_catalog_domain`, `tts`, dan `ai_avatar`.

## Batas Dependensi & Trait
- **Bergantung pada**: `capcut-core` (sesuai `crates/timeline/Cargo.toml`, tanpa dependensi eksternal tambahan).
- **Tidak boleh bergantung pada**: UI (`capcut-app`, `egui`/`eframe`), `media`, `audio`, GPU renderer konkret, atau codec konkret.
- **Trait batas publik**:
  - `TimelineEvaluator` (`evaluator.rs`: `total_duration_secs`, `active_video_clip_at`, `active_audio_clips`) — diimplementasikan oleh `EditorWorkspaceState`.
  - `EditCommand` (`edit_ops.rs`: `apply(&self, state: &mut EditorWorkspaceState) -> bool`) — kontrak perintah edit non-destruktif.
