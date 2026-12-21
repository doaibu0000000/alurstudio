# CapCut Desktop 10.0 Built-in Screen Recorder — REA & Rust Anything Parity

Status: active

Dokumen ini mendokumentasikan arsitektur, ekstraksi Reverse Engineering (`VECreator.dll` pada CapCut Desktop `10.0.0.4298`), verifikasi numerik melalui **Rust Anything**, serta implementasi end-to-end fitur **`Media > Record`** (Built-in Screen Recorder) di **AlurStudio**.

---

## 1. Ground Truth REA (`CapCut Desktop 10.0.0.4298`)

Seluruh struktur UI, label `en.po`, timer countdown, dan 14 ikon SVG diekstrak langsung dari Qt RCC di dalam `VECreator.dll`:

| Komponen CapCut (`VECreator.dll`) | Implementasi AlurStudio |
|---|---|
| `GeneralBiz/resources/VideoRecord/*.svg` (`moveItem.svg`, `cameraOn/Off`, `microphoneOn/Off`, `startRecording.svg`, `recordPauseBtn.svg`, `recordRestartBtn.svg`, `recordStopBtn.svg`, `rangeSliderLeft/Right.svg`, `arrowUp.svg`) | [`crates/capcut-app/src/editor_icons.rs`](../../crates/capcut-app/src/editor_icons.rs) |
| `RecordArea.qml` (`MaskRect` opacity `0.6`, 1px white border, 8 resize handles, `{w}*{h}` white dimension badge `height: 25`, `240×240` translucent dark `3-2-1` countdown circle) | [`crates/capcut-app/src/screen_recorder_ui.rs`](../../crates/capcut-app/src/screen_recorder_ui.rs) |
| `VideoRecordSystemWindow.qml` (countdown timing: `3` @ `0..1s`, `2` @ `1..2s`, `1` @ `2..2.4s`, hide @ `2.4s`, start capture @ `3.0s`; panel anchor `y = bottom + 16` or tucked inside bottom) | [`crates/timeline/src/screen_record.rs`](../../crates/timeline/src/screen_record.rs) & [`crates/capcut-app/src/screen_recorder_ui.rs`](../../crates/capcut-app/src/screen_recorder_ui.rs) |
| `VideoRecordPanel.qml` (`height: 60`, `radius: 12`, `#1F1F23`, drag grip, camera/mic toggle + device popups, red `● Start recording` CTA in Init; `HH:MM:SS / 02:00:00` + `Pause`/`Resume` + `Stop recording` `#AE1C1C` during capture) | [`crates/capcut-app/src/screen_recorder_ui.rs`](../../crates/capcut-app/src/screen_recorder_ui.rs) |
| `RecordPlaybackWindow.qml` (`600×731` modal `Screen recording`, 16:9 live preview, `26px` filmstrip scrubber with `12×28` trim handles & `5px` white playhead, `HH:MM:SS:FF` transport, `Download` Explorer folder picker + reveal, cyan `Edit more`, `✦ Recommended tools for your recording` > `Text to speech`) | [`crates/capcut-app/src/screen_recorder_review.rs`](../../crates/capcut-app/src/screen_recorder_review.rs) |

---

## 2. Verifikasi Rust Anything

Seluruh logika geometri, countdown, timecode, dan trim range diverifikasi dengan **Rust Anything** (`rust-anything bridge` + `rust-anything record --from-tests`, **1.648 recorded cases, 0 failures**) sebelum diwujudkan sebagai pure-Rust domain module di [`crates/timeline/src/screen_record.rs`](../../crates/timeline/src/screen_record.rs):

- `clamp_even_capture_rect` — menjaga ukuran genap (`>= 64×64`) agar `gdigrab` + `libx264/yuv420p` selalu valid.
- `move_capture_rect` & `resize_capture_rect` — mendukung seluruh 8 handle sudut/sisi serta clamping layar.
- `compute_size_badge_pos` & `compute_record_panel_pos` — penempatan badge `{w}*{h}` (`8px` atas / flip ke dalam jika `y < 33`) dan floating control bar (`16px` bawah / flip ke dalam dekat batas bawah).
- `countdown_state_at` — transisi tepat `3 -> 2 -> 1` dengan early-hide pada `2400ms` dan mulai rekam pada `3000ms`.
- `format_record_elapsed`, `format_playback_timecode`, dan `compute_trim_range`.

---

## 3. Arsitektur Capture & Batas Dependensi

Mengikuti aturan dependensi satu arah pada `AGENTS.md` (`capcut-app -> timeline / media / audio -> capcut-core`) tanpa menambah dependensi crate eksternal baru:

1. **Transparansi & Click-Through**:
   - `AlurStudioApp::clear_color` mengembalikan `[0.0, 0.0, 0.0, 0.0]` saat overlay desktop aktif sehingga viewport `.with_transparent(true)` benar-benar transparan per-pixel di atas desktop Windows.
   - Begitu countdown/perekaman dimulai, overlay mengaktifkan `ViewportCommand::MousePassthrough(true)` sehingga pengguna bebas mengoperasikan jendela desktop mana pun.
   - Baik overlay maupun floating control bar dipasangi Win32 `SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE)` (`0x11`) agar tidak pernah ikut terekam dalam video hasil capture.
