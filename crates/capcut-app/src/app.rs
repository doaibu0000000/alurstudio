use std::sync::Arc;
#[cfg(target_os = "windows")]
use std::sync::OnceLock;

use capcut_core::account::AccountSummary;
use capcut_core::editor::{AppScreen, EditorLayoutMetrics, EditorPalette};
use timeline::EditorWorkspaceState;
use capcut_core::header::HeaderState;
use capcut_core::nav::SidebarNavItem;
use capcut_core::theme::{LayoutMetrics, Palette, Rgb};
use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, FontData, FontDefinitions, FontFamily, Frame, Margin,
    Pos2, Rect, ResizeDirection, Sense, Stroke, ViewportCommand,
};

use crate::{cleartype_text, editor, editor_icons, header, home, project_persistence, svg_icons};

/// Custom font family name for the top-left AlurStudio brand wordmark.
pub const BRAND_FONT_FAMILY: &str = "AlurStudioBrand";
/// Bold (`weight: 700`) UI display font family (`Segoe UI Bold` on Windows) for large bold
/// overlays such as CapCut 10.2's `120px` Screen Recorder `3 -> 2 -> 1` countdown numerals.
pub const BOLD_FONT_FAMILY: &str = "AlurStudioBold";
/// Custom geometric sans font family name for hero headings like "Create project".
pub const HERO_FONT_FAMILY: &str = "AlurStudioHero";
/// Custom geometric sans medium font family name for UI labels and buttons.
pub const MEDIUM_FONT_FAMILY: &str = "AlurStudioMedium";
/// Custom geometric sans regular font family name for clean body/status copy.
pub const BODY_FONT_FAMILY: &str = "AlurStudioBody";
/// Default Player Text `"System"` font family (`Metropolis Medium` loaded at runtime from local
/// CapCut `Resources/Font/SystemFont/en.ttf` when installed on Windows, cleanly falling back to
/// bundled `Inter-Medium` + `Segoe UI` so no proprietary font binaries are stored in the repo).
pub const CAPTION_SYSTEM_FONT_FAMILY: &str = "AlurStudioSystemText";

/// Converts a framework-agnostic RGB token into an opaque `egui::Color32`.
pub const fn rgb(color: Rgb) -> Color32 {
    Color32::from_rgb(color.r, color.g, color.b)
}

/// CPU-side Home startup assets prepared in parallel on background cores while `eframe`
/// initializes the native window and OpenGL context.
pub struct StartupPrewarm {
    fonts: FontDefinitions,
    brand_mark: Option<egui::ColorImage>,
    profile_avatar: Option<egui::ColorImage>,
    promo_banner_1: Option<egui::ColorImage>,
    hero_banner: (usize, usize, egui::ColorImage),
    sidebar_icons: svg_icons::PrewarmedSidebarIcons,
    projects_root: String,
    saved_projects: Vec<timeline::SavedProjectSummary>,
}

impl StartupPrewarm {
    /// Launches parallel CPU pre-warming of DirectWrite, Home fonts, visible Home PNGs, hero
    /// banner SDF, saved project index, and all 53 Home SVG icons immediately at `main()`.
    /// Hidden promo slide 2 and Invite modal PNGs decode lazily on demand.
    pub fn spawn(win_w: f32, dpi_scale: f32) -> std::thread::JoinHandle<Self> {
        std::thread::spawn(move || {
            let projects_root = default_projects_root();
            let projects_root_ref = projects_root.as_str();
            let (fonts, brand_mark, profile_avatar, promo_banner_1, hero_banner, sidebar_icons, saved_projects) =
                std::thread::scope(|s| {
                    let dw_h = s.spawn(cleartype_text::prewarm_directwrite);
                    let fonts_h = s.spawn(home_startup_font_definitions);
                    let hero_h = s.spawn(|| home::prewarm_hero_banner_image(win_w, dpi_scale));
                    let projects_h = s.spawn(|| timeline::list_saved_projects(projects_root_ref));
                    let pngs_h = s.spawn(|| {
                        (
                            decode_png_color_image(include_bytes!("../assets/brand-mark.png")),
                            decode_png_color_image(include_bytes!("../assets/profile-avatar.png")),
                            decode_png_color_image(include_bytes!("../assets/promo-banner-1.png")),
                        )
                    });
                    let sidebar_icons =
                        svg_icons::PrewarmedSidebarIcons::rasterize_parallel_for_scale(dpi_scale);
                    let _ = dw_h.join();
                    let fonts = fonts_h.join().unwrap_or_else(|_| home_startup_font_definitions());
                    let hero_banner = hero_h
                        .join()
                        .unwrap_or_else(|_| home::prewarm_hero_banner_image(win_w, dpi_scale));
                    let saved_projects = projects_h.join().unwrap_or_default();
                    let (brand_mark, profile_avatar, promo_banner_1) =
                        pngs_h.join().unwrap_or((None, None, None));
                    (
                        fonts,
                        brand_mark,
                        profile_avatar,
                        promo_banner_1,
                        hero_banner,
                        sidebar_icons,
                        saved_projects,
                    )
                });
            Self {
                fonts,
                brand_mark,
                profile_avatar,
                promo_banner_1,
                hero_banner,
                sidebar_icons,
                projects_root,
                saved_projects,
            }
        })
    }
}

/// CPU-only Editor icons & font definitions prepared asynchronously on background cores once
/// Home Frame 1 is already painted on screen so clicking "+ Create project" opens instantaneously.
struct EditorBackgroundPrewarm {
    icons: editor_icons::PrewarmedEditorIcons,
    fonts: FontDefinitions,
}

impl EditorBackgroundPrewarm {
    fn spawn(dpi_scale: f32) -> Option<std::thread::JoinHandle<Self>> {
        std::thread::Builder::new()
            .name("alur-editor-prewarm".to_owned())
            .spawn(move || {
                std::thread::scope(|s| {
                    let fonts_h = s.spawn(base_font_definitions);
                    let icons = editor_icons::PrewarmedEditorIcons::rasterize_parallel_for_scale(
                        dpi_scale,
                    );
                    let fonts = fonts_h.join().unwrap_or_else(|_| base_font_definitions());
                    Self { icons, fonts }
                })
            })
            .ok()
    }
}

/// Top-level Rust + egui application state for AlurStudio.
pub struct AlurStudioApp {
    screen: AppScreen,
    header_state: HeaderState,
    account_summary: AccountSummary,
    active_nav: SidebarNavItem,
    more_tools_expanded: bool,
    promo_slide: usize,
    home_state: home::HomeWorkspaceState,
    editor_state: EditorWorkspaceState,
    editor_ui: editor::EditorUiState,
    project_autosave: project_persistence::ProjectAutoSaveManager,
    editor_shortcuts_loaded: bool,
    editor_fonts_augmented: bool,
    home_frames_painted: u8,
    editor_prewarm: Option<std::thread::JoinHandle<EditorBackgroundPrewarm>>,
    pending_memory_trim_at: Option<f64>,
    was_playing: bool,
    suite_textures: home::SuiteTextures,
    sidebar_icons: svg_icons::SidebarIconTextures,
    /// Lazily uploaded on first Editor launch from background-prewarmed / SSD-cached Editor SVGs.
    editor_icons: Option<editor_icons::EditorIconTextures>,
    cleartype_text: cleartype_text::ClearTypeTextCache,
    brand_mark: Option<egui::TextureHandle>,
    profile_avatar: Option<egui::TextureHandle>,
}

