# CapCut 10.0 `Text > Add text` & `Text > Yours` — REA & Rust Anything Parity Report

Status: active

Dokumen ini merangkum bukti hasil rekayasa balik (REA) dari instalasi **CapCut Desktop `10.0.0.4298`**, verifikasi port logika QML ke Rust melalui **Rust Anything**, serta pemetaan implementasi 1:1 di AlurStudio untuk 5 area panel **Text** yang menjadi cakupan tugas (`Add text > Default text`, `Yours > Favorites [Effects]`, `Yours > Favorites [Text template]`, `Yours > Presets`, dan `Yours > AI fonts`).

---

## 1. Bukti REA (Reverse Engineer Anything)

| Artefak / Bukti | Detail Terverifikasi |
|---|---|
| Target Desktop App | `C:\Users\agung\AppData\Local\CapCut\Apps\10.0.0.4298` (`ev_5abb24d0a6ac465b5a6ccc905f3b688f69b1561cfc3f6010a2f6f42be74442c2`) |
| PE Import & RCC Source | `VECreator.dll` — SHA-256 `784a8ac0303c1381839912bcf46b728526a829cd33ade6257cb047bcb321c413` (`ev_d9835116c5cd6860460def4b8c8d284d90352b4bca53d86b4c2f469b02afdb4f`) |
| Resource QML Terekstrak | `NewTextInspector.qml`, `NewVETree.qml`, `VETreeNewMainCellItem.qml`, `VETreeNewSubCellItem.qml`, `TextCreateAndPresetPanelView.qml`, `TextCreateInfoView2.qml`, `ImportButton.qml`, `FourthCategoryTabPanel.qml`, `CanDropExpandCategoryView.qml`, `FourthCategoryMenuBar.qml`, `NewCommercialFilterButton.qml`, `VENewFilterBtn2.qml`, `MaterialCommonFilterButton.qml`, `NewLoadTipPanel.qml`, `TextBrandPresetPanelView.qml`, `BrandMaterialMenuBar.qml`, `BrandMaterialMenuWindow.qml`, `TextPresetMenu.qml`, `AIFontAssetList.qml`, `AIFontAssetCard.qml`, `AIFontAssetMenu.qml`, `OnlineEffectItemView.qml`, `LVCommonCollectionPanel.qml` |
| Resource SVG Terekstrak | `collection_empty_icon.svg` (`48×48`), `media_common_empty_icon.svg` (`49×48`), `panel_refresh.svg` (`16×16`), `panel_settings.svg` (`18×18`), `ai_generate_delete.svg` (`24×24`), serta aset filter/chevron/combobox yang sudah terpasang (`media_bar_filter`, `media_bar_filter_active`, `media_bar_compose_*`, `combobox_hook_cyan`) |

---

## 2. Verifikasi Port Logika QML dengan Rust Anything

Formula tata letak QML (`NewLoadTipPanel.qml` L263 & L283–323, `CanDropExpandCategoryView.qml` L58–59, `BrandMaterialMenuBar.qml` L22, `LVCommonCollectionPanel.qml` L106–134) direkam dan diuji terhadap **729 kasus uji** (64/64 baris = 100% line coverage via `rust-anything record`) lalu di-port ke modul Rust murni:

- `crates/capcut-app/src/editor/text_yours_layout.rs`
  - `compute_empty_cta_layout` — pembungkusan teks `"Your favorite items will appear here."` saat lebar panel sempit di samping tautan cyan terpusat vertikal (`View text effects` / `View text templates`), tetap satu baris terpusat pada panel lebar.
  - `compute_empty_icon_top` — posisi vertikal ikon kosong `topMargin: 80` dengan clamp aman untuk panel pendek.
  - `compute_category_pill_width` — `ceil(text_width + 24)` (`textLeftMargin: 12`, `textRightMargin: 12`).
  - `brand_space_shows_dropdown` — chevron switcher ruang brand hanya muncul saat `brand_spaces.len() > 1`.
  - `compute_grid_columns` — kalkulasi kolom grid `86×86` (`spacing: 12`).
  - `wrap_words_to_width` — pemecahan kata Qt `Text.Wrap` deterministik.

---

## 3. Pemetaan Paritas 5 Area Panel `Text`

