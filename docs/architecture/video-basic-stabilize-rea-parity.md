# Video > Basic > Stabilize — CapCut 10.0.0.4298 REA & Rust Anything Parity Report

Status: active

Dokumen ini mencatat spesifikasi hasil ekstraksi **Reverse Engineer Anything (REA)** dari **CapCut Desktop `10.0.0.4298`** dan port algoritma terverifikasi **Rust Anything** untuk seluruh alur end-to-end **`Video > Basic > Stabilize`** di **AlurStudio** (PR `#786`–`#795`).

---

## 1. Bukti REA (`VECreator.dll` QML, `FunctionPanel` SVG, & `Resources/po/en.po`)

| Permukaan UI | Sumber CapCut `10.0.0.4298` | Spesifikasi Akurat yang Diterapkan |
|---|---|---|
| **Inspector Header** | `PanelSettingsGroup.qml` (L125, L207–214) | Checkbox (`Turn on` / `Turn off`) + `"Stabilize"` + Pro diamond + caret (`Expand` / `Collapse`) + ringkasan rata kanan `Processing %.1f%` (`LVFont.ButtonRegular11` `11px` Regular, `#8E8E94` `LVColor.Grey1`). |
| **Inspector Level Row** | `VideoAntiShakingView.qml` (L54–78) | Baris `Level` (`enabled: root.checked`, `opacity: enabled ? 1 : 0.3` / alpha `77`); `VEComboBox` opsi `Recommended`, `Minimum cut`, `Most stable` dengan centang cyan `#00CAE0`, chevron flip `▾`/`▴`, drop shadow, tutup via `Escape` / klik luar. |
| **Player Header TaskCenter** | `Player.qml` + `TaskCenterComboBox.qml` | Menggantikan `"Player-Timeline 01"` saat aktif (`height: 22`, `radius: 4`, `leftMargin: 12`): saat berjalan menampilkan ring putar `task_loading` (`r=5.83`, 270° `#FAFBFF`, 360°/2.4s) + `"Applying 1 feature..."` + `arrow_down.svg` (`8×8`); saat selesai menahan ikon centang hijau `#00C17C` (`task_success_filled.svg`, `16×16`) + `"Stabilize applied"` selama `3.0s`, lalu kembali ke `"Player-Timeline 01"`. |
| **Player TaskCenter Popup** | `TaskCenterPanel.qml` | Dropdown `width: 300`, `cellHeight: 30`, `verticalMargin: 8`, latar `#26262A` (`LVColor.Black4`), border `#3A3A40`, drop shadow, ring progres deterministik per tugas + label + divider `1×10` `#1EFFFFFF` + persen 1 desimal (`44.8%`) / `"Applied"` + tombol batal `[×]` (`task_close.svg`, `14×14`). |
| **Timeline Clip Header** | `MainTimeLineSegmentVideo.qml` | Menampilkan pill `[Applying...]` selama analisis berlangsung (menekan duplikasi pill `[Stabilize]`), lalu beralih mulus ke `[Stabilize]` setelah analisis selesai. |
| **Timeline Toast** | `Resources/po/en.po` (`pc_switch_anti_shake_effect`, `pc_cancel_video_stabilization`, `pc_stabilization_try_again`) | Kapsul putih `VEToast` di atas Timeline: `"The stabilized effect switched"` saat mengganti `Level`, `"Video stabilization canceled"` saat klik `[×]` batal, dan `"Couldn't stabilize video. Try again."` bila analisis gagal. |

---

## 2. Solver Stabilize Pure-Rust Terverifikasi Rust Anything

Implementasi inti di `crates/timeline/src/stabilize.rs` diverifikasi melalui alur **Rust Anything** (`record` terhadap implementasi referensi, **506 kasus uji**, **153/153 baris = 100% cakupan**):