impl AlurStudioApp {
    /// Initializes dark teal visuals, Windows Segoe UI fonts, and shell state using pre-warmed
    /// parallel assets so Home opens immediately with zero Editor overhead.
    pub fn new_with_prewarm(
        cc: &eframe::CreationContext<'_>,
        prewarm: Option<StartupPrewarm>,
    ) -> Self {
        let pre = prewarm.unwrap_or_else(|| {
            StartupPrewarm::spawn(
                LayoutMetrics::DEFAULT_WINDOW_WIDTH,
                cc.egui_ctx.pixels_per_point(),
            )
            .join()
            .expect("startup prewarm")
        });
        cc.egui_ctx.set_fonts(pre.fonts);

        let mut visuals = egui::Visuals::dark();
        visuals.window_fill = rgb(Palette::BG_WINDOW);
        visuals.panel_fill = rgb(Palette::BG_WINDOW);
        visuals.extreme_bg_color = rgb(Palette::BG_WINDOW);
        visuals.override_text_color = Some(rgb(Palette::TEXT_PRIMARY));
        cc.egui_ctx.set_visuals(visuals);
        // Disable egui's global `Ctrl++`/`Ctrl+-` UI scaling so those shortcuts zoom the Timeline natively (CapCut parity).
        cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);

        let upload_opt = |id: &str, img: Option<egui::ColorImage>| {
            img.map(|ci| cc.egui_ctx.load_texture(id, ci, egui::TextureOptions::LINEAR))
        };
        let brand_mark = upload_opt("alurstudio_brand_mark", pre.brand_mark);
        let profile_avatar = upload_opt("alurstudio_profile_avatar", pre.profile_avatar);
        let suite_textures = home::SuiteTextures::from_startup_prewarm(upload_opt(
            "alurstudio_promo_banner_1",
            pre.promo_banner_1,
        ));

        let projects_root = pre.projects_root;
        let mut home_state = home::HomeWorkspaceState::default();
        home_state.seed_saved_projects(projects_root.clone(), pre.saved_projects);
        home_state
            .project_cover_textures
            .prewarm_covers(&cc.egui_ctx, &home_state.saved_projects, 16);
        home_state.spawn_async_trash_sync(&cc.egui_ctx);
        let (hb_w, hb_h, hb_img) = pre.hero_banner;
        home_state
            .create_banner_textures
            .seed_hero_idle(&cc.egui_ctx, hb_w, hb_h, hb_img);

        let sidebar_icons =
            svg_icons::SidebarIconTextures::from_prewarmed(&cc.egui_ctx, pre.sidebar_icons);
        // Placeholder workspace while on Home (zero extra disk scans; `open_new_editor_project`
        // allocates the final unique name when the user enters the Editor).
        let editor_state =
            EditorWorkspaceState::new_project(default_draft_name(), projects_root.clone());
        editor::set_active_project_cache_scope(&editor_state.draft_id);
        let editor_ui = editor::EditorUiState::default();
        let mut project_autosave = project_persistence::ProjectAutoSaveManager::default();
        project_autosave.reset_for_workspace(&editor_state);

        #[cfg(target_os = "windows")]
        configure_windows_surface(capcut_core::APP_NAME);

        // Sweep any orphaned per-session Reverse temp folders & stale/legacy per-project caches
        // left behind by previous app launches or expired Trash items.
        #[cfg(not(test))]
        {
            editor::reverse_worker::cleanup_stale_reverse_cache_on_startup();
            editor::cleanup_stale_project_caches_on_startup(
                projects_root,
                editor_state.draft_id.clone(),
            );
        }

