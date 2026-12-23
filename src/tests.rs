use super::*;
use PointerButton::*;
fn line(app: &mut App) {
    app.start(Line, Primary, pos2(30., 60.), 5., false);
    app.motion(pos2(130., 62.), 5., false);
    app.finish();
}
#[test]
fn temporary_erase_undo_redo() {
    let mut app = App::default();
    line(&mut app);
    assert_eq!(app.page().marks[0].points[1], [130., 60.]);
    app.start(Erase, Secondary, pos2(80., 15.), 5., false);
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
    a.start(Text, Extra1, pos2(50., 20.), 5., false);
    a.marks()[1].text = "Olá".into();
    a.marks()[1].extent = [30., 24.];
    a.finish();
    a.start(Select, Middle, pos2(10., 5.), 5., false);
    a.motion(pos2(170., 100.), 5., false);
    a.finish();
    assert_eq!(a.selected.len(), 2);
    a.start(Select, Middle, pos2(55., 22.), 5., false);
    a.motion(pos2(65., 32.), 5., false);
    a.finish();
    assert_eq!(a.page().marks[0].points[0], [40., 70.]);
    a.remove_selected();
    assert!(a.page().marks.is_empty());
    a.history(false);
    assert_eq!(a.page().marks.len(), 2)
}
#[test]
fn export_import_save_reload() {
    let mut a = App::default();
    line(&mut a);
    a.book.pages.push(Page::default());
    a.goto(1);
    a.start(Text, Extra1, pos2(55., 33.), 3., false);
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
    let mut app = App::default();
    app.start(Text, Primary, pos2(10., 10.), 2., false);
    app.finish();
    assert!(!app.dirty);
    assert!(Book::from_pdf(vec![1, 2, 3]).is_err());
}
#[test]
fn canvas_switches_between_buttons_and_typing() {
    let ctx = Context::default();
    let mut app = App::default();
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
        vec![click(Secondary, true, 300.), click(Secondary, false, 300.)],
    );
    assert!(app.page().marks.is_empty());
    frame(
        &mut app,
        vec![click(Extra1, true, 230.), click(Extra1, false, 230.)],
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
        vec![click(Middle, true, 239.), click(Middle, false, 340.)],
    );
    assert_eq!(app.page().marks[0].points[0][0], start + 101.);
    assert_eq!(app.bindings[0], Pen);
}
