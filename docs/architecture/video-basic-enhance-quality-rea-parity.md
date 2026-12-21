# Video > Basic > Enhance quality — CapCut 10.0.0.4298 REA & Rust Anything Parity Report

Status: active

Dokumen ini mencatat spesifikasi hasil ekstraksi **Reverse Engineer Anything (REA)** dari **CapCut Desktop `10.0.0.4298`** dan mesin DSP/kalibrasi pure-Rust terverifikasi **Rust Anything** untuk seluruh alur end-to-end **`Video > Basic > Enhance quality`** di **AlurStudio** (PR `#796`–`#804`).

---

## 1. Bukti REA (`VECreator.dll` `VideoQualityEnhanceView.qml`, `Resources/po/en.po`, & Kalibrasi Piksel)

| Permukaan UI | Sumber CapCut `10.0.0.4298` | Spesifikasi Akurat yang Diterapkan |
|---|---|---|
| **Inspector Header** | `VideoQualityEnhanceView.qml` (`PanelSettingsGroup`, `useSummary: true`, `limitSummaryWidth: CAPCUT`) | Checkbox (`Turn on` / `Turn off`) + `"Enhance quality"` + Pro diamond + caret (`Expand` / `Collapse`) + ringkasan rata kanan `#8E8E94` (`11px` Regular) dengan elipsis otomatis saat panel sempit: `"Waiting..."` (`pc_taskmanage_propertypanel_waiting`) lalu `"Enhancing image quality... {:.1}%"` (`pc_queue_quality_percentage`). |
| **Inspector Level Row** | `VideoQualityEnhanceView.qml` L118–164 | Label `"Level"` + ikon `?` dengan tooltip `pc_uhd_clear` (`"HD (high-definition) makes videos clearer and more natural. UHD (ultra high-definition) provides more precise and vivid details of videos."`), dropdown default `UHD` berisi `HD`, `UHD`, `AI HD` dengan centang cyan dan drop shadow. |
| **Player Header TaskCenter** | `TaskCenterComboBox.qml` + `TaskCenterPanel.qml` | Menggantikan `"Player-Timeline 01"` menjadi spinner + `"Applying 1 feature..."` saat memproses; popup menampilkan ring progres deterministik + `"Enhance quality"` + divider `1×10` + `"Waiting..."` / `"{pct:.1}%"` + tombol batal `[×]`. Saat selesai menampilkan ikon centang hijau `#00C17C` + `"Enhance quality applied"` selama `3.0s`, lalu kembali ke `"Player-Timeline 01"`. |
| **Timeline Clip Header** | `MainTimeLineSegmentVideo.qml` | Pill netral `[In line to enhance image quality...]` saat antre (`Waiting`), `[Enhancing...]` saat memproses (menekan duplikasi `[Enhance quality]`), lalu beralih mulus ke `[Enhance quality]` setelah selesai. |
| **Timeline White Toast** | `Resources/po/en.po` (`pc_picture_quality_toast_cancel`, `pc_could_not_enhance_retry_toast`) | Kapsul putih `VEToast` di atas Timeline: `"Enhance quality applied"` saat selesai/cache-hit, `"Image enhancement canceled"` saat batal via `[×]`, dan `"Couldn't enhance. Try again later."` bila gagal. |

---

## 2. Kalibrasi Optik & Verifikasi Rust Anything (`crates/timeline/src/enhance_quality.rs`)

Pengukuran langsung kanvas Player CapCut `10.0.0.4298` (`Original` -> `HD` -> `UHD` -> `AI HD`) menunjukkan peningkatan ketajaman Laplacian (`20.39 -> 24.48 -> 29.25 -> 30.33`), kontras, serta saturasi `+13.5%` khusus pada `AI HD`.

Modul `crates/timeline/src/enhance_quality.rs` diverifikasi lewat **Rust Anything** (`record --from-tests`: **723 kasus uji**, **183/183 baris = 100% cakupan**):

- **`HD`**: `hqdn3d=1.4:1.2:2.8:2.4,unsharp=5:5:0.65:3:3:0.20,cas=strength=0.25,eq=contrast=1.02:saturation=1.01`
- **`UHD`**: `hqdn3d=1.8:1.5:3.5:3.0,unsharp=5:5:1.10:5:5:0.35,cas=strength=0.55,eq=contrast=1.03:saturation=1.02`
- **`AI HD`**: `hqdn3d=2.2:1.8:4.5:3.8,unsharp=7:7:1.25:5:5:0.45,cas=strength=0.72,eq=contrast=1.06:saturation=1.14:brightness=-0.01`
- **Cache Permanen Per-Level**: Disimpan sebagai `eq_{eq_sig:016x}.{mp4|png}` (kunci FNV-1a dari `(source_path, trim_in, trim_out, level)`), dipakai ulang langsung oleh Player, Playback, dan Export tanpa re-encoding berulang saat berpindah kembali ke level yang sudah pernah diproses.

---

## 3. Rangkaian Pull Request (PR `#796`–`#804`)

| PR | Ruang Lingkup | Modul Utama |
|---|---|---|
| `#796` | Mesin parameter, formatter `en.po`, & DSP preview `Enhance quality` pure-Rust terverifikasi Rust Anything | `crates/timeline/src/enhance_quality.rs`, `clip.rs`, `lib.rs` |
| `#797` | Worker FFmpeg `Enhance quality` real (`Waiting...` -> `%.1f%`), cache per level `eq_{sig}`, pembatalan `[×]`, & sync toolbar Timeline | `crates/capcut-app/src/editor/video_basic_workers.rs`, `mod.rs`, `video_transform_ui.rs`, `timeline_toolbar.rs` |
| `#798` | Ringkasan header Inspector `Waiting...` / `Enhancing image quality... %.1f%` + elipsis `limitSummaryWidth` | `crates/capcut-app/src/video_blend_ui.rs`, `video_inspector.rs`, `editor/mod.rs` |
| `#799` | Integrasi `Enhance quality` ke Player `TaskCenterComboBox` & `TaskCenterPanel` + tombol batal `[×]` & guard cache | `crates/capcut-app/src/editor/player.rs`, `video_basic_workers.rs` |
| `#800` | Transisi pill header klip Timeline `In line to enhance image quality...` -> `Enhancing...` -> `Enhance quality` | `crates/capcut-app/src/editor/timeline.rs` |
| `#801` | Penyatuan filter terkalibrasi `hqdn3d + unsharp + cas + eq` dan pemakaian ulang cache `eq_{sig}` di Export | `crates/capcut-app/src/export_dialog.rs` |
| `#802` | Uji paritas headless Inspector, TaskCenter cancel `[×]`, 3.0s hold, & pill Timeline | `crates/capcut-app/src/editor/tests.rs` |
| `#803` | Uji integrasi FFmpeg real lintas `UHD`/`HD`/`AI HD`, ketajaman piksel monoton, cache hit instan, & Export | `crates/capcut-app/src/editor/tests.rs` |
| `#804` | Laporan arsitektur & paritas REA + Rust Anything serta verifikasi penuh seluruh workspace | `docs/architecture/video-basic-enhance-quality-rea-parity.md` |