        Self {
            screen: AppScreen::Home,
            header_state: HeaderState::default(),
            account_summary: AccountSummary::default(),
            active_nav: SidebarNavItem::default(),
            more_tools_expanded: true,
            promo_slide: 0,
            home_state,
            editor_state,
            editor_ui,
            project_autosave,
            editor_shortcuts_loaded: false,
            editor_fonts_augmented: false,
            home_frames_painted: 0,
            editor_prewarm: None,
            pending_memory_trim_at: None,
            was_playing: false,
            suite_textures,
            sidebar_icons,
            editor_icons: None,
            cleartype_text: cleartype_text::ClearTypeTextCache::default(),
            brand_mark,
            profile_avatar,
        }
    }

    fn flush_active_editor_project(&mut self) -> bool {
        if self.screen != AppScreen::Editor {
            return false;
        }
        let saved = self
            .project_autosave
            .flush_now(&mut self.editor_state)
            .ok()
            .flatten()
            .is_some();
        if saved {
            let root = default_projects_root();
            self.home_state.refresh_projects(&root);
        }
        saved
    }

    fn enter_editor_chrome(&mut self, ui: &egui::Ui, is_maximized: bool) {
        let prewarmed = self.editor_prewarm.take().and_then(|h| h.join().ok());
        let (pre_icons, pre_fonts) = match prewarmed {
            Some(pre) => (Some(pre.icons), Some(pre.fonts)),
            None => (None, None),
        };
        if !self.editor_fonts_augmented {
            self.editor_fonts_augmented = true;
            ui.ctx()
                .set_fonts(pre_fonts.unwrap_or_else(base_font_definitions));
        }
        if self.editor_icons.is_none() {
            self.editor_icons = Some(match pre_icons {
                Some(icons) => editor_icons::EditorIconTextures::from_prewarmed(ui.ctx(), icons),
                None => editor_icons::EditorIconTextures::load(ui.ctx()),
            });
        }
        self.header_state.clear_utility();
        self.screen = AppScreen::Editor;

        let mut visuals = egui::Visuals::dark();
        visuals.window_fill = rgb(EditorPalette::PANEL_BG);
        visuals.panel_fill = rgb(EditorPalette::WINDOW_BG);
        visuals.extreme_bg_color = rgb(EditorPalette::WINDOW_BG);
        visuals.override_text_color = Some(rgb(EditorPalette::TEXT_PRIMARY));
        ui.ctx().set_visuals(visuals);

        #[cfg(target_os = "windows")]
        set_main_window_chrome(
            capcut_core::APP_NAME,
            MAIN_WINDOW_CORNER_PREFERENCE,
            EDITOR_WINDOW_BORDER_COLORREF,
            0x001C_1C1C,
        );

        ui.send_viewport_cmd(ViewportCommand::MinInnerSize(egui::Vec2::new(
            EditorLayoutMetrics::MIN_WINDOW_WIDTH,
            EditorLayoutMetrics::MIN_WINDOW_HEIGHT,
        )));
        if !is_maximized {
            let (w, h, pos) = editor_window_geometry();
            ui.send_viewport_cmd(ViewportCommand::InnerSize(egui::Vec2::new(w, h)));
            if let Some(p) = pos {
                ui.send_viewport_cmd(ViewportCommand::OuterPosition(Pos2::new(p[0], p[1])));
            }
        }
    }

    fn schedule_memory_trim(&mut self, ctx: &egui::Context, delay_secs: f64) {
        let now = ctx.input(|i| i.time);
        let target = now + delay_secs.max(0.1);
        self.pending_memory_trim_at = Some(match self.pending_memory_trim_at {
            Some(existing) => existing.max(target),
            None => target,
        });
    }

    fn take_preserved_shortcuts(&mut self) -> crate::shortcuts_dialog::ShortcutsState {
        if self.editor_shortcuts_loaded {
            self.editor_ui.shortcuts_state.clone()
        } else {
            self.editor_shortcuts_loaded = true;
            crate::shortcuts_dialog::ShortcutsState::load_or_default()
        }
    }

    fn open_new_editor_project(&mut self, ui: &egui::Ui, is_maximized: bool) {
        if self.screen == AppScreen::Editor {
            self.flush_active_editor_project();
        }
        editor::cancel_all_project_workers(&mut self.editor_ui);
        let projects_root = default_projects_root();
        let unique_name = if self.home_state.trash_synced {
            timeline::allocate_unique_draft_name_from_lists(
                &projects_root,
                &default_draft_name(),
                &self.home_state.saved_projects,
                &self.home_state.trashed_projects,
            )
        } else {
            timeline::allocate_unique_draft_name(&projects_root, &default_draft_name())
        };
        self.editor_state = EditorWorkspaceState::new_project(unique_name, projects_root);
        editor::set_active_project_cache_scope(&self.editor_state.draft_id);
        let preserved_shortcuts = self.take_preserved_shortcuts();
        self.editor_ui = editor::EditorUiState::with_shortcuts(preserved_shortcuts);
        self.project_autosave.reset_for_workspace(&self.editor_state);
        self.enter_editor_chrome(ui, is_maximized);
        self.schedule_memory_trim(ui.ctx(), 2.2);
    }

    fn open_saved_editor_project(&mut self, draft_id: &str, ui: &egui::Ui, is_maximized: bool) {
        let projects_root = default_projects_root();
        match timeline::load_project_workspace(&projects_root, draft_id) {
            Ok(loaded_state) => {
                editor::cancel_all_project_workers(&mut self.editor_ui);
                self.editor_state = loaded_state;
                editor::set_active_project_cache_scope(&self.editor_state.draft_id);
                let preserved_shortcuts = self.take_preserved_shortcuts();
                self.editor_ui = editor::EditorUiState::with_shortcuts(preserved_shortcuts);
                self.editor_ui
                    .hydrate_reopened_project(&self.editor_state, ui.ctx());
                self.project_autosave.reset_for_workspace(&self.editor_state);
                self.enter_editor_chrome(ui, is_maximized);
                self.schedule_memory_trim(ui.ctx(), 2.2);
            }
            Err(_) => {
                self.home_state.refresh_projects(&projects_root);
                self.home_state
                    .show_toast("Project could not be opened", ui.input(|i| i.time));
            }
        }
    }

    fn return_to_home(&mut self, ui: &egui::Ui, is_maximized: bool) {
        let saved = self.flush_active_editor_project();
        editor::cancel_all_project_workers(&mut self.editor_ui);
        let projects_root = default_projects_root();
        self.home_state.refresh_projects(&projects_root);
        if saved {
            self.home_state
                .show_toast("Saved to project", ui.input(|i| i.time));
        }

        self.screen = AppScreen::Home;
        let preserved_shortcuts = self.editor_ui.shortcuts_state.clone();
        self.editor_ui = editor::EditorUiState::with_shortcuts(preserved_shortcuts);
        self.cleartype_text.clear();
        clear_project_temp_textures(ui.ctx());
        trim_process_memory();
        // Run a second one-shot compaction after `egui_glow` finishes `glDeleteTextures` for the
        // dropped Editor texture handles on the next paint pass.
        self.schedule_memory_trim(ui.ctx(), 0.6);

        let mut visuals = egui::Visuals::dark();
        visuals.window_fill = rgb(Palette::BG_WINDOW);
        visuals.panel_fill = rgb(Palette::BG_WINDOW);
        visuals.extreme_bg_color = rgb(Palette::BG_WINDOW);
        visuals.override_text_color = Some(rgb(Palette::TEXT_PRIMARY));
        ui.ctx().set_visuals(visuals);

        #[cfg(target_os = "windows")]
        set_main_window_chrome(
            capcut_core::APP_NAME,
            MAIN_WINDOW_CORNER_PREFERENCE,
            MAIN_WINDOW_BORDER_COLORREF,
            0x001D_1900,
        );

        let (w, h, pos) = home_window_geometry();
        ui.send_viewport_cmd(ViewportCommand::MinInnerSize(egui::Vec2::new(w, h)));
        if !is_maximized {
            ui.send_viewport_cmd(ViewportCommand::InnerSize(egui::Vec2::new(w, h)));
            if let Some(p) = pos {
                ui.send_viewport_cmd(ViewportCommand::OuterPosition(Pos2::new(p[0], p[1])));
            }
        }
    }
}

/// Returns today's local `MMDD` draft name (matching CapCut's automatic `"1211"` naming).
fn default_draft_name() -> String {
    #[cfg(target_os = "windows")]
    {
        #[repr(C)]
        #[derive(Default)]
        struct SystemTime {
            year: u16,
            month: u16,
            day_of_week: u16,
            day: u16,
            hour: u16,
            minute: u16,
            second: u16,
            milliseconds: u16,
        }
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetLocalTime(lp_system_time: *mut SystemTime);
        }
        let mut st = SystemTime::default();
        // SAFETY: `st` is a valid stack-allocated Win32 SYSTEMTIME struct.
        unsafe { GetLocalTime(&mut st) };
        if (1..=12).contains(&st.month) && (1..=31).contains(&st.day) {
            return format!("{:02}{:02}", st.month, st.day);
        }
    }
    "0101".to_owned()
}

/// Returns the user's forward-slash AlurStudio local drafts directory path.
fn default_projects_root() -> String {
    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        let norm = local_app_data.replace('\\', "/");
        return format!("{norm}/AlurStudio/User Data/Projects/com.alurstudio.draft");
    }
    "C:/Users/User/AppData/Local/AlurStudio/User Data/Projects/com.alurstudio.draft".to_owned()
}

#[cfg(target_os = "windows")]
fn windows_work_area_logical() -> Option<(f32, f32, f32, f32)> {
    #[repr(C)]
    #[derive(Default)]
    struct WinRect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn SystemParametersInfoW(
            ui_action: u32,
            ui_param: u32,
            pv_param: *mut WinRect,
            f_win_ini: u32,
        ) -> i32;
        fn GetDpiForSystem() -> u32;
    }
    const SPI_GETWORKAREA: u32 = 0x0030;
    let mut rect = WinRect::default();
    // SAFETY: `rect` points to a valid stack-allocated Win32 RECT.
    if unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut rect, 0) } == 0 {
        return None;
    }
    // SAFETY: Pure Win32 DPI query with no pointer arguments.
    let scale = unsafe { GetDpiForSystem() }.max(96) as f32 / 96.0;
    Some((
        rect.left as f32 / scale,
        rect.top as f32 / scale,
        (rect.right - rect.left) as f32 / scale,
        (rect.bottom - rect.top) as f32 / scale,
    ))
}