2. **FFmpeg `gdigrab` Multi-Segment Engine ([`screen_recorder_engine.rs`](../../crates/capcut-app/src/screen_recorder_engine.rs))**:
   - Perekaman real `gdigrab` pada koordinat fisik `(offset_x, offset_y, even_w, even_h)` @ `30fps` (+ opsional mikrofon DirectShow `-f dshow`).
   - **Pause / Resume** menutup segmen aktif secara graceful lewat `"q\n"` ke `stdin` (menjamin atom `moov` utuh), lalu **Stop** menyatukan segmen dengan FFmpeg concat demuxer (`-c copy -movflags +faststart`) ke `%LOCALAPPDATA%\AlurStudio\User Data\Recordings\screen_<unix_ms>.mp4`.
   - **Download** menggunakan dialog Vista+ `IFileOpenDialog` (`FOS_PICKFOLDERS`) di `export_dialog::pick_folder_blocking`, mengekspor video penuh/ter-trim, lalu membuka Windows Explorer (`/select,<path>`).
   - **Edit more / Text to speech** memasukkan rekaman langsung ke `Media > Import > Media` + Timeline dengan decode thumbnail/filmstrip/waveform di background.

---

## 4. Audit Paritas Visual & Interaksi (`PR #815`–`#819`)

Berdasarkan audit frame demi frame terhadap rekaman uji coba langsung dibandingkan dengan `RecordArea.qml`, `VEBoxFrame.qml`, `VideoRecordSystemWindow.qml`, dan `VideoRecordPanel.qml` dari `VECreator.dll`:

1. **Fase Awal `HoverWindow` (`RecordArea.qml:109-201`)**:
   - Mengenumerasi jendela desktop teratas dalam Z-order nyata melalui Win32 `EnumWindows` + `DWMWA_CLOAKED` + `DWMWA_EXTENDED_FRAME_BOUNDS` (shadow-free) di `screen_recorder_engine::enumerate_visible_desktop_windows`.
   - Menyorot jendela di bawah kursor dengan border **`1px` cyan `#00CAE0`** (`opacity: 0.45`) + area luar gelap 60%, tanpa badge `{w}*{h}`, tanpa handle, dan tanpa `VideoRecordPanel` sampai pengguna melakukan klik 1× (`<10px`) untuk mengunci jendela atau drag (`>=10px`) untuk marquee bebas.
2. **Geometri Handle & Crosshair `VEBoxFrame.qml` (`32-33, 445-676`)**:
   - Sudut lingkaran putih solid **`16×16` (`radius: 8`)** & pil sisi putih solid **`48×16` / `16×48` (`radius: 8`)** tanpa garis tepi gelap (pil sisi disembunyikan saat `w < 100 || h < 100` atau saat menggambar marquee baru).
   - Garis tengah vertikal & horizontal putus-putus putih (`dashPattern: [1, 4]`) selalu tampil pada kotak terkunci (`!isRecording`).
3. **Auto-Hide & Dimensi Ramping `VideoRecordPanel.qml` (`80-417`)**:
   - Control bar otomatis tersembunyi saat kotak sedang digeser/di-resize (`adjustingArea(true)`), lalu muncul kembali di posisi baru saat dilepas.
   - Kapsul borderless `#16161A` (`radius: 12`, tinggi `60px`) dengan lebar ramping **`357px`** (Init, berakhir di tombol merah `● Start recording` tanpa tombol `[×]` tambahan) dan **`429px`** (Recording/Paused).

---

## 5. Ringkasan PR & Verifikasi

- **PR #805**: 14 ikon SVG `VideoRecord` & `RecordPlaybackWindow` dari `VECreator.dll`
- **PR #806**: Domain & math `timeline::screen_record` terverifikasi Rust Anything (1.648 kasus)
- **PR #807**: Engine capture FFmpeg `gdigrab`, Pause/Resume concat, `WDA_EXCLUDEFROMCAPTURE`, filmstrip & trim export
- **PR #808**: Overlay pemilihan area `RecordArea.qml` + countdown `3-2-1` + `MousePassthrough`
- **PR #809**: Floating control bar `VideoRecordPanel.qml` + device dropdown
- **PR #810**: Modal `Screen recording` (`RecordPlaybackWindow.qml`) live playback, filmstrip trim, `Download`, `Edit more`, `Text to speech`
- **PR #811**: Wiring tombol `Media > Record` (empty card + toolbar), shortcut `Shift+Ctrl+R` / `tl_record_screen`, `clear_color`, dan impor langsung ke Timeline
- **PR #812–#813**: Tes headless UI + tes integrasi E2E FFmpeg `gdigrab` nyata
- **PR #814**: Laporan arsitektur & paritas REA awal
- **PR #815**: Ekstensi `timeline::screen_record` (HoverWindow Z-order hit-test, click-vs-marquee `<10px`, `VEBoxFrame` 16×48, lebar `VideoRecordPanel`) terverifikasi Rust Anything (968 kasus tambahan, 96% line coverage)
- **PR #816**: Detektor jendela desktop Z-order Win32 (`EnumWindows` + `DWMWA_CLOAKED` + `DWMWA_EXTENDED_FRAME_BOUNDS`)
- **PR #817**: Implementasi penuh fase `HoverWindow`, handle `VEBoxFrame` 16×16 / 48×16, crosshair `[1, 4]`, auto-hide bar saat drag, dan `VideoRecordPanel` ramping `357×60` / `429×60`
- **PR #818**: Tes headless menyeluruh untuk HoverWindow cyan snap, klik kunci, `VEBoxFrame` 16×48 + crosshair, klik kanan batal, dan marquee drag
- **PR #819**: Pembaruan dokumentasi audit & verifikasi penuh workspace (`cargo check --workspace` & `cargo test --workspace`)