- **Analisis Sekali per Segmen (`stabilize_motion_signature`)**: Kunci FNV-1a berbasis `(source_path, trim_in, trim_out)` yang independen terhadap `VideoStabilizeLevel`.
- **Pass 1 FFmpeg Real (`vidstabdetect`)**: Menjalankan `ffmpeg -progress pipe:1 ... vidstabdetect=shakiness=6:accuracy=9:fileformat=ascii` dengan streaming progres 1 desimal dan penyimpanan cache permanen `stab_motion_{motion_sig:016x}.trf` di `%LOCALAPPDATA%\AlurStudio\User Data\Cache\VideoBasic\`.
- **Pre-Solve 3 Level Sekaligus (`StabilizeTrajectory`)**:
  - Estimasi gerak antar-frame tahan outlier (`robust_frame_delta`, 20% trimmed-mean + roll dalam bidang) dari baris `VID.STAB 1` `(LM vx vy x y size contrast match)`.
  - Jalur kumulatif + Gaussian low-pass smoothing + perhitungan zoom adaptif bebas tepi hitam untuk ketiga level:
    - `Minimum cut`: radius 6, zoom adaptif `1.035..1.08`, export `vidstabtransform` `(smoothing=6, zoom=0)`.
    - `Recommended`: radius 15, zoom adaptif `1.075..1.14`, export `vidstabtransform` `(smoothing=10, zoom=4)`.
    - `Most stable`: radius 30, zoom adaptif `1.125..1.22`, export `vidstabtransform` `(smoothing=24, zoom=8)`.
- **Perpindahan Level Instan O(1) + Preview Border-Free**:
  - Mengganti `Level` tidak pernah memicu analisis ulang FFmpeg; `player.rs` menyampel `StabilizeTrajectory::sample_offset` dan menerapkan `apply_stabilize_uv_crop` ketat di dalam `[0..1]`, mempertahankan kotak seleksi `EditControl` Player tanpa tepi hitam.
  - `export_dialog.rs` memakai ulang `.trf` ter-cache lewat `vidstabtransform=input='...':smoothing=...:zoom=...:interpol=bicubic`.

---

## 3. Rangkaian Pull Request (PR `#786`–`#795`)

| PR | Ruang Lingkup | Modul Utama |
|---|---|---|
| `#786` | 4 aset SVG TaskCenter CapCut 10.0 (`task_success_filled`, `task_close`, `task_arrow_down`, `task_arrow_up`) | `crates/capcut-app/src/editor_icons.rs` |
| `#787` | Solver trajektori Stabilize pure-Rust terverifikasi Rust Anything + `stabilize_motion_signature` | `crates/timeline/src/stabilize.rs`, `clip.rs`, `lib.rs` |
| `#788` | Worker `.trf` `vidstabdetect` real, cache disk permanen, pembatalan kooperatif, & perpindahan level O(1) | `crates/capcut-app/src/editor/video_basic_workers.rs`, `mod.rs`, `video_transform_ui.rs`, `timeline_toolbar.rs` |
| `#789` | Live Player UV warp bebas tepi hitam (`apply_stabilize_uv_crop`) & hook ekspor `vidstabtransform` | `crates/capcut-app/src/editor/player.rs`, `export_dialog.rs` |
| `#790` | Ringkasan header `Processing %.1f%`, opacity `Level` 0.3 saat nonaktif, tooltip, & drop shadow dropdown | `crates/capcut-app/src/video_blend_ui.rs`, `video_inspector.rs`, `editor/mod.rs` |
| `#791` | Header Player `TaskCenterComboBox` & popup `TaskCenterPanel` dengan ring progres & tombol batal `[×]` | `crates/capcut-app/src/editor/player.rs`, `editor_icons.rs`, `mod.rs`, `video_basic_workers.rs` |
| `#792` | Transisi pill header klip Timeline `[Applying...]` -> `[Stabilize]` | `crates/capcut-app/src/editor/timeline.rs` |
| `#793` | Uji paritas headless Inspector, Player TaskCenter, pembatalan `[×]`, 3.0s hold, & badge Timeline | `crates/capcut-app/src/editor/tests.rs`, `player.rs` |
| `#794` | Uji integrasi FFmpeg `.trf` real, perpindahan level O(1), toast putih, UV warp monoton, & ekspor `vidstabtransform` | `crates/capcut-app/src/editor/tests.rs` |
| `#795` | Laporan arsitektur & paritas REA + Rust Anything serta verifikasi penuh seluruh workspace | `docs/architecture/video-basic-stabilize-rea-parity.md` |