| # | Area CapCut 10.0 | Modul AlurStudio | Paritas Visual & Interaksi |
|---|---|---|---|
| 1 | **Sidebar Kiri + `Add text` → `Default text`** | `crates/capcut-app/src/editor/media_panel.rs` (`show_text_left_tree`, `show_text_panel_content`) | Sub-cell terpilih (`Favorites`, `Presets`, `AI fonts`) memiliki latar idle transparan (`#262626`) dengan teks cyan `#00C1CD` SemiBold dan pill hover `#353538`; scrollbar tipis + fade 12px. Kartu `Default text` (`86×86`, `#3B3B3B`, radius `8`) tanpa garis scrub kuning, mendukung `Enter` quick-insert saat terpilih, drag-to-timeline, hover `+` tooltip `"Add to track"`, dan menu klik-kanan `"Add to track"` (`Esc`/klik luar). |
| 2 | **`Yours > Favorites` (`Effects`)** | `crates/capcut-app/src/editor/text_yours_ui.rs`, `crates/capcut-app/src/editor_icons.rs` | Pill tab `Effects` (`#4F4F4F` aktif) & `Text template` (`#3B3B3B` non-aktif), tombol filter SVG `32×24` (`media_bar_filter` + chevron) + popup `All`/`Commercial` dengan dismiss `Esc`/klik luar, empty state SVG `collection_empty_icon` (`48×48`) + caption terbungkus & link `"View text effects"`, empty state Commercial `"No available commercial materials yet"`, kartu dengan border 8% putih + badge bintang `rgba(0,0,0,0.5)` + menu klik-kanan + drag-to-timeline. |
| 3 | **`Yours > Favorites` (`Text template`)** | `crates/capcut-app/src/editor/text_yours_ui.rs` | Pill `Text template` aktif `#4F4F4F`, empty state SVG `collection_empty_icon` + caption terbungkus & link `"View text templates"`, state kosong Commercial, kartu template dengan menu klik-kanan `Add to track` / `Remove from favorites` dan drag-to-timeline. |
| 4 | **`Yours > Presets`** | `crates/timeline/src/workspace.rs`, `crates/capcut-app/src/editor/text_yours_ui.rs` | Header `BrandMaterialMenuBar` pinned di atas (`topMargin: 12`, tinggi `24`) menampilkan ruang brand aktif default `"doa ibu778 ruang"` (tanpa chevron saat 1 ruang; dropdown `BrandMaterialMenuWindow` dengan centang cyan saat `> 1` ruang), tombol SVG `[↻]` (`panel_refresh_exact` `16×16`) \| divider `1×8` \| `[⏣]` (`panel_settings_exact` `18×18`, modal `"No access"`). Empty state default: SVG `media_common_empty` (`49×48`) + `"No content"`. Kartu preset mendukung klik-kanan `Rename` (modal inline) / `Delete`, tooltip `"Add to track"`, dan drag-to-timeline. |
| 5 | **`Yours > AI fonts`** | `crates/capcut-app/src/editor/text_yours_ui.rs`, `crates/capcut-app/src/editor_icons.rs` | Tombol refresh kanan-atas `24×24` (`topMargin: 8`, `rightMargin: 12`, SVG `panel_refresh_exact`), `collectionViewTopMargin: 32`, empty state SVG `media_common_empty` (`49×48`) + `"No AI fonts yet"`, kartu AI font dengan ikon trash `ai_generate_delete.svg` (`18×18` dark circle), tooltip `"Delete"` & `"Add to track"`, menu klik-kanan `"Delete"` (`Esc`/klik luar), dan drag-to-timeline. |

---

## 4. Ringkasan Rangkaian Pull Request (#770–#785)

1. **#770** — Menambah 5 tekstur SVG supersampled CapCut 10.0 (`text_collection_empty`, `media_common_empty`, `panel_refresh_exact`, `panel_settings_exact`, `ai_font_delete_trash`)
2. **#771** — Penyelarasan left tree sub-cell (`VETreeNewSubCellItem.qml`), tooltip truncated, fade atas, dan scrollbar tipis
3. **#772** — Penyelarasan kartu `Default text` (`TextCreateInfoView2.qml`): hapus scrub kuning, `Enter` quick-insert, dan menu klik-kanan `"Add to track"`
4. **#773** — Pembaruan domain `timeline`: default ruang brand `"doa ibu778 ruang"`, empty state awal Presets, `rename_text_preset`, `remove_text_preset`, `switch_brand_space`, `add_brand_space`
5. **#774** — Modul kalkulasi layout QML murni (`text_yours_layout.rs`) terverifikasi `rust-anything` + unit test
6. **#775** — Pill tab `Favorites` (`#4F4F4F`/`#3B3B3B`), tombol SVG filter `32×24`, dan penutupan popup filter (`Esc`/klik luar)
7. **#776** — Empty state CTA terbungkus `Favorites` (`collection_empty_icon.svg`) dan empty state Commercial (`media_common_empty_icon.svg`)
8. **#777** — Polish kartu `Favorites` (`OnlineEffectItemView.qml`) dan menu klik-kanan `Add to track` / `Remove from favorites`
9. **#778** — Header pinned `BrandMaterialMenuBar` pada `Presets` dengan ikon SVG `[↻] | [⏣]` dan empty state `"No content"`
10. **#779** — Menu klik-kanan `TextPresetMenu` (`Rename` modal + `Delete`) dan dropdown switcher `BrandMaterialMenuWindow` multi-space
11. **#780** — Penyelarasan `AI fonts` (`AIFontAssetList.qml`), empty state `"No AI fonts yet"`, tombol trash `ai_generate_delete.svg`, dan menu klik-kanan `Delete`
12. **#781** — Dukungan penuh drag-to-timeline dari kartu `Favorites`, `Presets`, dan `AI fonts` (`TextYoursDragPayload`)
13. **#782** — Test paritas headless egui untuk `Text` left tree & `Add text > Default text`
14. **#783** — Test paritas headless egui untuk `Favorites` wrapped CTA, dismiss filter, state kosong Commercial, dan menu klik-kanan kartu
15. **#784** — Test paritas headless egui untuk `Presets`, `AI fonts`, dan drag-to-timeline
16. **#785** — Dokumentasi laporan paritas REA & Rust Anything ini (`docs/architecture/text-add-and-yours-rea-parity.md`)