fn editor_window_geometry() -> (f32, f32, Option<[f32; 2]>) {
    #[cfg(target_os = "windows")]
    if let Some((wx, wy, ww, wh)) = windows_work_area_logical() {
        let (w, h) = EditorLayoutMetrics::window_size_for_work_area(ww, wh);
        return (w, h, Some([(wx + (ww - w) * 0.5).round(), (wy + (wh - h) * 0.5).round()]));
    }
    (
        EditorLayoutMetrics::MIN_WINDOW_WIDTH,
        EditorLayoutMetrics::MIN_WINDOW_HEIGHT,
        None,
    )
}

fn home_window_geometry() -> (f32, f32, Option<[f32; 2]>) {
    #[cfg(target_os = "windows")]
    if let Some((wx, wy, ww, wh)) = windows_work_area_logical() {
        let (w, h) = LayoutMetrics::window_size_for_work_area(ww, wh);
        return (w, h, Some([(wx + (ww - w) * 0.5).round(), (wy + (wh - h) * 0.5).round()]));
    }
    (
        LayoutMetrics::DEFAULT_WINDOW_WIDTH,
        LayoutMetrics::DEFAULT_WINDOW_HEIGHT,
        None,
    )
}

fn decode_png_color_image(bytes: &[u8]) -> Option<egui::ColorImage> {
    let icon = eframe::icon_data::from_png_bytes(bytes).ok()?;
    Some(egui::ColorImage::from_rgba_unmultiplied(
        [icon.width as usize, icon.height as usize],
        &icon.rgba,
    ))
}

#[cfg(target_os = "windows")]
fn is_valid_sfnt_header(bytes: &[u8]) -> bool {
    bytes.len() >= 12
        && matches!(
            &bytes[..4],
            b"\x00\x01\x00\x00" | b"OTTO" | b"true" | b"ttcf"
        )
}

#[cfg(target_os = "windows")]
fn read_capcut_system_font_bytes() -> Option<Vec<u8>> {
    let local_app_data = std::env::var_os("LOCALAPPDATA")?;
    let apps_dir = std::path::PathBuf::from(local_app_data)
        .join("CapCut")
        .join("Apps");
    let entries = std::fs::read_dir(apps_dir).ok()?;
    let mut candidates: Vec<(Vec<u32>, std::path::PathBuf)> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let font_path = path.join("Resources").join("Font").join("SystemFont").join("en.ttf");
        if !font_path.is_file() {
            continue;
        }
        let ver: Vec<u32> = entry
            .file_name()
            .to_string_lossy()
            .split('.')
            .map(|part| part.parse::<u32>().unwrap_or(0))
            .collect();
        candidates.push((ver, font_path));
    }
    candidates.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, font_path) in candidates {
        if let Ok(bytes) = std::fs::read(&font_path) {
            if is_valid_sfnt_header(&bytes) {
                return Some(bytes);
            }
        }
    }
    None
}

#[cfg(target_os = "windows")]
fn cached_capcut_system_font_data() -> Option<Arc<FontData>> {
    static CACHE: OnceLock<Option<Arc<FontData>>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            read_capcut_system_font_bytes().map(|bytes| Arc::new(FontData::from_owned(bytes)))
        })
        .clone()
}

#[cfg(target_os = "windows")]
fn cached_windows_font_data(
    cell: &'static OnceLock<Option<Arc<FontData>>>,
    path: &str,
) -> Option<Arc<FontData>> {
    cell.get_or_init(|| {
        std::fs::read(path)
            .ok()
            .map(|bytes| Arc::new(FontData::from_owned(bytes)))
    })
    .clone()
}

#[cfg(target_os = "windows")]
fn cached_segoe_ui_font_data() -> Option<Arc<FontData>> {
    static CACHE: OnceLock<Option<Arc<FontData>>> = OnceLock::new();
    cached_windows_font_data(&CACHE, r"C:\Windows\Fonts\segoeui.ttf")
}

#[cfg(target_os = "windows")]
fn cached_segoe_ui_semibold_font_data() -> Option<Arc<FontData>> {
    static CACHE: OnceLock<Option<Arc<FontData>>> = OnceLock::new();
    cached_windows_font_data(&CACHE, r"C:\Windows\Fonts\seguisb.ttf")
}

#[cfg(target_os = "windows")]
fn cached_segoe_ui_bold_font_data() -> Option<Arc<FontData>> {
    static CACHE: OnceLock<Option<Arc<FontData>>> = OnceLock::new();
    cached_windows_font_data(&CACHE, r"C:\Windows\Fonts\segoeuib.ttf")
}

/// Builds ultra-light Home startup `FontDefinitions` (`Inter-*` + `Segoe UI` only, skipping the
/// 4 bundled `epaint_default_fonts` TTFs and the CapCut `SystemFont/en.ttf` scan until entering
/// the Editor workspace) so Frame 1 font atlas build completes in a few milliseconds.
fn home_startup_font_definitions() -> FontDefinitions {
    build_font_definitions(false, false)
}

/// Builds the baseline `FontDefinitions` (`Inter-*` geometric UI fonts + Windows `Segoe UI`
/// UI/Brand families + runtime CapCut `SystemFont/en.ttf` for Player `"System"` text overlays)
/// used in the Editor and when augmenting dynamic caption system fonts.
pub(crate) fn base_font_definitions() -> FontDefinitions {
    build_font_definitions(true, true)
}

