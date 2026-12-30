use super::*;
use PointerButton::*;
#[cfg(target_os = "linux")]
#[test]
fn linked_windows_pdf_in_linux_folder() {
    let d = tempfile::tempdir().unwrap();
    let pdf = d.path().join("article.pdf");
    std::fs::write(&pdf, b"original").unwrap();
    let mut ui = Script::default();
    let (found, _, moved) = link::resolve(
        &d.path().join("article.xoj"),
        std::path::Path::new(r"C:\papers\article.pdf"),
        Some(&link::hash(b"original")),
        &mut ui,
    )
    .unwrap();
    assert_eq!(found, pdf);
    assert!(moved);
    assert_eq!(ui.picks, 0);
}
fn line(app: &mut App) {
    app.start(Line, Primary, pos2(30., 60.), 5., false);
    app.motion(pos2(130., 62.), 5., false);
    app.finish();
}
#[test]
fn temporary_erase_undo_redo() {
    let mut app = App {
        bindings: DEFAULTS,
        ..App::default()
    };
    line(&mut app);
    assert_eq!(app.page().marks[0].points[1], [130., 60.]);
    app.start(Erase, Middle, pos2(80., 15.), 5., false);
    app.motion(pos2(80., 90.), 5., false);
    app.finish();
    assert!(app.page().marks.is_empty());
    assert_eq!(app.bindings[0], Pen);
    app.history(false);
    assert_eq!(app.page().marks.len(), 1);
    app.history(true);
    assert!(app.page().marks.is_empty());
}
#[test]
fn move_and_delete_group() {
    let mut a = App::default();
    line(&mut a);
    a.start(Text, Secondary, pos2(50., 20.), 5., false);
    a.marks()[1].text = "Olá".into();
    a.marks()[1].extent = [30., 24.];
    a.finish();
    a.start(Select, Extra1, pos2(10., 5.), 5., false);
    a.motion(pos2(170., 100.), 5., false);
    a.finish();
    assert_eq!(a.selected.len(), 2);
    a.start(Select, Extra1, pos2(55., 22.), 5., false);
    a.motion(pos2(65., 32.), 5., false);
    a.finish();
    assert_eq!(a.page().marks[0].points[0], [40., 70.]);
    a.remove_selected();
    assert!(a.page().marks.is_empty());
    a.history(false);
    assert_eq!(a.page().marks.len(), 2)
}
#[test]
#[cfg(windows)]
fn windows_pdf_repeated_render_and_close() {
    #[cfg(windows)]
    let _sta = windows::core::init_sta().unwrap();
    use pdf_writer::{Content, Pdf, Rect, Ref};
    let mut doc = Pdf::new();
    let (catalog, pages, page, content) = (Ref::new(1), Ref::new(2), Ref::new(3), Ref::new(4));
    doc.catalog(catalog).pages(pages);
    doc.pages(pages).kids([page]).count(1);
    doc.page(page)
        .parent(pages)
        .media_box(Rect::new(0., 0., 240., 180.))
        .crop_box(Rect::new(10., 20., 154., 92.))
        .rotate(90)
        .contents(content);
    let mut ink = Content::new();
    ink.set_fill_rgb(1., 0., 0.)
        .rect(64., 38., 36., 36.)
        .fill_nonzero();
    doc.stream(content, &ink.finish());
    let bytes = doc.finish();
    for _ in 0..5 {
        let book = Book::from_pdf(bytes.clone()).unwrap();
        let page = &book.pages[0];
        assert_eq!(page.size, [96., 192.]);
        let image = book.raster(page, 1.25).unwrap();
        assert_eq!(image.dimensions(), (120, 240));
        assert_eq!(image.get_pixel(60, 120).0, [255, 0, 0]);
        assert_eq!(image.get_pixel(1, 1).0, [255; 3]);
        drop(book);
        assert_eq!(image.get_pixel(60, 120).0, [255, 0, 0]);
    }
}
#[test]
fn export_import_save_reload() {
    #[cfg(windows)]
    let _sta = windows::core::init_sta().unwrap();
    let mut a = App::default();
    line(&mut a);
    a.book.pages.push(Page::default());
    a.goto(1);
    a.start(Text, Secondary, pos2(55., 33.), 3., false);
    a.marks()[0].text = "Test".into();
    a.finish();
    let pdf = a.book.export().unwrap();
    let mut b = Book::from_pdf(pdf.clone()).unwrap();
    assert_eq!(b.pages.len(), 2);
    let img = b.raster(&b.pages[0], 1.).unwrap();
    assert!(img.get_pixel(80, 60)[0] < 110);
    let img = b.raster(&b.pages[1], 1.).unwrap();
    assert!(img.pixels().any(|p| p[0] < 90));
    b.pages[0].marks = a.book.pages[0].marks.clone();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sample.sxournal");
    b.save(&path).unwrap();
    b.save(&path).unwrap();
    let restored = Book::open(&path).unwrap();
    assert_eq!(b.pages, restored.pages);
    assert_eq!(pdf, restored.bytes);
    assert!(restored.export().unwrap().starts_with(b"%PDF"));
}
#[test]
fn blank_and_invalid_inputs() {
    #[cfg(windows)]
    let _sta = windows::core::init_sta().unwrap();
    let mut app = App {
        bindings: DEFAULTS,
        ..App::default()
    };
    app.start(Text, Primary, pos2(10., 10.), 2., false);
    app.finish();
    assert!(!app.dirty);
    assert!(Book::from_pdf(vec![1, 2, 3]).is_err());
}
#[test]
fn canvas_switches_between_buttons_and_typing() {
    let ctx = Context::default();
    let mut app = App {
        bindings: DEFAULTS,
        ..App::default()
    };
    let frame = |app: &mut App, events: Vec<Event>| {
        let raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000., 800.))),
            events,
            ..Default::default()
        };
        let _ = ctx.run(raw, |ctx| {
            app.keys(ctx);
            CentralPanel::default().show(ctx, |ui| app.canvas(ui, true));
        });
    };
    let click = |button, pressed, x| Event::PointerButton {
        pos: pos2(x, 180.),
        button,
        pressed,
        modifiers: Modifiers::NONE,
    };
    frame(&mut app, vec![]);
    frame(
        &mut app,
        vec![click(Primary, true, 210.), click(Primary, false, 400.)],
    );
    frame(
        &mut app,
        vec![click(Middle, true, 300.), click(Middle, false, 300.)],
    );
    assert!(app.page().marks.is_empty());
    frame(
        &mut app,
        vec![click(Secondary, true, 230.), click(Secondary, false, 230.)],
    );
    frame(
        &mut app,
        vec![Event::Text("these letters stay text".into())],
    );
    frame(
        &mut app,
        vec![click(Primary, true, 600.), click(Primary, false, 640.)],
    );
    assert_eq!(app.page().marks.len(), 2);
    assert_eq!(app.page().marks[0].text, "these letters stay text");
    let start = app.page().marks[0].points[0][0];
    frame(
        &mut app,
        vec![click(Extra1, true, 239.), click(Extra1, false, 340.)],
    );
    assert_eq!(app.page().marks[0].points[0][0], start + 101.);
    assert_eq!(app.bindings[0], Pen);
}
#[test]
fn pdf_suggests_original_xournal_name_and_reopens() {
    #[cfg(windows)]
    let _sta = windows::core::init_sta().unwrap();
    assert_eq!(DEFAULTS, [Pen, Text, Erase, Select, Highlight]);
    let mut a = App {
        bindings: DEFAULTS,
        ..Default::default()
    };
    assert_eq!(a.suggested_path(), PathBuf::from("Notebook.sxournal"));
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Estudo 2.3.PDF");
    let pdf = a.book.export().unwrap();
    std::fs::write(&path, &pdf).unwrap();
    a.load(path.clone());
    let dest = a.suggested_path();
    assert_eq!(dest, dir.path().join("Estudo 2.3.xoj"));
    line(&mut a);
    a.start(Text, Secondary, pos2(45., 30.), 3., false);
    let note = "Café & <notes>\nsecond line";
    a.marks()[1].text = note.into();
    a.finish();
    a.book.pages.push(Page::default());
    a.book.save(&dest).unwrap();
    a.book.save(&dest).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), pdf);
    let b = Book::open(&dest).unwrap();
    assert_eq!(b.bytes, pdf);
    assert_eq!(b.pages.len(), 2);
    assert_eq!(b.pages[0].marks[1].text, note);
    assert_eq!(b.pages[0].marks[0].points, a.page().marks[0].points);
    let sibling = dir.path().join("Estudo 2.3.xoj.bg.pdf");
    assert!(!sibling.exists());
    let renamed = dir.path().join("New & revised.pdf");
    std::fs::rename(&path, &renamed).unwrap();
    let moved = Book::open(&dest).unwrap();
    assert_eq!(moved.source.as_ref(), Some(&renamed));
    assert!(moved.relinked);
    moved.save(&dest).unwrap();
    assert!(!Book::open(&dest).unwrap().relinked);
}

