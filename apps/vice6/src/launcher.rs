//! The launcher: what a double click on `vice6.exe` opens.
//!
//! A window of its own in the Vice palette (sunset pink and orange on night
//! purple), with a card for each game the player added: its own square logo
//! and name, read from the game's folder, and its splash screen behind the
//! page while it is picked. The options are the `vice6 play` flags, with the
//! modes of the old `PLAY_FRAMEGEN.cmd` and `PLAY_FACES_FIX.cmd` menus as
//! presets, so those `.cmd` files and their console menus are not needed.
//!
//! PLAY starts `vice6 play <title> <options>` as a process of its own with
//! no console window (its log file is written as before), and the launcher
//! steps aside (minimized) until the game ends. A game that stops with an
//! error brings the launcher back with the last lines it printed and its log.
//!
//! Nothing of the game is kept by the launcher: pictures and names are read
//! from the player's folder each time it opens (docs/asset-policy.md), and the
//! fonts are Windows' own (Bahnschrift, Segoe UI).

mod library;
mod progress;

#[cfg(windows)]
pub(crate) use ui::run;

#[cfg(windows)]
mod ui {
    use std::collections::{HashMap, VecDeque};
    use std::io::{BufRead, BufReader, Read};
    use std::path::{Path, PathBuf};
    use std::process::{Child, Command, Stdio};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use eframe::egui::{
        self, Align2, Color32, ColorImage, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Mesh,
        Pos2, Rect, RichText, Sense, Shape, Stroke, StrokeKind, TextureHandle, TextureOptions, Vec2,
    };

    use super::library::{Library, Looks, Options, looks, presets};
    use super::progress::{Preload, Step};
    use crate::pick;
    use crate::play::{GAME, home};

    // The Vice palette.
    const INK: Color32 = Color32::from_rgb(0x0B, 0x05, 0x16);
    const PLUM: Color32 = Color32::from_rgb(0x1C, 0x0C, 0x31);
    const PLUM_HI: Color32 = Color32::from_rgb(0x33, 0x16, 0x52);
    const PINK: Color32 = Color32::from_rgb(0xFF, 0x2D, 0x8A);
    const ORANGE: Color32 = Color32::from_rgb(0xFF, 0x7A, 0x2F);
    const GOLD: Color32 = Color32::from_rgb(0xFF, 0xC4, 0x4D);
    const TEAL: Color32 = Color32::from_rgb(0x26, 0xE5, 0xC9);
    const TEXT: Color32 = Color32::from_rgb(0xF7, 0xEF, 0xFF);
    const MUTED: Color32 = Color32::from_rgb(0xB4, 0xA2, 0xD2);

    /// The launcher window's name (also the game window's: `vice6-hle`'s `lifecycle.rs`).
    const TITLE: &str = "FUCK ROCKSTAR";
    /// `CREATE_NO_WINDOW`: the game's process gets no console window.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    /// The lines of the game's output kept for an error.
    const KEPT_LINES: usize = 400;

    fn display(size: f32) -> FontId {
        FontId::new(size, FontFamily::Name("display".into()))
    }