fn build_font_definitions(
    include_default_fonts: bool,
    include_capcut_system_font: bool,
) -> FontDefinitions {
    let mut fonts = if include_default_fonts {
        FontDefinitions::default()
    } else {
        FontDefinitions::empty()
    };

    fonts.font_data.insert(
        "inter_semibold".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/Inter-SemiBold.ttf"
        ))),
    );
    fonts.families.insert(
        FontFamily::Name(HERO_FONT_FAMILY.into()),
        vec!["inter_semibold".to_owned()],
    );
    fonts.font_data.insert(
        "inter_medium".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/Inter-Medium.ttf"
        ))),
    );
    fonts.families.insert(
        FontFamily::Name(MEDIUM_FONT_FAMILY.into()),
        vec!["inter_medium".to_owned()],
    );
    fonts.font_data.insert(
        "inter_regular".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/Inter-Regular.ttf"
        ))),
    );
    fonts.families.insert(
        FontFamily::Name(BODY_FONT_FAMILY.into()),
        vec!["inter_regular".to_owned()],
    );

    if !include_default_fonts {
        fonts
            .families
            .insert(FontFamily::Proportional, vec!["inter_regular".to_owned()]);
        fonts
            .families
            .insert(FontFamily::Monospace, vec!["inter_regular".to_owned()]);
    }

    let mut caption_system_chain: Vec<String> = Vec::new();
    #[cfg(target_os = "windows")]
    if include_capcut_system_font {
        if let Some(font_data) = cached_capcut_system_font_data() {
            fonts
                .font_data
                .insert("capcut_system_en".to_owned(), font_data);
            caption_system_chain.push("capcut_system_en".to_owned());
        }
    }
    #[cfg(not(target_os = "windows"))]
    let _ = include_capcut_system_font;
    caption_system_chain.push("inter_medium".to_owned());

    #[cfg(target_os = "windows")]
    {
        if let Some(font_data) = cached_segoe_ui_font_data() {
            fonts.font_data.insert("segoe_ui".to_owned(), font_data);
            if let Some(prop) = fonts.families.get_mut(&FontFamily::Proportional) {
                prop.insert(0, "segoe_ui".to_owned());
            }
            caption_system_chain.push("segoe_ui".to_owned());
        }
        if let Some(font_data) = cached_segoe_ui_semibold_font_data() {
            fonts
                .font_data
                .insert("segoe_ui_semibold".to_owned(), font_data);
            fonts.families.insert(
                FontFamily::Name(BRAND_FONT_FAMILY.into()),
                vec!["segoe_ui_semibold".to_owned()],
            );
        }
        if include_default_fonts {
            if let Some(font_data) = cached_segoe_ui_bold_font_data() {
                fonts
                    .font_data
                    .insert("segoe_ui_bold".to_owned(), font_data);
                fonts.families.insert(
                    FontFamily::Name(BOLD_FONT_FAMILY.into()),
                    vec!["segoe_ui_bold".to_owned()],
                );
            }
        }
    }

    fonts.families.insert(
        FontFamily::Name(CAPTION_SYSTEM_FONT_FAMILY.into()),
        caption_system_chain,
    );

    if !fonts
        .families
        .contains_key(&FontFamily::Name(BRAND_FONT_FAMILY.into()))
    {
        let fallback = fonts
            .families
            .get(&FontFamily::Proportional)
            .cloned()
            .unwrap_or_default();
        fonts
            .families
            .insert(FontFamily::Name(BRAND_FONT_FAMILY.into()), fallback);
    }
    if !fonts
        .families
        .contains_key(&FontFamily::Name(BOLD_FONT_FAMILY.into()))
    {
        let fallback = fonts
            .families
            .get(&FontFamily::Name(HERO_FONT_FAMILY.into()))
            .or_else(|| fonts.families.get(&FontFamily::Proportional))
            .cloned()
            .unwrap_or_default();
        fonts
            .families
            .insert(FontFamily::Name(BOLD_FONT_FAMILY.into()), fallback);
    }

    fonts
}

#[cfg(target_os = "windows")]
static ORIG_WNDPROC: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
#[cfg(target_os = "windows")]
static MODAL_ORIG_WNDPROC: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

#[cfg(target_os = "windows")]
unsafe extern "system" fn modal_nccalcsize_wndproc(
    hwnd: isize,
    msg: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn CallWindowProcW(
            prev: isize,
            hwnd: isize,
            msg: u32,
            wparam: usize,
            lparam: isize,
        ) -> isize;
    }

    const WM_NCCALCSIZE: u32 = 0x0083;
    // Eliminate winit's 1px top non-client strip (`#202020`) on undecorated secondary windows so
    // Windows 11 DWM paints only a single crisp 1px `#2F2F2F` rounded border and 1:1 pixels.
    if msg == WM_NCCALCSIZE && wparam != 0 {
        return 0;
    }

    let orig = MODAL_ORIG_WNDPROC.load(std::sync::atomic::Ordering::Acquire);
    if orig != 0 {
        unsafe { CallWindowProcW(orig, hwnd, msg, wparam, lparam) }
    } else {
        0
    }
}

#[cfg(target_os = "windows")]
unsafe extern "system" fn crisp_nccalcsize_wndproc(
    hwnd: isize,
    msg: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn IsZoomed(hwnd: isize) -> i32;
        fn CallWindowProcW(
            prev_wnd_func: isize,
            hwnd: isize,
            msg: u32,
            wparam: usize,
            lparam: isize,
        ) -> isize;
    }

    const WM_NCCALCSIZE: u32 = 0x0083;
    // Undo winit's `MARKER_UNDECORATED_SHADOW` hack (`top += 1; bottom += 1`), which leaves the
    // OpenGL backbuffer 648px tall inside a 647px DWM presentation rect and vertically blurs every
    // icon, text glyph, and 1px divider across the entire window.
    if msg == WM_NCCALCSIZE && wparam != 0 && unsafe { IsZoomed(hwnd) } == 0 {
        return 0;
    }

    let orig = ORIG_WNDPROC.load(std::sync::atomic::Ordering::Acquire);
    if orig != 0 {
        unsafe { CallWindowProcW(orig, hwnd, msg, wparam, lparam) }
    } else {
        0
    }
}

#[cfg(target_os = "windows")]
const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
#[cfg(target_os = "windows")]
const DWMWA_BORDER_COLOR: u32 = 34;
#[cfg(target_os = "windows")]
const DWMWCP_DONOTROUND: u32 = 1;
#[cfg(target_os = "windows")]
const DWMWCP_ROUND: u32 = 2;
/// CapCut Desktop main window (`HomePageX`): sharp 90° corners (`DWMWCP_DONOTROUND`) with subtle
/// dark teal-charcoal 1px edge (`#182024`, Win32 COLORREF `0x00BBGGRR = 0x0024_2018`).
#[cfg(target_os = "windows")]
const MAIN_WINDOW_CORNER_PREFERENCE: u32 = DWMWCP_DONOTROUND;
#[cfg(target_os = "windows")]
const MAIN_WINDOW_BORDER_COLORREF: u32 = 0x0024_2018;
/// CapCut Desktop Editor window (`MainWindow` / `LVWindow.qml`): sharp 90° corners + 1px `#2E2E2E` (`LVColor.White0A`) border.
#[cfg(target_os = "windows")]
const EDITOR_WINDOW_BORDER_COLORREF: u32 = 0x002E_2E2E;
/// CapCut Desktop floating modal (`HomePageSharedRecordX`): 8px rounded corners (`DWMWCP_ROUND`)
/// with a single crisp 1px `#2F2F2F` border (`0x002F_2F2F`) and no inner egui stroke.
#[cfg(target_os = "windows")]
const MODAL_WINDOW_CORNER_PREFERENCE: u32 = DWMWCP_ROUND;
#[cfg(target_os = "windows")]
const MODAL_WINDOW_BORDER_COLORREF: u32 = 0x002F_2F2F;

