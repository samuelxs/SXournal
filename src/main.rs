#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]
mod document;
mod export;
mod link;
#[cfg(target_os = "linux")]
mod poppler;
mod recovery;
mod ui;
mod updates;
mod xoj;
use Tool::*;
use document::*;
use eframe::egui::*;
use std::path::PathBuf;
const TEAL: Color32 = Color32::from_rgb(0, 106, 102);
const INK: Color32 = Color32::from_rgb(28, 46, 64);
const COLORS: [[u8; 3]; 7] = [
    [28, 46, 64],
    [31, 98, 205],
    [210, 54, 66],
    [0, 132, 105],
    [140, 68, 186],
    [239, 129, 37],
    [255, 211, 35],
];
fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}
#[derive(Clone, Copy)]
struct View {
    origin: Pos2,
    scale: f32,
}
impl View {
    fn screen(self, p: Point) -> Pos2 {
        self.origin + Vec2::from(p) * self.scale
    }
    fn page(self, p: Pos2) -> Pos2 {
        ((p - self.origin) / self.scale).to_pos2()
    }
}
#[derive(Clone, Copy, PartialEq)]
enum Gesture {
    Direct,
    EraserHold { deadline: f64, target: usize },
    TemporaryMove,
}
struct Drag {
    gesture: Gesture,
    button: PointerButton,
    tool: Tool,
    start: Pos2,
    last: Pos2,
    box_select: bool,
}
#[derive(Clone, Copy)]
enum Action {
    New,
    Open,
    Close,
}
struct App {
    updates: updates::Updates,
    recovery: recovery::Recovery,
    book: Book,
    index: usize,
    path: Option<PathBuf>,
    bindings: [Tool; 5],
    settings: bool,
    focus_mode: bool,
    pen_color: [u8; 3],
    line_color: [u8; 3],
    marker_color: [u8; 3],
    marker_width: f32,
    text_color: [u8; 3],
    text_pt: f32,
    size_hint: Option<(Tool, f64)>,
    width: f32,
    zoom: f32,
    pan: Vec2,
    texture: Option<TextureHandle>,
    cached: Option<usize>,
    drag: Option<Drag>,
    editing: Option<usize>,
    focus: bool,
    selected: Vec<usize>,
    before: Option<Page>,
    history: sxournal_core::History,
    dirty: bool,
    confirm: Option<Action>,
    closing: bool,
    message: String,
}
#[cfg(target_os = "linux")]
fn xdg_dir(var: &str, default: &str) -> PathBuf {
    std::env::var_os(var)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").expect("HOME is required")).join(default)
        })
        .join("sxournal")
}
#[cfg(target_os = "linux")]
fn config() -> PathBuf {
    xdg_dir("XDG_CONFIG_HOME", ".config").join("bindings.json")
}
#[cfg(windows)]
fn config() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_else(|| std::env::temp_dir().into()))
        .join("SXournal")
        .join("bindings.json")
}
const DEFAULTS: [Tool; 5] = [Pen, Text, Erase, Select, Highlight];
impl Default for App {
    fn default() -> Self {
        Self {
            book: Book::default(),
            recovery: Default::default(),
            updates: Default::default(),
            index: 0,
            path: None,
            bindings: std::fs::read(config())
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or(DEFAULTS),
            settings: false,
            focus_mode: false,
            pen_color: COLORS[0],
            line_color: COLORS[0],
            marker_color: COLORS[6],
            marker_width: 18.,
            text_color: COLORS[0],
            text_pt: 15.,
            size_hint: None,
            width: 2.5,
            zoom: 1.,
            pan: Vec2::ZERO,
            texture: None,
            cached: None,
            drag: None,
            editing: None,
            focus: false,
            selected: vec![],
            before: None,
            history: Default::default(),
            dirty: false,
            confirm: None,
            closing: false,
            message: String::new(),
        }
    }
}
impl App {
    fn page(&self) -> &Page {
        &self.book.pages[self.index]
    }
    fn marks(&mut self) -> &mut Vec<Mark> {
        &mut self.book.pages[self.index].marks
    }
    fn begin(&mut self) {
        self.before = Some(self.page().clone())
    }
    fn finish(&mut self) {
        if self
            .drag
            .as_ref()
            .is_some_and(|d| d.gesture == Gesture::TemporaryMove)
        {
            self.selected.clear();
        }
        self.drag = None;
        if let Some(i) = self.editing.take()
            && self.page().marks[i].text.trim().is_empty()
        {
            self.marks().remove(i);
        }
        if let Some(old) = self.before.take()
            && &old != self.page()
        {
            self.history.record(self.index, old);
            self.dirty = true;
            self.recovery.pending = true;
            self.message.clear()
        }
    }
    fn goto(&mut self, n: usize) {
        self.finish();
        self.selected.clear();
        self.index = n;
        self.pan = Vec2::ZERO;
    }
    fn history(&mut self, redo: bool) {
        self.finish();
        if let Some(i) = self.history.step(&mut self.book.pages, redo) {
            if self.index != i {
                self.goto(i)
            }
            self.selected.clear();
            self.dirty = true;
            self.recovery.pending = true;
            self.message.clear()
        }
    }
    fn remove_selected(&mut self) {
        self.finish();
        self.begin();
        self.selected.sort_unstable();
        while let Some(i) = self.selected.pop() {
            self.marks().remove(i);
        }
        self.finish();
    }
    fn start(&mut self, tool: Tool, button: PointerButton, p: Pos2, tol: f32, shift: bool) {
        self.finish();
        self.begin();
        let hit = self.page().marks.iter().rposition(|m| m.hit(p, tol));
        if tool != Select {
            self.selected.clear()
        }
        let mut box_select = false;
        match tool {
            Pan => {}
            Erase => self.marks().retain(|m| !m.hit(p, tol)),
            Select => {
                if let Some(i) = hit {
                    if shift && self.selected.contains(&i) {
                        self.selected.retain(|x| *x != i)
                    } else if !self.selected.contains(&i) {
                        if !shift {
                            self.selected.clear()
                        }
                        self.selected.push(i)
                    }
                } else {
                    box_select = true;
                    self.selected.clear()
                }
            }
            _ => {
                if tool == Text
                    && let Some(i) = hit.filter(|i| self.page().marks[*i].tool == Text)
                {
                    self.editing = Some(i);
                    self.focus = true;
                    return;
                }
                let mark = Mark {
                    tool,
                    points: vec![p.into()],
                    text: String::new(),
                    extent: [0.; 2],
                    color: self.ink(tool),
                    width: match tool {
                        Highlight => self.marker_width,
                        Text => self.text_pt / xoj::PT,
                        _ => self.width,
                    },
                };
                self.marks().push(mark);
                if tool == Text {
                    self.editing = Some(self.page().marks.len() - 1);
                    self.focus = true;
                    return;
                }
            }
        }
        self.drag = Some(Drag {
            gesture: Gesture::Direct,
            button,
            tool,
            start: p,
            last: p,
            box_select,
        })
    }
    fn motion(&mut self, p: Pos2, tol: f32, snap: bool) {
        let Some(d) = self.drag.as_mut() else { return };
        let last = d.last;
        let delta = p - last;
        d.last = p;
        match d.tool {
            Pan => {}
            Erase => {
                let steps = (delta.length() / tol).ceil().clamp(1., 512.) as usize;
                self.marks().retain(|m| {
                    !(1..=steps).any(|i| m.hit(last + delta * (i as f32 / steps as f32), tol))
                });
            }
            Select => {
                if d.box_select {
                    let r = Rect::from_two_pos(d.start, p);
                    self.selected = self.book.pages[self.index]
                        .marks
                        .iter()
                        .enumerate()
                        .filter(|(_, m)| r.intersects(m.bounds()))
                        .map(|(i, _)| i)
                        .collect();
                } else {
                    for &i in &self.selected {
                        self.book.pages[self.index].marks[i].shift(delta)
                    }
                }
            }
            _ => {
                if delta.length_sq() > 0.001 {
                    self.marks().last_mut().unwrap().extend(p, snap)
                }
            }
        }
    }
    fn suggested_path(&self) -> PathBuf {
        self.path
            .clone()
            .or_else(|| self.book.source.as_ref().map(|p| p.with_extension("xoj")))
            .unwrap_or_else(|| PathBuf::from("Notebook.sxournal"))
    }
    fn save(&mut self, as_new: bool) -> bool {
        self.finish();
        let suggested = self.suggested_path();
        let xoj = xoj::is_xoj(&suggested);
        let dest = if as_new { None } else { self.path.clone() }.or_else(|| {
            let mut dialog = rfd::FileDialog::new();
            if let Some(parent) = suggested.parent().filter(|p| p.is_dir()) {
                dialog = dialog.set_directory(parent);
            }
            let extensions = if xoj {
                ["xoj", "sxournal"]
            } else {
                ["sxournal", "xoj"]
            };
            dialog
                .add_filter("Notebook (.xoj or .sxournal)", &extensions)
                .set_file_name(suggested.file_name().unwrap().to_string_lossy())
                .save_file()
        });
        let Some(mut path) = dest else { return false };
        if path.extension().is_none() {
            path.set_extension(if xoj { "xoj" } else { "sxournal" });
        }
        if !xoj::is_xoj(&path)
            && !path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("sxournal"))
        {
            self.message = "Choose a .xoj or .sxournal file".into();
            return false;
        }
        if xoj::is_xoj(&path) && self.book.source.is_none() && !self.book.bytes.is_empty() {
            match link::locate_embedded(&path, &self.book.bytes) {
                Ok(file) => self.book.source = Some(file),
                Err(e) => {
                    self.message = e.to_string();
                    return false;
                }
            }
        }
        match self.book.save(&path) {
            Ok(()) => {
                self.recovery.clear();
                self.path = Some(path);
                self.dirty = false;
                self.message = "Notebook saved".into();
                true
            }
            Err(e) => {
                self.message = e.to_string();
                false
            }
        }
    }
    fn export_pdf(&mut self) {
        self.finish();
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("PDF", &["pdf"])
            .set_file_name("Annotated.pdf")
            .save_file()
        {
            if self
                .book
                .source
                .as_ref()
                .is_some_and(|p| p.as_os_str().eq_ignore_ascii_case(path.as_os_str()))
                || !path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
            {
                self.message = "Choose a new PDF filename".into();
                return;
            }
            self.message = match self.book.export().and_then(|b| write_file(&path, &b)) {
                Ok(()) => "PDF exported".into(),
                Err(e) => e.to_string(),
            }
        }
    }
    fn request(&mut self, action: Action, ctx: &Context) {
        self.finish();
        if self.dirty {
            self.confirm = Some(action)
        } else {
            self.perform(action, ctx)
        }
    }
    fn perform(&mut self, action: Action, ctx: &Context) {
        self.confirm = None;
        match action {
            Action::Close => {
                self.recovery.clear();
                self.closing = true;
                ctx.send_viewport_cmd(ViewportCommand::Close)
            }
            Action::New => {
                self.recovery.clear();
                *self = Self {
                    updates: std::mem::take(&mut self.updates),
                    bindings: self.bindings,
                    ..Self::default()
                }
            }
            Action::Open => {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Notebook or PDF", &["sxournal", "xoj", "pdf"])
                    .pick_file()
                {
                    self.load(path)
                }
            }
        }
    }
    fn load(&mut self, path: PathBuf) {
        match Book::open(&path) {
            Ok(book) => {
                let pdf = path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("pdf"));
                let mut next = Self {
                    dirty: book.relinked,
                    message: if book.relinked {
                        "PDF relinked. Save to remember this PDF.".into()
                    } else {
                        String::new()
                    },
                    book,
                    bindings: self.bindings,
                    path: (!pdf).then(|| path.clone()),
                    ..Self::default()
                };
                let same = self.recovery_key().is_some_and(|current| {
                    current == path
                        || std::fs::canonicalize(current)
                            .is_ok_and(|p| Some(p) == std::fs::canonicalize(&path).ok())
                });
                if !same {
                    match next.offer_recovery(recovery::prompt) {
                        Ok(true) => {}
                        Ok(false) => return,
                        Err(e) => {
                            next.recovery.error = format!("Could not load recovery copy: {e}")
                        }
                    }
                }
                self.recovery.clear();
                next.updates = std::mem::take(&mut self.updates);
                *self = next;
            }
            Err(e) => self.message = format!("Open failed: {e}"),
        }
    }
}
#[cfg(windows)]
fn main() -> std::result::Result<(), String> {
    // Let the UI thread finish its COM and window teardown before process exit.
    // The native PDF engine holds graphics resources beyond the last page.
    std::thread::Builder::new()
        .name("SXournal UI".into())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| run().map_err(|e| e.to_string()))
        .map_err(|e| e.to_string())?
        .join()
        .map_err(|_| "Window thread failed".to_owned())?
}

