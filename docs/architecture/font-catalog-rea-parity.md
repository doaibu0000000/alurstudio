# Text > Basic > Font — CapCut Full Font Catalog, WIC Preview & Real TTF/OTF Parity Architecture

Status: active

Dokumen ini mencatat arsitektur, kontrak domain, bukti REA (`CapCut Desktop 10.0.0.4298`), verifikasi `rust-anything`, serta pipeline sinkronisasi seluruh katalog font CapCut (**10.193** entri `effect_id` unik dari seluruh panel `rp.db` + `Cache/effect` TTF + **252** face DirectWrite Windows = **10.446** font) ke **AlurStudio** tanpa menambah dependensi crate eksternal baru di `Cargo.toml`.

---

## 1. Bukti REA (`CapCut Desktop 10.0.0.4298`)

Diekstrak langsung dari `VECreator.dll` (`VEFontSpinComboBox.qml` & `VEFontSpinComboBoxItemView.qml`), database cache lokal `%LOCALAPPDATA%\CapCut\User Data\Cache\ressdk_db\*\rp.db` (`http_cache` endpoint `/artist/v1/panel/get_panel_info_*`), direktori font lokal `Cache\effect\<effect_id>\<md5>\`, dan grafis pratinjau `Cache\fontImage\<md5(effect_id)>.img`:

| Elemen UI / Perilaku | Sumber CapCut 10.0 | Implementasi AlurStudio |
|---|---|---|
| Katalog preset resmi CapCut (29 kategori) | `rp.db` `/artist/v1/panel/get_panel_info_*` (`New Year🎆`, `Classic`, `NEW`, `Flourish`, `Retro`, `Hits`, + 23 kategori bahasa termasuk `Indonesian`, `English`, `Italian` [`Musa`, `Perla`], dll. -> **4.523** entri, **3.191** font unik, **4.522/4.523** dengan `.ttf`/`.otf` lokal) | `crates/capcut-app/src/editor/font_sync_win.rs` (`load_or_sync_capcut_font_catalog`) & `font_catalog.rs` |
| Pratinjau nama font grafis (`fontImage`) | `Cache\fontImage\<md5(effect_id)>.img` (`3.565` PNG + `957` WebP putih-di-atas-transparan) | `crates/capcut-app/src/editor/font_preview_wic.rs` (`FontPreviewTextureCache`, WIC PNG/WebP async decoder + alpha-margin horizontal trim + 256-texture LRU) |
| Daftar font sistem Windows multi-face | `frame_019`: tiap variasi gaya tampil sebagai baris tersendiri (`Verdana`, `Verdana Bold`, `Verdana Bold Italic`, `Verdana Italic`, `Times New Roman Italic`, `Trebuchet MS Bold`, `Webdings`, `Wingdings`, `Yu Gothic Bold/Light/Medium/Regular`) | `crates/capcut-app/src/editor/font_sync_win.rs` (`enumerate_windows_system_font_faces` via DirectWrite `IDWriteFontFamily::GetFontCount` / `GetFont`, melewati face simulasi -> **252** face) |
| Live hover preview pada kanvas Player | `VEFontSpinComboBoxItemView.qml` (`itemHoverd()` / `itemLeaver()`): saat kursor melayang di baris font, teks aktif di Player langsung merender glyph font tersebut tanpa memodifikasi klip hingga diklik / `Enter` | `crates/capcut-app/src/editor/caption_inspector_ui.rs` (`hovered_preview_font`) & `crates/capcut-app/src/editor/player.rs` (`resolve_active_caption_box_layouts_with_preview`) |
| Navigasi keyboard, scrollbar & cue scroll | `VEFontSpinComboBox.qml:741-948`: `ArrowUp`/`ArrowDown`/`Enter`/`Escape`, scrollbar vertikal tipis dapat di-drag & click-jump, serta area hover-scroll `▲` atas & `▾` bawah | `crates/capcut-app/src/editor/caption_inspector_ui.rs` (`show_font_picker_popup`) |
| Filter `All` / `Commercial`, pencarian, `Recently used`, `Favorites`, badge Pro & Undo | Filter `commercial_free`, pencarian instan nama/kategori, simpan permanen `user_fonts.tsv`, seed `userFontData`, dan `push_caption_undo_snapshot` saat commit | `crates/timeline/src/font_catalog_domain.rs`, `font_catalog.rs`, `caption_inspector_ui.rs` |

---

## 2. Verifikasi Matematika Domain via `rust-anything`

Seluruh fungsi domain murni dan deterministik di `crates/timeline/src/font_catalog_domain.rs` diverifikasi 100% (**1.516 / 1.516 recorded cases exact match**) terhadap spesifikasi referensi JS menggunakan `rust-anything` (`bridge` + `record`):

- `md5_hex` (RFC 1321 murni Rust untuk resolusi langsung `Cache\fontImage\<md5(effect_id)>.img`)
- `extract_capcut_business_is_vip` (ekstraksi flag Pro `is_vip` / `vip` dari JSON `business_info`)
- `matches_font_search_and_filter` (pencarian case-insensitive nama/kategori + filter `Commercial`)
- `compute_font_popup_geometry` (penempatan popup 1:1 di bawah/atas tombol Font dalam batas viewport)
- `compute_font_scrollbar_thumb` & `scroll_y_from_scrollbar_drag` (geometri thumb proporsional & drag-to-scroll untuk 3.400+ baris)
- `compute_font_preview_draw_size` (skala aspek grafis `fontImage` agar pas dalam tinggi baris `28px`)
- `format_windows_font_face_name` & `step_font_index` (normalisasi nama face DirectWrite & stepper wrap-around `▲`/`▼`)
- `serialize_font_index_tsv` / `parse_font_index_tsv` & `serialize_user_font_prefs_tsv` / `parse_user_font_prefs_tsv`

---

## 3. Arsitektur Zero-Dependency Win32 & Isolasi Aset

Sesuai aturan keras `AGENTS.md` (tanpa dependensi crate eksternal baru di `Cargo.toml`, arah dependensi satu arah `capcut-app -> timeline/media/audio -> capcut-core`, dan tanpa meng-commit aset proprietary CapCut ke repositori):

1. **Runtime Sync Tanpa Lock DB (`crates/capcut-app/src/editor/font_sync_win.rs`)**
   - Memuat `C:\Windows\System32\winsqlite3.dll` secara dinamis dan membuka `rp.db` dalam mode `file:/<path>?immutable=1` sehingga tidak pernah mengunci proses CapCut yang sedang berjalan.
   - Hasil parsing JSON 13,6 MB disimpan ke cache TSV lokal `%LOCALAPPDATA%\AlurStudio\User Data\Fonts\capcut_font_index_v1.tsv` sehingga buka ulang berikutnya hanya memakan `< 5ms`.
   - Font kustom pengguna otomatis dibaca dari `%LOCALAPPDATA%\AlurStudio\User Data\Fonts\Custom\*.{ttf,otf,ttc}`.
   - Jika host tidak memiliki instalasi CapCut Desktop, katalog otomatis beralih rapi ke daftar preset dasar + seluruh face DirectWrite Windows.
2. **Decoder Grafis WIC PNG + WebP Asinkron (`crates/capcut-app/src/editor/font_preview_wic.rs`)**
   - Memuat `windowscodecs.dll` + `ole32.dll` untuk men-decode grafis `fontImage` (baik format PNG maupun WebP) pada background thread, memangkas margin alpha horizontal kosong (`trim_horizontal_alpha_margins`), dan menyimpannya pada cache LRU 256 tekstur GPU.
   - Prefetch otomatis 6 baris di atas dan bawah viewport agar scroll cepat tetap mulus.
3. **Real `.ttf`/`.otf` Glyph Rendering Berbatas Memori (`crates/capcut-app/src/editor/font_catalog.rs`)**
   - `DynamicFontRegistry` memuat byte `.ttf`/`.otf`/`.ttc` asli (baik dari font CapCut lokal, font kustom, maupun `IDWriteFontFileStream` DirectWrite) ke `egui::FontDefinitions` (`AlurFont::*`) dengan batas LRU 64 face aktif untuk menjaga konsumsi memori tetap rendah.
   - Teks `"Default text"` dan Captions pada Player langsung merender bentuk glyph asli tiap font baik saat hover preview maupun saat diterapkan, dan mendukung Undo (`Ctrl+Z`).

---

## 4. Ringkasan Pull Request

- **PR #830**: `crates/timeline/src/font_catalog_domain.rs` — fungsi domain murni terverifikasi 1.516 kasus `rust-anything` (MD5, parser/serializer TSV, scrollbar, popup geometry, search/filter, DirectWrite face naming).
- **PR #831**: `crates/capcut-app/src/editor/font_sync_win.rs` — zero-dep `winsqlite3.dll` sync 4.523 entri `rp.db`, cache TSV `< 5ms`, custom fonts, dan enumerasi 252 face DirectWrite Windows.
- **PR #832**: `crates/capcut-app/src/editor/font_preview_wic.rs` — zero-dep Win32 WIC PNG/WebP async decoder, alpha-trim, dan 256-texture LRU cache.
- **PR #833**: `crates/capcut-app/src/editor/font_catalog.rs` — katalog terpadu (`System` + custom + CapCut presets + 252 DirectWrite faces), persistensi `user_fonts.tsv`, dan LRU 64-face real `.ttf`/`.otf` dynamic registry.
- **PR #834**: `crates/capcut-app/src/editor/caption_inspector_ui.rs` & `player.rs` — UI Font Picker 1:1 dengan grafis `fontImage`, live hover preview pada Player, navigasi keyboard, draggable scrollbar, hover-scroll cues, stepper sync, & Undo snapshot.
- **PR #835**: `crates/capcut-app/src/editor/tests.rs` — uji paritas E2E katalog 4.523/3.191 font CapCut + multi-face DirectWrite + real TTF loading + live hover preview + keyboard + scrollbar + Undo.
- **PR #836**: Dokumentasi arsitektur REA parity ini + verifikasi penuh `cargo check --workspace` & `cargo test --workspace`.
- **PR #837**: `font_preview_wic.rs` — resampler area premultiplied DPI-native & kanvas penuh `3:1` CapCut (menghilangkan font pecah/terpotong dan meluruskan kolom Pro diamond di `x = +120`).
- **PR #838**: `caption_inspector_ui.rs`, `font_catalog.rs`, `mod.rs` — UI popup 1:1 CapCut (drop shadow, search bar `24px`, pill kompak, tanpa bar panah permanen) & scrollbar `6px` drag mouse mulus dengan grab-offset.
- **PR #839**: `font_sync_win.rs` & `font_catalog_domain.rs` — sinkronisasi penuh seluruh **10.193** font CapCut (`capcut_font_index_v2.tsv` dari seluruh `rp.db` + SFNT `name` table `Cache/effect`) + peringkat pencarian & fuzzy match (`"poppins"` -> `Poppins`, `Poppins-Bd`, `Popin`).
- **PR #840**: `font_catalog.rs`, `caption_inspector_ui.rs`, `tests.rs` — deduplikasi khusus per `effect_id` (tanpa membuang variasi font), baris virtualized zero-clone untuk 10.446 font, polesan search bar & header `Presets ▼`, serta uji E2E 10.000+ font.