#[cfg(target_os = "windows")]
fn configure_windows_surface(app_title: &str) {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::sync::atomic::Ordering;

    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn CreateSolidBrush(color: u32) -> isize;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetActiveWindow() -> isize;
        fn FindWindowW(class_name: *const u16, window_name: *const u16) -> isize;
        fn GetClassLongPtrW(hwnd: isize, index: i32) -> isize;
        fn SetClassLongPtrW(hwnd: isize, index: i32, new_long: isize) -> isize;
        fn SetWindowLongPtrW(hwnd: isize, index: i32, new_long: isize) -> isize;
        fn SetWindowPos(
            hwnd: isize,
            hwnd_insert_after: isize,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            flags: u32,
        ) -> i32;
    }

    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: isize,
            attribute: u32,
            pv_attribute: *const u32,
            cb_attribute: u32,
        ) -> i32;
    }

    let wide: Vec<u16> = OsStr::new(app_title)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: `wide` is NUL-terminated UTF-16; Win32 handles stay valid on this UI thread.
    let hwnd = unsafe {
        let active = GetActiveWindow();
        if active != 0 {
            active
        } else {
            FindWindowW(std::ptr::null(), wide.as_ptr())
        }
    };
    if hwnd == 0 {
        return;
    }

    const GCL_STYLE: i32 = -26;
    const GCLP_HBRBACKGROUND: i32 = -10;
    const GWLP_WNDPROC: i32 = -4;
    const CS_VREDRAW: isize = 0x0001;
    const CS_HREDRAW: isize = 0x0002;
    const SWP_NOSIZE: u32 = 0x0001;
    const SWP_NOMOVE: u32 = 0x0002;
    const SWP_NOZORDER: u32 = 0x0004;
    const SWP_NOACTIVATE: u32 = 0x0010;
    const SWP_FRAMECHANGED: u32 = 0x0020;
    // Win32 COLORREF is 0x00BBGGRR: #00191D => R=0x00, G=0x19, B=0x1D.
    const BG_COLORREF: u32 = 0x001D_1900;

    // SAFETY: `hwnd` is a valid top-level window handle; GDI/DWM handles are valid for process lifetime.
    unsafe {
        if ORIG_WNDPROC.load(Ordering::Acquire) == 0 {
            let prev = SetWindowLongPtrW(
                hwnd,
                GWLP_WNDPROC,
                crisp_nccalcsize_wndproc as *const () as isize,
            );
            if prev != 0 {
                ORIG_WNDPROC.store(prev, Ordering::Release);
            }
        }
        let style = GetClassLongPtrW(hwnd, GCL_STYLE);
        let new_style = style & !(CS_HREDRAW | CS_VREDRAW);
        if new_style != style {
            let _ = SetClassLongPtrW(hwnd, GCL_STYLE, new_style);
        }
        let brush = CreateSolidBrush(BG_COLORREF);
        if brush != 0 {
            let _ = SetClassLongPtrW(hwnd, GCLP_HBRBACKGROUND, brush);
        }
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &MAIN_WINDOW_CORNER_PREFERENCE,
            std::mem::size_of::<u32>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &MAIN_WINDOW_BORDER_COLORREF,
            std::mem::size_of::<u32>() as u32,
        );
        let _ = SetWindowPos(
            hwnd,
            0,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
}

/// Applies CapCut's exact Windows 11 DWM rounded corners (`DWMWCP_ROUND`) and single 1px `#2F2F2F`
/// border to secondary floating modal windows (such as `Share history`), returning the configured
/// `HWND` so repeated frames skip redundant DWM calls until a new modal window is created.
#[cfg(target_os = "windows")]
pub(crate) fn configure_modal_windows_surface(window_title: &str, last_hwnd: isize) -> isize {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn FindWindowW(class_name: *const u16, window_name: *const u16) -> isize;
        fn SetWindowLongPtrW(hwnd: isize, index: i32, new_long: isize) -> isize;
        fn SetWindowPos(
            hwnd: isize,
            hwnd_insert_after: isize,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            flags: u32,
        ) -> i32;
    }

    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: isize,
            attribute: u32,
            pv_attribute: *const u32,
            cb_attribute: u32,
        ) -> i32;
    }

    let wide: Vec<u16> = OsStr::new(window_title)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: `wide` is NUL-terminated UTF-16; `hwnd` is checked for non-zero before DWM calls.
    let hwnd = unsafe { FindWindowW(std::ptr::null(), wide.as_ptr()) };
    if hwnd == 0 || hwnd == last_hwnd {
        return hwnd;
    }

    const GWLP_WNDPROC: i32 = -4;
    const SWP_NOSIZE: u32 = 0x0001;
    const SWP_NOMOVE: u32 = 0x0002;
    const SWP_NOZORDER: u32 = 0x0004;
    const SWP_NOACTIVATE: u32 = 0x0010;
    const SWP_FRAMECHANGED: u32 = 0x0020;

    // SAFETY: `hwnd` is a valid top-level secondary window owned by this process.
    unsafe {
        let hook_ptr = modal_nccalcsize_wndproc as *const () as isize;
        let prev = SetWindowLongPtrW(hwnd, GWLP_WNDPROC, hook_ptr);
        if prev != 0 && prev != hook_ptr {
            MODAL_ORIG_WNDPROC.store(prev, std::sync::atomic::Ordering::Release);
        }
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &MODAL_WINDOW_CORNER_PREFERENCE,
            std::mem::size_of::<u32>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &MODAL_WINDOW_BORDER_COLORREF,
            std::mem::size_of::<u32>() as u32,
        );
        let _ = SetWindowPos(
            hwnd,
            0,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
    hwnd
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn configure_modal_windows_surface(_window_title: &str, last_hwnd: isize) -> isize {
    last_hwnd
}

#[cfg(target_os = "windows")]
static CUSTOM_BG_BRUSH: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

#[cfg(target_os = "windows")]
fn set_main_window_chrome(
    app_title: &str,
    corner_preference: u32,
    border_colorref: u32,
    bg_colorref: u32,
) {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn CreateSolidBrush(color: u32) -> isize;
        fn DeleteObject(obj: isize) -> i32;
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetActiveWindow() -> isize;
        fn FindWindowW(class_name: *const u16, window_name: *const u16) -> isize;
        fn SetClassLongPtrW(hwnd: isize, index: i32, new_long: isize) -> isize;
    }
    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: isize,
            attribute: u32,
            pv_attribute: *const u32,
            cb_attribute: u32,
        ) -> i32;
    }

    let wide: Vec<u16> = OsStr::new(app_title)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: `wide` is NUL-terminated UTF-16 alive for the Win32 call.
    let hwnd = unsafe {
        let active = GetActiveWindow();
        if active != 0 {
            active
        } else {
            FindWindowW(std::ptr::null(), wide.as_ptr())
        }
    };
    if hwnd == 0 {
        return;
    }
    const GCLP_HBRBACKGROUND: i32 = -10;
    // SAFETY: `hwnd` is a valid top-level window owned by this process.
    unsafe {
        let brush = CreateSolidBrush(bg_colorref);
        if brush != 0 {
            let _ = SetClassLongPtrW(hwnd, GCLP_HBRBACKGROUND, brush);
            let old = CUSTOM_BG_BRUSH.swap(brush, std::sync::atomic::Ordering::AcqRel);
            if old != 0 {
                let _ = DeleteObject(old);
            }
        }
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner_preference,
            std::mem::size_of::<u32>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &border_colorref,
            std::mem::size_of::<u32>() as u32,
        );
    }
}