    /// Opens the launcher; returns when its window is closed.
    pub(crate) fn run() -> anyhow::Result<()> {
        hide_own_console();
        let home = home()?;
        let options = eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_title(TITLE)
                .with_inner_size([1280.0, 780.0])
                .with_min_inner_size([980.0, 640.0]),
            ..Default::default()
        };
        eframe::run_native(TITLE, options, Box::new(move |cc| Ok(Box::new(Launcher::new(&cc.egui_ctx, home)))))
            .map_err(|e| anyhow::anyhow!("the launcher's window could not be opened: {e}"))
    }

    /// A double click gives the program a console of its own: let go of it,
    /// so only the launcher's window shows. (Started from a terminal, the
    /// terminal is shared and kept.)
    fn hide_own_console() {
        use windows_sys::Win32::System::Console::{FreeConsole, GetConsoleProcessList};
        let mut ids = [0u32; 2];
        // SAFETY: a buffer of two process ids and its length; FreeConsole
        // takes no arguments and only detaches this process.
        unsafe {
            if GetConsoleProcessList(ids.as_mut_ptr(), ids.len() as u32) == 1 {
                FreeConsole();
            }
        }
    }

    /// Bahnschrift for headings and Segoe UI for the rest, where Windows has
    /// them; egui's own font otherwise.
    fn fonts(ctx: &egui::Context) {
        let mut fonts = FontDefinitions::default();
        let dir = PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into())).join("Fonts");
        let mut load = |file: &str, name: &str| -> bool {
            match std::fs::read(dir.join(file)) {
                Ok(bytes) => {
                    fonts.font_data.insert(name.to_owned(), Arc::new(FontData::from_owned(bytes)));
                    true
                }
                Err(_) => false,
            }
        };
        let body = load("segoeui.ttf", "segoe");
        let heading = load("bahnschrift.ttf", "bahnschrift");
        let proportional = fonts.families.entry(FontFamily::Proportional).or_default();
        if body {
            proportional.insert(0, "segoe".to_owned());
        }
        let mut display = proportional.clone();
        if heading {
            display.insert(0, "bahnschrift".to_owned());
        }
        fonts.families.insert(FontFamily::Name("display".into()), display);
        ctx.set_fonts(fonts);
    }

    fn style(ctx: &egui::Context) {
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = INK;
        visuals.window_fill = PLUM;
        visuals.extreme_bg_color = INK;
        visuals.override_text_color = Some(TEXT);
        visuals.selection.bg_fill = PINK;
        visuals.selection.stroke = Stroke::new(1.0, TEXT);
        visuals.hyperlink_color = TEAL;
        let w = &mut visuals.widgets;
        for (state, fill) in [(&mut w.inactive, PLUM_HI), (&mut w.hovered, Color32::from_rgb(0x4A, 0x1F, 0x6E)), (&mut w.active, PINK)] {
            state.bg_fill = fill;
            state.weak_bg_fill = fill;
            state.corner_radius = CornerRadius::same(8);
            state.fg_stroke = Stroke::new(1.0, TEXT);
        }
        w.hovered.bg_stroke = Stroke::new(1.0, PINK);
        w.noninteractive.bg_fill = PLUM;
        w.noninteractive.fg_stroke = Stroke::new(1.0, MUTED);
        ctx.set_theme(egui::Theme::Dark);
        ctx.all_styles_mut(|s| {
            s.visuals = visuals.clone();
            s.spacing.item_spacing = Vec2::new(10.0, 8.0);
            s.spacing.button_padding = Vec2::new(12.0, 5.0);
            s.text_styles.insert(egui::TextStyle::Button, FontId::proportional(15.0));
            s.text_styles.insert(egui::TextStyle::Body, FontId::proportional(15.0));
        });
    }

    /// A game's pictures, made into textures once.
    struct Art {
        looks: Looks,
        splash: Option<TextureHandle>,
        logo: Option<TextureHandle>,
    }

    fn texture(ctx: &egui::Context, path: &Path) -> Option<TextureHandle> {
        let bytes = std::fs::read(path).ok()?;
        let rgba = image::load_from_memory(&bytes).ok()?.to_rgba8();
        let size = [rgba.width() as usize, rgba.height() as usize];
        let image = ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
        Some(ctx.load_texture(path.display().to_string(), image, TextureOptions::LINEAR))
    }

    /// The game started from the launcher.
    struct Running {
        child: Child,
        lines: Arc<Mutex<VecDeque<String>>>,
        /// What the preload printed, from its first line on.
        preload: Arc<Mutex<Option<Preload>>>,
        /// The game's window has shown (and the launcher stepped aside).
        shown: bool,
        started: std::time::Instant,
    }

    /// What the last start came to.
    struct Status {
        error: bool,
        text: String,
        lines: Vec<String>,
        log: Option<PathBuf>,
    }

    enum Action {
        Add,
        Pick(usize),
        Remove(usize),
        OpenFolder(PathBuf),
        Play,
        Stop,
        /// Ends the preload (what it made is kept); the game then starts.
        SkipPreload,
        OpenLog(PathBuf),
    }

    struct Launcher {
        home: PathBuf,
        library: Library,
        picked: Option<usize>,
        art: HashMap<PathBuf, Art>,
        running: Option<Running>,
        status: Option<Status>,
    }

    impl Launcher {
        fn new(ctx: &egui::Context, home: PathBuf) -> Launcher {
            fonts(ctx);
            style(ctx);
            let library = Library::load(&home);
            let picked = library.picked();
            Launcher { home, library, picked, art: HashMap::new(), running: None, status: None }
        }

        fn art(&mut self, ctx: &egui::Context, folder: &Path) -> &Art {
            self.art.entry(folder.to_path_buf()).or_insert_with(|| {
                let looks = looks(folder);
                let splash = looks.splash.as_deref().and_then(|p| texture(ctx, p));
                let logo = looks.logo.as_deref().and_then(|p| texture(ctx, p));
                Art { looks, splash, logo }
            })
        }

        fn name(&mut self, ctx: &egui::Context, folder: &Path) -> String {
            let fallback = folder.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            self.art(ctx, folder).looks.name.clone().unwrap_or(fallback)
        }

        fn save(&mut self) {
            if let Err(e) = self.library.save(&self.home) {
                self.status = Some(Status {
                    error: true,
                    text: format!("The library could not be saved in {}: {e}", self.home.display()),
                    lines: Vec::new(),
                    log: None,
                });
            }
        }

        fn apply(&mut self, action: Action) {
            match action {
                Action::Add => {
                    if let Some(exe) = pick::choose(GAME) {
                        let folder = exe.parent().map(Path::to_path_buf).unwrap_or_default();
                        self.picked = Some(self.library.add(folder));
                        self.save();
                    }
                }
                Action::Pick(at) => {
                    self.picked = Some(at);
                    self.library.last = Some(self.library.games[at].folder.clone());
                    self.save();
                }
                Action::Remove(at) => {
                    self.library.remove(at);
                    self.picked = self.library.picked();
                    self.save();
                }
                Action::OpenFolder(folder) => {
                    let _ = Command::new("explorer").arg(folder).spawn();
                }
                Action::SkipPreload => {
                    // The preload is the game process's only child while it runs.
                    if let Some(r) = &self.running {
                        for child in children(r.child.id()) {
                            end_tree(child);
                        }
                    }
                }
                Action::OpenLog(log) => {
                    let _ = Command::new("explorer").arg(format!("/select,{}", log.display())).spawn();
                }
                Action::Play => self.play(),
                Action::Stop => {
                    // The whole tree: a preload's workers are the game's children.
                    if let Some(r) = &mut self.running
                        && !end_tree(r.child.id())
                    {
                        let _ = r.child.kill();
                    }
                }
            }
        }

        fn play(&mut self) {
            let Some(game) = self.picked.and_then(|at| self.library.games.get(at)).cloned() else { return };
            self.save();
            let Some(exe) = pick::title_in(&game.folder, GAME) else {
                self.status = Some(Status {
                    error: true,
                    text: format!("{GAME} is no longer in {}. Remove the game and add its folder again.", game.folder.display()),
                    lines: Vec::new(),
                    log: None,
                });
                return;
            };
            let program = match std::env::current_exe() {
                Ok(p) => p,
                Err(e) => {
                    self.status = Some(Status { error: true, text: format!("This program's own path: {e}"), lines: Vec::new(), log: None });
                    return;
                }
            };
            use std::os::windows::process::CommandExt;
            let mut command = Command::new(program);
            command
                .arg("play")
                .arg(&exe)
                .args(game.options.args())
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .creation_flags(CREATE_NO_WINDOW);
            match command.spawn() {
                Ok(mut child) => {
                    let lines = Arc::new(Mutex::new(VecDeque::new()));
                    let preload = Arc::new(Mutex::new(None));
                    if let Some(out) = child.stdout.take() {
                        drain(out, lines.clone(), preload.clone());
                    }
                    if let Some(err) = child.stderr.take() {
                        drain(err, lines.clone(), preload.clone());
                    }
                    if game.options.extreme {
                        high_priority(&child);
                    }
                    self.running = Some(Running { child, lines, preload, shown: false, started: std::time::Instant::now() });
                    self.status = None;
                }
                Err(e) => {
                    self.status = Some(Status { error: true, text: format!("The game could not be started: {e}"), lines: Vec::new(), log: None });
                }
            }
        }

        /// The started game's end, once it has ended.
        fn watch(&mut self, ctx: &egui::Context) {
            let Some(r) = &mut self.running else { return };
            match r.child.try_wait() {
                Ok(None) => {
                    // Until the game's window shows (a preload first can take a
                    // long while) the launcher stays up and shows how it goes.
                    if !r.shown && game_window(r.child.id()) {
                        r.shown = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                    }
                    ctx.request_repaint_after(Duration::from_millis(500));
                }
                Ok(Some(exit)) => {
                    let lines: Vec<String> = r.lines.lock().unwrap_or_else(|e| e.into_inner()).iter().cloned().collect();
                    let log = lines.iter().find_map(|l| l.strip_prefix("Log: ")).map(|l| PathBuf::from(l.trim()));
                    let error = !exit.success();
                    let text = if error {
                        format!("The game stopped with an error ({exit}). Its last lines are below; the log has the rest.")
                    } else {
                        "The game was closed.".to_owned()
                    };
                    self.status = Some(Status { error, text, lines, log });
                    self.running = None;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                Err(_) => self.running = None,
            }
        }
    }

    /// Whether process `pid` has a visible window of its own (the game's).
    fn game_window(pid: u32) -> bool {
        use windows_sys::Win32::Foundation::{HWND, LPARAM};
        use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowThreadProcessId, IsWindowVisible};
        struct Search {
            pid: u32,
            found: bool,
        }
        unsafe extern "system" fn each(hwnd: HWND, search: LPARAM) -> i32 {
            // SAFETY: `search` is the `Search` `game_window` passes, alive for
            // the whole enumeration; `hwnd` is a window the system names.
            unsafe {
                let search = &mut *(search as *mut Search);
                let mut owner = 0;
                GetWindowThreadProcessId(hwnd, &mut owner);
                if owner == search.pid && IsWindowVisible(hwnd) != 0 {
                    search.found = true;
                    return 0;
                }
            }
            1
        }
        let mut search = Search { pid, found: false };
        // SAFETY: the callback reads only the `Search` passed, which outlives the call.
        unsafe { EnumWindows(Some(each), &mut search as *mut Search as LPARAM) };
        search.found
    }

    /// The last line of the game's output with something in it, for the
    /// launcher to show while the game gets ready.
    fn latest(lines: &Mutex<VecDeque<String>>) -> Option<String> {
        let lines = lines.lock().unwrap_or_else(|e| e.into_inner());
        lines.iter().rev().map(|l| l.trim()).find(|l| !l.is_empty()).map(|l| {
            let l: String = l.chars().take(160).collect();
            l
        })
    }

    /// Keeps the last [`KEPT_LINES`] lines of `stream`, without colour codes,
    /// on a thread of its own (a pipe nobody reads would stop the game).
    fn drain(stream: impl Read + Send + 'static, lines: Arc<Mutex<VecDeque<String>>>, preload: Arc<Mutex<Option<Preload>>>) {
        let _ = std::thread::Builder::new().name("vice6-launcher-output".into()).spawn(move || {
            for line in BufReader::new(stream).lines().map_while(Result::ok) {
                let line = without_colours(&line);
                {
                    let mut p = preload.lock().unwrap_or_else(|e| e.into_inner());
                    match &mut *p {
                        Some(p) => {
                            p.feed(&line);
                        }
                        None => *p = Preload::begin(&line),
                    }
                }
                let mut kept = lines.lock().unwrap_or_else(|e| e.into_inner());
                if kept.len() == KEPT_LINES {
                    kept.pop_front();
                }
                kept.push_back(line);
            }
        });
    }

    /// The processes `pid` started (by their parent's id).
    fn children(pid: u32) -> Vec<u32> {
        use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
        use windows_sys::Win32::System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
        };
        let mut found = Vec::new();
        // SAFETY: a process snapshot walked with an entry whose size is set,
        // and closed once.
        unsafe {
            let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snapshot == INVALID_HANDLE_VALUE {
                return found;
            }
            let mut entry: PROCESSENTRY32W = std::mem::zeroed();
            entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
            let mut more = Process32FirstW(snapshot, &mut entry) != 0;
            while more {
                if entry.th32ParentProcessID == pid {
                    found.push(entry.th32ProcessID);
                }
                more = Process32NextW(snapshot, &mut entry) != 0;
            }
            CloseHandle(snapshot);
        }
        found
    }

    /// Ends process `pid` and every process it started.
    fn end_tree(pid: u32) -> bool {
        use std::os::windows::process::CommandExt;
        Command::new("taskkill")
            .args(["/T", "/F", "/PID", &pid.to_string()])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .is_ok_and(|s| s.success())
    }

    /// `line` without its ANSI colour codes (`ESC [ ... m`).
    pub(super) fn without_colours(line: &str) -> String {
        let mut out = String::with_capacity(line.len());
        let mut chars = line.chars();
        while let Some(c) = chars.next() {
            if c == '\u{1b}' {
                for c in chars.by_ref() {
                    if c.is_ascii_alphabetic() {
                        break;
                    }
                }
            } else {
                out.push(c);
            }
        }
        out
    }

    /// The EXTREME modes' High priority (`play-vice6-framegen.ps1` raised it
    /// with a job that waited for the process; here the process is ours).
    fn high_priority(child: &Child) {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::System::Threading::{HIGH_PRIORITY_CLASS, SetPriorityClass};
        // SAFETY: the handle of a process this launcher started and still holds.
        unsafe { SetPriorityClass(child.as_raw_handle(), HIGH_PRIORITY_CLASS) };
    }

    /// A rectangle filled with a gradient: `from` to `to`, left to right or
    /// top to bottom.
    fn gradient(painter: &egui::Painter, rect: Rect, from: Color32, to: Color32, down: bool) {
        let mut mesh = Mesh::default();
        let (tl, tr, bl, br) = if down { (from, from, to, to) } else { (from, to, from, to) };
        mesh.colored_vertex(rect.left_top(), tl);
        mesh.colored_vertex(rect.right_top(), tr);
        mesh.colored_vertex(rect.left_bottom(), bl);
        mesh.colored_vertex(rect.right_bottom(), br);
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(1, 3, 2);
        painter.add(Shape::mesh(mesh));
    }

    /// The part of a `size` picture that covers `rect` (its middle), as UVs.
    fn cover(size: Vec2, rect: Rect) -> Rect {
        let (picture, frame) = (size.x / size.y.max(1.0), rect.width() / rect.height().max(1.0));
        if picture > frame {
            let w = frame / picture;
            Rect::from_min_max(Pos2::new((1.0 - w) / 2.0, 0.0), Pos2::new((1.0 + w) / 2.0, 1.0))
        } else {
            let h = picture / frame;
            Rect::from_min_max(Pos2::new(0.0, (1.0 - h) / 2.0), Pos2::new(1.0, (1.0 + h) / 2.0))
        }
    }

    fn clear(c: Color32, alpha: u8) -> Color32 {
        Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)
    }

    /// The page behind everything: the picked game's splash, darkened towards
    /// the left and the bottom so the text stays readable, and a sunset glow.
    fn backdrop(painter: &egui::Painter, rect: Rect, splash: Option<&TextureHandle>) {
        painter.rect_filled(rect, 0, INK);
        if let Some(splash) = splash {
            painter.image(splash.id(), rect, cover(splash.resolution_vec2(), rect), Color32::from_gray(170));
        } else {
            gradient(painter, rect, PLUM, INK, true);
        }
        let left = Rect::from_min_max(rect.min, Pos2::new(rect.left() + rect.width() * 0.62, rect.bottom()));
        gradient(painter, left, clear(INK, 250), clear(INK, 40), false);
        let right = Rect::from_min_max(Pos2::new(left.right(), rect.top()), rect.max);
        gradient(painter, right, clear(INK, 40), clear(INK, 0), false);
        let bottom = Rect::from_min_max(Pos2::new(rect.left(), rect.bottom() - 300.0), rect.max);
        gradient(painter, bottom, clear(INK, 0), clear(INK, 250), true);
        let glow = Rect::from_min_max(Pos2::new(rect.left(), rect.top()), Pos2::new(rect.right(), rect.top() + 4.0));
        let mid = Pos2::new(rect.center().x, glow.bottom());
        gradient(painter, Rect::from_min_max(glow.min, mid), PINK, ORANGE, false);
        gradient(painter, Rect::from_min_max(Pos2::new(mid.x, glow.top()), glow.max), ORANGE, GOLD, false);
    }

    /// The big gradient button; `true` when pressed.
    fn big_button(ui: &mut egui::Ui, label: &str, size: Vec2, enabled: bool) -> bool {
        let (rect, response) = ui.allocate_exact_size(size, if enabled { Sense::click() } else { Sense::hover() });
        let painter = ui.painter();
        let lift = if enabled && response.hovered() { 2.0 } else { 0.0 };
        let rect = rect.translate(Vec2::new(0.0, -lift));
        if enabled {
            painter.rect_filled(rect.translate(Vec2::new(5.0, 5.0)), 4, clear(PINK, 60));
            gradient(painter, rect, PINK, ORANGE, false);
        } else {
            painter.rect_filled(rect, 4, PLUM_HI);
        }
        painter.rect_stroke(rect, 4, Stroke::new(1.0, clear(GOLD, if enabled { 160 } else { 40 })), StrokeKind::Inside);
        painter.text(rect.center(), Align2::CENTER_CENTER, label, display(size.y * 0.46), if enabled { TEXT } else { MUTED });
        if enabled && response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        enabled && response.clicked()
    }

    /// One row of choices: the label, then a button for each.
    fn choices<T: PartialEq + Clone>(ui: &mut egui::Ui, label: &str, value: &mut T, all: &[(T, &str)]) {
        ui.horizontal(|ui| {
            ui.add_sized([150.0, 24.0], egui::Label::new(RichText::new(label).font(display(15.0)).color(MUTED)));
            for (choice, name) in all {
                let on = *value == *choice;
                let text = RichText::new(*name).color(if on { INK } else { TEXT }).strong();
                let button = egui::Button::new(text).fill(if on { GOLD } else { PLUM_HI }).corner_radius(6);
                if ui.add(button).clicked() {
                    *value = choice.clone();
                }
            }
        });
    }

    fn options_card(ui: &mut egui::Ui, o: &mut Options) {
        choices(ui, "CONSOLE", &mut o.series_s, &[(false, "SERIES X"), (true, "SERIES S")]);
        let res: Vec<(String, &str)> = [("1440", "1440p"), ("1080to1440", "1080p UPSCALED"), ("4k", "4K")]
            .into_iter()
            .map(|(v, n)| (v.to_owned(), n))
            .collect();
        choices(ui, "RESOLUTION", &mut o.res, &res);
        let dlss: Vec<(String, &str)> = [
            ("off", "OFF"),
            ("dlaa", "DLAA"),
            ("quality", "QUALITY"),
            ("balanced", "BALANCED"),
            ("performance", "PERFORMANCE"),
            ("ultraperformance", "ULTRA"),
        ]
        .into_iter()
        .map(|(v, n)| (v.to_owned(), n))
        .collect();
        choices(ui, "DLSS", &mut o.dlss, &dlss);
        choices(ui, "FRAME GEN", &mut o.framegen, &[(0, "OFF"), (2, "2x"), (3, "3x"), (4, "4x"), (5, "5x"), (6, "6x")]);
        let kinds: Vec<(String, &str)> = [("auto", "AUTO"), ("dlss", "DLSS"), ("fsr", "FSR 3"), ("fsr4", "FSR 4")]
            .into_iter()
            .map(|(v, n)| (v.to_owned(), n))
            .collect();
        choices(ui, "FRAME GEN TYPE", &mut o.fg_type, &kinds);
        choices(ui, "FPS CAP", &mut o.fps, &[(1000, "NONE"), (30, "30"), (60, "60"), (120, "120"), (144, "144"), (240, "240")]);
        ui.horizontal(|ui| {
            ui.add_sized([150.0, 24.0], egui::Label::new(RichText::new("EXTRAS").font(display(15.0)).color(MUTED)));
            ui.checkbox(&mut o.preload, "Preload shaders").on_hover_text("Every shader is made before the game starts (a while, once per build or driver).");
            ui.checkbox(&mut o.tune, "CPU tuning").on_hover_text("Worker pools sized for this processor, as the old launcher scripts did.");
            ui.checkbox(&mut o.extreme, "Extreme").on_hover_text("Bigger pools on 24+ threads, and the game at High priority.");
            ui.checkbox(&mut o.faces_fix, "Faces fix").on_hover_text("Keeps the facial mesh relocation program (PLAY_FACES_FIX).");
        });
        ui.label(RichText::new("More than 2x frame generation needs an RTX 50 card; FSR 3 gives 2x at most.").small().color(MUTED));
    }

    fn clock(d: Duration) -> String {
        let s = d.as_secs();
        if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
    }

    fn thousands(n: usize) -> String {
        let digits = n.to_string();
        let mut out = String::new();
        for (i, c) in digits.chars().enumerate() {
            if i > 0 && (digits.len() - i).is_multiple_of(3) {
                out.push(',');
            }
            out.push(c);
        }
        out
    }

    /// The loading screen, while the game gets ready (a preload first, then
    /// the title starting): a bar that moves, so a long preload is plainly
    /// still going.
    fn loading(ui: &mut egui::Ui, page: Rect, name: &str, r: &Running) -> Option<Action> {
        let ctx = ui.ctx().clone();
        let painter = ui.painter().clone();
        painter.rect_filled(page, 0, clear(INK, 190));
        let preload = r.preload.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let last = latest(&r.lines);
        let time = ui.input(|i| i.time) as f32;
        let width = (page.width() - 160.0).min(820.0);
        let left = page.center().x - width / 2.0;
        let mut y = page.top() + page.height() * 0.24;

        painter.text(Pos2::new(left, y), Align2::LEFT_TOP, name.to_uppercase(), display(26.0), MUTED);
        y += 40.0;
        let (title, step) = match &preload {
            Some(p) if p.step != Step::Starting => ("PRELOADING SHADERS", Some(p.step)),
            _ => ("STARTING THE GAME", None),
        };
        painter.text(Pos2::new(left, y), Align2::LEFT_TOP, title, display(60.0), TEXT);
        y += 78.0;
        let step_text = match step {
            Some(s) => format!("STEP {} OF 3  ·  {}", s.number(), s.name()),
            None => "LOADING  ·  THE GAME WINDOW OPENS IN A MOMENT".to_owned(),
        };
        painter.text(Pos2::new(left, y), Align2::LEFT_TOP, step_text, display(18.0), GOLD);
        y += 36.0;

        // The bar.
        let bar = Rect::from_min_size(Pos2::new(left, y), Vec2::new(width, 26.0));
        painter.rect_filled(bar, 13, PLUM_HI);
        let overall = preload.as_ref().filter(|p| p.step != Step::Starting).and_then(|p| p.overall());
        let fill = |from: f32, to: f32| {
            let a = Pos2::new(bar.left() + bar.width() * from, bar.top());
            let b = Pos2::new(bar.left() + bar.width() * to, bar.bottom());
            let mid = Pos2::new((a.x + b.x) / 2.0, b.y);
            gradient(&painter, Rect::from_min_max(a, mid), PINK, ORANGE, false);
            gradient(&painter, Rect::from_min_max(Pos2::new(mid.x, a.y), b), ORANGE, GOLD, false);
        };
        match overall {
            Some(f) => {
                fill(0.0, f.max(0.01));
                painter.text(Pos2::new(bar.right(), bar.bottom() + 10.0), Align2::RIGHT_TOP, format!("{:.0} %", f * 100.0), display(30.0), TEXT);
            }
            None => {
                // No count yet: a stretch that runs along the bar.
                let at = (time * 0.45).fract();
                fill((at - 0.25).max(0.0), at.min(1.0));
            }
        }
        painter.rect_stroke(bar, 13, Stroke::new(1.0, clear(GOLD, 90)), StrokeKind::Outside);
        y += 44.0;

        let mut details = Vec::new();
        if let Some(p) = &preload {
            match (p.step, p.count) {
                (Step::Shaders, _) => details.push(format!("{} shaders translated", thousands(p.shaders))),
                (Step::Pipelines, Some((done, total))) => details.push(format!("{} of {} pipelines built", thousands(done), thousands(total))),
                (Step::Library, Some((done, total))) => details.push(format!("{} of {} pipelines stored", thousands(done), thousands(total))),
                (_, _) => {}
            }
            if let Some(left) = p.left() {
                details.push(format!("about {} left in this step", clock(left)));
            }
            if let Some(ended) = &p.ended {
                details.push(ended.clone());
            }
        }
        details.push(format!("{} so far", clock(r.started.elapsed())));
        painter.text(Pos2::new(left, y), Align2::LEFT_TOP, details.join("   ·   "), FontId::proportional(17.0), TEXT);
        y += 34.0;
        if step.is_some() {
            painter.text(
                Pos2::new(left, y),
                Align2::LEFT_TOP,
                "This happens once for each build or graphics driver. What is done is kept, even if you skip it.",
                FontId::proportional(14.0),
                MUTED,
            );
        }
        y += 28.0;
        if let Some(last) = &last {
            painter.text(Pos2::new(left, y), Align2::LEFT_TOP, last, FontId::monospace(11.0), clear(MUTED, 170));
        }
        y += 40.0;

        let mut action = None;
        let buttons = Rect::from_min_size(Pos2::new(left, y), Vec2::new(width, 44.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(buttons), |ui| {
            ui.horizontal(|ui| {
                if step.is_some()
                    && ui
                        .add(egui::Button::new(RichText::new("SKIP PRELOAD").font(display(17.0))).fill(clear(PLUM_HI, 230)).corner_radius(6))
                        .on_hover_text("Stops the preload; the game starts now and makes the rest while you play.")
                        .clicked()
                {
                    action = Some(Action::SkipPreload);
                }
                if ui.add(egui::Button::new(RichText::new("CANCEL").font(display(17.0))).fill(clear(PLUM_HI, 230)).corner_radius(6)).clicked() {
                    action = Some(Action::Stop);
                }
            });
        });
        ctx.request_repaint_after(Duration::from_millis(if overall.is_some() { 250 } else { 33 }));
        action
    }

    impl eframe::App for Launcher {
        fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
            let ctx = ui.ctx().clone();
            self.watch(&ctx);
            let mut actions = Vec::new();
            let page = ui.max_rect();
            let folder = self.picked.and_then(|at| self.library.games.get(at)).map(|g| g.folder.clone());
            let splash = folder.clone().and_then(|f| self.art(&ctx, &f).splash.clone());
            backdrop(ui.painter(), page, splash.as_ref());
            if self.running.as_ref().is_some_and(|r| !r.shown) {
                let name = folder.as_deref().map(|f| self.name(&ctx, f)).unwrap_or_default();
                let action = self.running.as_ref().and_then(|r| loading(ui, page, &name, r));
                if let Some(action) = action {
                    self.apply(action);
                }
                return;
            }

            // The top bar: the wordmark and ADD GAME.
            let bar = Rect::from_min_size(page.min + Vec2::new(40.0, 22.0), Vec2::new(page.width() - 80.0, 50.0));
            let painter = ui.painter();
            let vice = painter.text(bar.left_center(), Align2::LEFT_CENTER, "VICE", display(40.0), PINK);
            let six = painter.text(Pos2::new(vice.right() + 8.0, bar.center().y), Align2::LEFT_CENTER, "6", display(40.0), ORANGE);
            painter.text(Pos2::new(six.right() + 16.0, bar.center().y + 6.0), Align2::LEFT_CENTER, "LAUNCHER", display(15.0), MUTED);
            let add = Rect::from_min_size(Pos2::new(bar.right() - 160.0, bar.top() + 6.0), Vec2::new(160.0, 38.0));
            if ui.put(add, egui::Button::new(RichText::new("+  ADD GAME").font(display(17.0))).fill(clear(PLUM_HI, 220)).corner_radius(6)).clicked() {
                actions.push(Action::Add);
            }

            let body = Rect::from_min_max(Pos2::new(page.left() + 40.0, bar.bottom() + 26.0), Pos2::new(page.right() - 40.0, page.bottom() - 24.0));
            if self.library.games.is_empty() {
                ui.scope_builder(egui::UiBuilder::new().max_rect(body), |ui| {
                    ui.add_space(body.height() * 0.22);
                    ui.label(RichText::new("WELCOME TO VICE 6").font(display(64.0)).color(TEXT));
                    ui.label(RichText::new(format!("Add the folder of your game files: the folder that holds {GAME}. Its picture and name come from there.")).size(18.0).color(MUTED));
                    ui.add_space(24.0);
                    if big_button(ui, "ADD YOUR GAME", Vec2::new(340.0, 72.0), true) {
                        actions.push(Action::Add);
                    }
                });
            } else {
                // The library along the bottom.
                let shelf = Rect::from_min_max(Pos2::new(body.left(), body.bottom() - 200.0), body.max);
                let hero = Rect::from_min_max(body.min, Pos2::new(body.right(), shelf.top() - 12.0));
                let games: Vec<PathBuf> = self.library.games.iter().map(|g| g.folder.clone()).collect();
                let cards: Vec<(String, Option<TextureHandle>)> =
                    games.iter().map(|f| (self.name(&ctx, f), self.art(&ctx, f).logo.clone())).collect();
                ui.scope_builder(egui::UiBuilder::new().max_rect(shelf), |ui| {
                    ui.label(RichText::new("LIBRARY").font(display(16.0)).color(MUTED));
                    egui::ScrollArea::horizontal().show(ui, |ui| {
                        ui.horizontal(|ui| {
                            for (at, (name, logo)) in cards.iter().enumerate() {
                                let (rect, response) = ui.allocate_exact_size(Vec2::new(140.0, 168.0), Sense::click());
                                let picked = self.picked == Some(at);
                                let painter = ui.painter();
                                let art = Rect::from_min_size(rect.min, Vec2::splat(140.0)).translate(Vec2::new(0.0, if response.hovered() { -3.0 } else { 0.0 }));
                                match logo {
                                    Some(logo) => {
                                        painter.image(logo.id(), art, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                                    }
                                    None => {
                                        gradient(painter, art, PINK, ORANGE, true);
                                        painter.text(art.center(), Align2::CENTER_CENTER, "6", display(64.0), TEXT);
                                    }
                                }
                                let stroke = if picked { Stroke::new(3.0, PINK) } else { Stroke::new(1.0, clear(TEXT, 50)) };
                                painter.rect_stroke(art, 6, stroke, StrokeKind::Outside);
                                painter.text(Pos2::new(art.left(), art.bottom() + 8.0), Align2::LEFT_TOP, name, FontId::proportional(13.0), if picked { TEXT } else { MUTED });
                                if response.clicked() {
                                    actions.push(Action::Pick(at));
                                }
                                response.context_menu(|ui| {
                                    if ui.button("Open its folder").clicked() {
                                        actions.push(Action::OpenFolder(games[at].clone()));
                                        ui.close();
                                    }
                                    if ui.button("Remove from the library").clicked() {
                                        actions.push(Action::Remove(at));
                                        ui.close();
                                    }
                                });
                            }
                            let (rect, response) = ui.allocate_exact_size(Vec2::new(140.0, 140.0), Sense::click());
                            let painter = ui.painter();
                            painter.rect_filled(rect, 6, clear(PLUM, if response.hovered() { 230 } else { 160 }));
                            painter.rect_stroke(rect, 6, Stroke::new(1.0, clear(PINK, 120)), StrokeKind::Inside);
                            painter.text(rect.center(), Align2::CENTER_CENTER, "+", display(48.0), PINK);
                            if response.clicked() {
                                actions.push(Action::Add);
                            }
                        });
                    });
                });

                // The picked game: its name, the presets, the options and PLAY.
                if let Some(at) = self.picked.filter(|&at| at < self.library.games.len()) {
                    let name = self.name(&ctx, &games[at]);
                    let running = self.running.is_some();
                    let game = &mut self.library.games[at];
                    let before = game.options.clone();
                    // Options on the left, PLAY and what the last start came to on the right.
                    let side_width = 360.0_f32.min(hero.width() * 0.32);
                    let left = Rect::from_min_max(hero.min, Pos2::new(hero.right() - side_width - 24.0, hero.bottom()));
                    let side = Rect::from_min_max(Pos2::new(hero.right() - side_width, hero.top()), hero.max);
                    ui.scope_builder(egui::UiBuilder::new().max_rect(left), |ui| {
                        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                            ui.label(RichText::new(name.to_uppercase()).font(display(52.0)).color(TEXT));
                            ui.label(RichText::new(game.folder.display().to_string()).size(13.0).color(MUTED));
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new("PRESETS").font(display(15.0)).color(MUTED));
                                for (label, preset) in presets() {
                                    let on = game.options == *preset;
                                    let text = RichText::new(*label).font(display(14.0)).color(if on { INK } else { TEXT });
                                    if ui.add(egui::Button::new(text).fill(if on { TEAL } else { clear(PLUM_HI, 220) }).corner_radius(14)).clicked() {
                                        game.options = preset.clone();
                                    }
                                }
                            });
                            egui::Frame::default()
                                .fill(clear(PLUM, 215))
                                .stroke(Stroke::new(1.0, clear(PINK, 70)))
                                .corner_radius(12)
                                .inner_margin(Margin::same(16))
                                .show(ui, |ui| {
                                    ui.set_max_width(900.0);
                                    options_card(ui, &mut game.options);
                                });
                        });
                    });
                    ui.scope_builder(egui::UiBuilder::new().max_rect(side), |ui| {
                        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                            if let Some(status) = &self.status {
                                if status.error && !status.lines.is_empty() {
                                    egui::Frame::default().fill(clear(INK, 230)).corner_radius(8).inner_margin(Margin::same(10)).show(ui, |ui| {
                                        ui.set_width(side.width() - 20.0);
                                        egui::ScrollArea::vertical().max_height(150.0).stick_to_bottom(true).show(ui, |ui| {
                                            let tail = &status.lines[status.lines.len().saturating_sub(40)..];
                                            ui.label(RichText::new(tail.join("
")).monospace().size(11.0).color(MUTED));
                                        });
                                    });
                                }
                                if let Some(log) = &status.log
                                    && ui.link("Open the log").clicked()
                                {
                                    actions.push(Action::OpenLog(log.clone()));
                                }
                                ui.add(egui::Label::new(RichText::new(&status.text).size(15.0).color(if status.error { ORANGE } else { TEAL })).wrap());
                            }
                            if let Some(r) = self.running.as_ref().filter(|r| !r.shown) {
                                let seconds = r.started.elapsed().as_secs();
                                if let Some(line) = latest(&r.lines) {
                                    ui.add(egui::Label::new(RichText::new(line).monospace().size(11.0).color(MUTED)).wrap());
                                }
                                ui.horizontal(|ui| {
                                    ui.spinner();
                                    ui.label(
                                        RichText::new(format!("GETTING THE GAME READY  {}:{:02}", seconds / 60, seconds % 60))
                                            .font(display(16.0))
                                            .color(GOLD),
                                    );
                                });
                            }
                            if running && ui.add(egui::Button::new(RichText::new("STOP THE GAME").font(display(15.0))).corner_radius(6)).clicked() {
                                actions.push(Action::Stop);
                            }
                            if big_button(ui, if running { "RUNNING" } else { "PLAY" }, Vec2::new(side.width(), 84.0), !running) {
                                actions.push(Action::Play);
                            }
                        });
                    });
                    if game.options != before {
                        actions.push(Action::Pick(at));
                    }
                }
            }
            for action in actions {
                self.apply(action);
            }
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn colour_codes_are_taken_out_of_the_games_output() {
        assert_eq!(super::ui::without_colours("\u{1b}[2mtime\u{1b}[0m \u{1b}[32m INFO\u{1b}[0m done"), "time  INFO done");
    }
}