#[derive(Default)]
struct Script {
    choices: std::collections::VecDeque<link::Choice>,
    files: std::collections::VecDeque<PathBuf>,
    warned: Vec<PathBuf>,
    picks: usize,
}
impl link::Prompt for Script {
    fn choose(&mut self, _: &std::path::Path) -> Option<PathBuf> {
        self.picks += 1;
        self.files.pop_front()
    }
    fn confirm(&mut self, p: &std::path::Path, known: bool) -> link::Choice {
        assert!(known);
        self.warned.push(p.to_owned());
        self.choices.pop_front().expect("Unexpected prompt")
    }
}
#[test]
fn changed_same_name_requires_approval_or_recovers_renamed_original() {
    use link::Choice::*;
    let d = tempfile::tempdir().unwrap();
    let pdf = d.path().join("article.pdf");
    let xoj = pdf.with_extension("xoj");
    let other = d.path().join("renamed.pdf");
    std::fs::write(&pdf, b"changed").unwrap();
    std::fs::write(&other, b"original").unwrap();
    let hash = link::hash(b"original");
    let mut ui = Script {
        choices: [Cancel, Use, Search].into(),
        ..Default::default()
    };
    assert!(link::resolve(&xoj, &pdf, Some(&hash), &mut ui).is_err());
    let (_, bytes, dirty) = link::resolve(&xoj, &pdf, Some(&hash), &mut ui).unwrap();
    assert_eq!(bytes, b"changed");
    assert!(dirty);
    let (found, bytes, _) = link::resolve(&xoj, &pdf, Some(&hash), &mut ui).unwrap();
    assert_eq!(found, other);
    assert_eq!(bytes, b"original");
    assert_eq!(ui.warned, vec![pdf; 3]);
    assert_eq!(ui.picks, 0);
}
#[test]
fn manually_selected_pdf_can_be_rejected_accepted_or_cancelled() {
    use link::Choice::*;
    let d = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let pdf = d.path().join("missing.pdf");
    let xoj = pdf.with_extension("xoj");
    let wrong = outside.path().join("wrong.pdf");
    let right = outside.path().join("right.pdf");
    std::fs::write(&wrong, b"changed").unwrap();
    std::fs::write(&right, b"original").unwrap();
    let hash = link::hash(b"original");
    let mut ui = Script {
        choices: [Search, Use, Cancel].into(),
        files: [wrong.clone(), right.clone(), wrong.clone(), wrong.clone()].into(),
        ..Default::default()
    };
    assert_eq!(
        link::resolve(&xoj, &pdf, Some(&hash), &mut ui).unwrap().0,
        right
    );
    assert_eq!(
        link::resolve(&xoj, &pdf, Some(&hash), &mut ui).unwrap().0,
        wrong
    );
    assert!(link::resolve(&xoj, &pdf, Some(&hash), &mut ui).is_err());
    assert!(link::resolve(&xoj, &pdf, Some(&hash), &mut ui).is_err());
    assert_eq!(ui.warned, vec![wrong; 3]);
    assert_eq!(ui.picks, 5);
}