impl eframe::App for AlurStudioApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        // Note: `App::clear_color` only clears `ViewportId::ROOT` (opaque main window); secondary
        // immediate viewports always clear to `[0, 0, 0, 0]` inside `eframe::render_immediate_viewport`.
        let c = match self.screen {
            AppScreen::Home => rgb(Palette::BG_WINDOW),
            AppScreen::Editor => rgb(EditorPalette::WINDOW_BG),
        };
        egui::Rgba::from(c).to_array()
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let is_maximized = ui.input(|i| i.viewport().maximized.unwrap_or(false));
        let outer_rect = ui.max_rect();

        match self.screen {
            AppScreen::Home => {
                // Windows 11 DWM handles the exact 90° square outer border (`#182024`); keep inner frame borderless.
                let container_frame = Frame::new()
                    .fill(Color32::from_rgb(9, 9, 9))
                    .corner_radius(CornerRadius::ZERO)
                    .stroke(Stroke::NONE)
                    .inner_margin(Margin::ZERO);

                let mut home_action = home::HomeAction::None;
                egui::CentralPanel::default()
                    .frame(container_frame)
                    .show(ui, |ui| {
                        let inner_corner = CornerRadius::ZERO;

                        paint_top_teal_gradient(ui.painter(), ui.max_rect());

                        self.sidebar_icons.ensure_scale(ui.ctx());

                        // Custom AlurStudio top bar (brand mark on the left, utility & window controls on the right).
                        header::show(
                            ui,
                            &mut self.header_state,
                            self.brand_mark.as_ref(),
                            &self.sidebar_icons,
                            &mut self.cleartype_text,
                            is_maximized,
                            inner_corner,
                        );

                        // Home workspace content: left sidebar profile card + "+ Create project" hero banner + Projects.
                        egui::CentralPanel::default()
                            .frame(Frame::NONE)
                            .show(ui, |ui| {
                                home_action = home::show_workspace(
                                    ui,
                                    &mut self.account_summary,
                                    &mut self.active_nav,
                                    &mut self.more_tools_expanded,
                                    &mut self.promo_slide,
                                    &mut self.home_state,
                                    &mut self.suite_textures,
                                    &mut self.sidebar_icons,
                                    &mut self.cleartype_text,
                                    self.profile_avatar.as_ref(),
                                );
                            });
                    });

                match home_action {
                    home::HomeAction::CreateProject => self.open_new_editor_project(ui, is_maximized),
                    home::HomeAction::OpenProject(draft_id) => {
                        self.open_saved_editor_project(&draft_id, ui, is_maximized);
                    }
                    home::HomeAction::None => {
                        if self.home_frames_painted == 0 {
                            self.home_frames_painted = 1;
                            ui.ctx().request_repaint();
                        } else if self.home_frames_painted == 1 {
                            self.home_frames_painted = 2;
                            if self.editor_icons.is_none() && self.editor_prewarm.is_none() {
                                self.editor_prewarm =
                                    EditorBackgroundPrewarm::spawn(ui.ctx().pixels_per_point());
                            }
                            self.schedule_memory_trim(ui.ctx(), 1.6);
                        }
                    }
                }
            }
            AppScreen::Editor => {
                let container_frame = Frame::new()
                    .fill(rgb(EditorPalette::WINDOW_BG))
                    .corner_radius(CornerRadius::ZERO)
                    .stroke(Stroke::NONE)
                    .inner_margin(Margin::ZERO);

                let mut cmd = None;
                egui::CentralPanel::default()
                    .frame(container_frame)
                    .show(ui, |ui| {
                        self.sidebar_icons.ensure_scale(ui.ctx());
                        let ed_icons = self
                            .editor_icons
                            .get_or_insert_with(|| editor_icons::EditorIconTextures::load(ui.ctx()));
                        cmd = editor::show_editor_workspace(
                            ui,
                            &mut self.editor_state,
                            &mut self.editor_ui,
                            self.brand_mark.as_ref(),
                            &self.sidebar_icons,
                            ed_icons,
                            &mut self.cleartype_text,
                            is_maximized,
                        );
                    });

                // Real-time crash-safe debounced auto-save (350ms after any edit -> atomic .tmp + .bak).
                let frame_now = ui.input(|i| i.time);
                self.project_autosave
                    .poll_and_tick(&mut self.editor_state, frame_now, ui.ctx());

                // Dynamic app-level shortcuts read from `editor_ui.shortcuts_state`
                // (`ba_new_project` `Ctrl+N`, `ba_back_to_edit` `Ctrl+Alt+Q`, `ba_quit` `Ctrl+Q`, plus `Ctrl+W` Back to home).
                if !self.editor_ui.editing_title
                    && !self.editor_ui.modify_dialog_open
                    && !self.editor_ui.shortcuts_dialog_open
                    && !self.editor_ui.cover_editor.is_modal_open()
                    && !ui.ctx().egui_wants_keyboard_input()
                {
                    let sc = &self.editor_ui.shortcuts_state;
                    let (is_quit, is_back_home, is_new_proj) = ui.input(|i| {
                        let quit = sc.matches_pressed(i, "ba_quit");
                        let back = sc.matches_pressed(i, "ba_back_to_edit")
                            || (i.modifiers.command && !i.modifiers.shift && !i.modifiers.alt && i.key_pressed(egui::Key::W));
                        let new_p = sc.matches_pressed(i, "ba_new_project");
                        (quit, back, new_p)
                    });
                    if is_quit {
                        cmd = Some(editor::EditorCommand::Quit);
                    } else if is_back_home {
                        cmd = Some(editor::EditorCommand::BackToHome);
                    } else if is_new_proj {
                        cmd = Some(editor::EditorCommand::NewProject);
                    }
                }

                // Flush synchronously whenever the window close button (`X`) or `Alt+F4` is triggered.
                if ui.input(|i| i.viewport().close_requested()) {
                    self.flush_active_editor_project();
                }

                match cmd {
                    Some(editor::EditorCommand::BackToHome) => self.return_to_home(ui, is_maximized),
                    Some(editor::EditorCommand::NewProject) => {
                        self.open_new_editor_project(ui, is_maximized)
                    }
                    Some(editor::EditorCommand::Quit) => {
                        self.flush_active_editor_project();
                        ui.send_viewport_cmd(ViewportCommand::Close);
                    }
                    None => {}
                }
            }
        }

        let is_fullscreen = ui.input(|i| i.viewport().fullscreen.unwrap_or(false));
        if !is_maximized && !is_fullscreen && !self.editor_ui.player_fullscreen_active {
            handle_window_resize_edges(ui, outer_rect);
        }

        // One-shot idle working-set & heap compaction after startup, project hydration,
        // pausing playback, or returning to Home (strictly suppressed during active playback;
        // fires once then disarms permanently so steady-state idle CPU stays at 0.0%).
        let playing_now = self.screen == AppScreen::Editor && self.editor_state.is_playing;
        if self.was_playing && !playing_now && self.screen == AppScreen::Editor {
            self.schedule_memory_trim(ui.ctx(), 1.5);
        }
        self.was_playing = playing_now;

        if let Some(trim_at) = self.pending_memory_trim_at {
            if playing_now {
                self.pending_memory_trim_at = None;
            } else {
                let now = ui.input(|i| i.time);
                if now >= trim_at {
                    self.pending_memory_trim_at = None;
                    trim_process_memory();
                } else {
                    // `egui::Context::request_repaint_after` is per-frame; re-arming with the
                    // remaining duration preserves the exact wake deadline across intermediate
                    // async cover/hydration repaints and disarms permanently once `now >= trim_at`.
                    ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(
                        (trim_at - now).max(0.05),
                    ));
                }
            }
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.flush_active_editor_project();
        editor::cancel_all_project_workers(&mut self.editor_ui);
        self.project_autosave.wait_idle();
    }
}

impl Drop for AlurStudioApp {
    fn drop(&mut self) {
        self.flush_active_editor_project();
        editor::cancel_all_project_workers(&mut self.editor_ui);
        self.project_autosave.wait_idle();
    }
}