#[cfg(not(windows))]
fn main() -> eframe::Result<()> {
    run()
}

fn run() -> eframe::Result<()> {
    #[cfg(windows)]
    use winit::platform::windows::EventLoopBuilderExtWindows;
    #[cfg(windows)]
    let _sta = windows::core::init_sta().map_err(|e| eframe::Error::AppCreation(Box::new(e)))?;
    let mut args = std::env::args_os().skip(1);
    let mut path = args.next();
    let probe = path.as_deref() == Some(std::ffi::OsStr::new("--check-render"));
    if probe {
        path = Some(args.next().expect("Provide a sample PDF to check"));
    }
    eframe::run_native(
        "SXournal",
        eframe::NativeOptions {
            #[cfg(windows)]
            event_loop_builder: Some(Box::new(|builder| {
                builder.with_any_thread(true);
            })),
            viewport: ViewportBuilder::default()
                .with_inner_size([1180., 850.])
                .with_min_inner_size([840., 530.]),
            ..Default::default()
        },
        Box::new(move |cc| {
            cc.egui_ctx.set_visuals(Visuals::light());
            cc.egui_ctx.style_mut(|s| {
                s.spacing.button_padding = vec2(9., 6.);
                s.visuals.selection.bg_fill = TEAL;
                s.visuals.selection.stroke.color = Color32::WHITE;
                s.visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(235, 240, 244);
                s.visuals.override_text_color = Some(INK);
            });
            let mut app = App::default();
            if let Some(p) = path {
                app.load(p.into())
            } else if let Err(e) = app.offer_recovery(recovery::prompt) {
                app.recovery.error = format!("Could not load recovery copy: {e}");
            }
            if probe {
                Ok(Box::new(RenderCheck(app)) as Box<dyn eframe::App>)
            } else {
                app.updates.start();
                Ok(Box::new(app))
            }
        }),
    )
}
// Exercise the native graphics pipeline with a known nonblank PDF.
// Only pixel counts are reported. No image is written to disk.
struct RenderCheck(App);
impl eframe::App for RenderCheck {
    fn update(&mut self, ctx: &Context, frame: &mut eframe::Frame) {
        if self.0.closing {
            return;
        }
        self.0.update(ctx, frame);
        let counts = ctx.input(|i| {
            i.events.iter().find_map(|event| {
                let Event::Screenshot { image, .. } = event else {
                    return None;
                };
                let w = image.size[0];
                let h = image.size[1];
                let mut dark = 0;
                let mut white = 0;
                for row in image.pixels.chunks_exact(w).skip(h / 5).take(h * 2 / 3) {
                    for p in &row[w / 4..3 * w / 4] {
                        if p.r() < 140 {
                            dark += 1;
                        }
                        if p.r() > 250 {
                            white += 1;
                        }
                    }
                }
                Some((dark, white))
            })
        });
        if let Some((dark, white)) = counts {
            println!(
                "Pages: {}, canvas dark pixels: {dark}, white pixels: {white}",
                self.0.book.pages.len()
            );
            assert!(
                self.0.texture.is_some() && dark > 100 && white > 1000,
                "PDF rendering check failed: {}",
                self.0.message
            );
            self.0.closing = true;
            ctx.send_viewport_cmd(ViewportCommand::Close);
        } else {
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            ctx.request_repaint();
        }
    }
}
#[cfg(test)]
mod tests;