/// Paints CapCut's smooth vertical fade from top dark teal (`#00191D`) into dark charcoal (`#090909`).
fn paint_top_teal_gradient(painter: &egui::Painter, rect: Rect) {
    let top_y = rect.min.y + LayoutMetrics::HEADER_HEIGHT - 1.0;
    let fade_bottom_y = (rect.min.y + rect.height() * 0.59).max(top_y + 1.0);
    let fade_rect = Rect::from_min_max(
        Pos2::new(rect.min.x, top_y),
        Pos2::new(rect.max.x, fade_bottom_y),
    );
    let top_col = rgb(Palette::BG_WINDOW);
    let bot_col = Color32::from_rgb(9, 9, 9);

    let mut mesh = egui::Mesh::default();
    let idx = mesh.vertices.len() as u32;
    mesh.colored_vertex(fade_rect.left_top(), top_col);
    mesh.colored_vertex(fade_rect.right_top(), top_col);
    mesh.colored_vertex(fade_rect.right_bottom(), bot_col);
    mesh.colored_vertex(fade_rect.left_bottom(), bot_col);
    mesh.add_triangle(idx, idx + 1, idx + 2);
    mesh.add_triangle(idx, idx + 2, idx + 3);
    painter.add(egui::Shape::mesh(mesh));
}

/// Adds invisible edge and corner resize zones for the frameless desktop window.
fn handle_window_resize_edges(ui: &mut egui::Ui, rect: Rect) {
    let edge = LayoutMetrics::RESIZE_BORDER_WIDTH;
    let corner = edge * 2.0;

    let zones: [(&str, Rect, ResizeDirection, CursorIcon); 8] = [
        (
            "resize_nw",
            Rect::from_min_max(rect.min, Pos2::new(rect.min.x + corner, rect.min.y + edge)),
            ResizeDirection::NorthWest,
            CursorIcon::ResizeNorthWest,
        ),
        (
            "resize_ne",
            Rect::from_min_max(
                Pos2::new(rect.max.x - edge, rect.min.y),
                Pos2::new(rect.max.x, rect.min.y + edge),
            ),
            ResizeDirection::NorthEast,
            CursorIcon::ResizeNorthEast,
        ),
        (
            "resize_sw",
            Rect::from_min_max(
                Pos2::new(rect.min.x, rect.max.y - corner),
                Pos2::new(rect.min.x + corner, rect.max.y),
            ),
            ResizeDirection::SouthWest,
            CursorIcon::ResizeSouthWest,
        ),
        (
            "resize_se",
            Rect::from_min_max(
                Pos2::new(rect.max.x - corner, rect.max.y - corner),
                rect.max,
            ),
            ResizeDirection::SouthEast,
            CursorIcon::ResizeSouthEast,
        ),
        (
            "resize_n",
            Rect::from_min_max(
                Pos2::new(rect.min.x + corner, rect.min.y),
                Pos2::new(rect.max.x - edge, rect.min.y + 3.0),
            ),
            ResizeDirection::North,
            CursorIcon::ResizeNorth,
        ),
        (
            "resize_s",
            Rect::from_min_max(
                Pos2::new(rect.min.x + corner, rect.max.y - edge),
                Pos2::new(rect.max.x - corner, rect.max.y),
            ),
            ResizeDirection::South,
            CursorIcon::ResizeSouth,
        ),
        (
            "resize_w",
            Rect::from_min_max(
                Pos2::new(rect.min.x, rect.min.y + edge),
                Pos2::new(rect.min.x + edge, rect.max.y - corner),
            ),
            ResizeDirection::West,
            CursorIcon::ResizeHorizontal,
        ),
        (
            "resize_e",
            Rect::from_min_max(
                Pos2::new(rect.max.x - edge, rect.min.y + edge),
                Pos2::new(rect.max.x, rect.max.y - corner),
            ),
            ResizeDirection::East,
            CursorIcon::ResizeHorizontal,
        ),
    ];

    for (id_name, zone_rect, direction, cursor) in zones {
        if !zone_rect.is_positive() {
            continue;
        }
        let response = ui.interact(zone_rect, ui.scope_id().with(id_name), Sense::drag());
        if response.hovered() {
            ui.ctx().set_cursor_icon(cursor);
        }
        if response.drag_started_by(egui::PointerButton::Primary) {
            ui.send_viewport_cmd(ViewportCommand::BeginResize(direction));
        }
    }
}

/// Drops project-scoped temporary `TextureHandle` entries cached inside `egui::Context`
/// (e.g. `Select source frame` or AI reference previews) when returning to Home.
fn clear_project_temp_textures(ctx: &egui::Context) {
    ctx.data_mut(|d| {
        for key in [
            "ed_proj_src_frame_tex",
            "ed_proj_src_frame_local_tex",
            "ed_gen_ai_img_ref_tex",
            "ed_gen_ai_vid_ref_tex",
        ] {
            d.remove::<egui::TextureHandle>(egui::Id::NULL.with(key));
        }
        d.remove::<(u64, u64, usize)>(egui::Id::NULL.with("ed_proj_src_frame_tex_key"));
    });
}

/// Reclaims freed heap segments and gently trims idle physical working-set pages back to Windows
/// (`HeapCompact` + `SetProcessWorkingSetSizeEx(-1, -1, 0)`). Active pages stay in Windows'
/// zero-I/O Standby List while dead startup/shader-compiler pages and freed temporary media
/// buffers are released immediately.
#[cfg(target_os = "windows")]
pub(crate) fn trim_process_memory() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetProcessHeap() -> isize;
        fn HeapCompact(h_heap: isize, dw_flags: u32) -> usize;
        fn GetCurrentProcess() -> isize;
        fn SetProcessWorkingSetSizeEx(
            h_process: isize,
            dw_minimum_working_set_size: usize,
            dw_maximum_working_set_size: usize,
            flags: u32,
        ) -> i32;
    }
    // SAFETY: Standard Win32 process-self heap compaction and empty-working-set hint
    // (`usize::MAX == (SIZE_T)-1`, documented by MSDN for `SetProcessWorkingSetSizeEx`).
    unsafe {
        let heap = GetProcessHeap();
        if heap != 0 {
            let _ = HeapCompact(heap, 0);
        }
        let _ = SetProcessWorkingSetSizeEx(GetCurrentProcess(), usize::MAX, usize::MAX, 0);
    }
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn trim_process_memory() {}

#[cfg(all(test, target_os = "windows"))]
mod tests {
    use super::*;

    #[test]
    fn dwm_window_frame_constants_match_capcut_rea_measurements() {
        // Main window (`HomePageX`): sharp 90° square corners + subtle dark teal edge `#182024`
        assert_eq!(MAIN_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND);
        assert_eq!(MAIN_WINDOW_BORDER_COLORREF, 0x0024_2018);
        // Floating modal (`HomePageSharedRecordX`): rounded corners + single 1px `#2F2F2F` edge
        assert_eq!(MODAL_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND);
        assert_eq!(MODAL_WINDOW_BORDER_COLORREF, 0x002F_2F2F);
    }

    #[test]
    fn trim_process_memory_runs_cleanly_and_idempotently() {
        trim_process_memory();
        trim_process_memory();
    }
}
