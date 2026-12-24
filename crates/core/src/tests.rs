use super::*;

#[test]
fn rejects_invalid_input_and_unreadable_saves() {
    let mut p = Page::default();
    let pages = std::slice::from_ref(&p);
    assert!(xoj::encode(pages, None, None, 10).is_err());
    let bytes = xoj::encode(pages, None, None, xoj::MAX).unwrap();
    assert!(xoj::decode(bytes.as_slice(), 10).is_err());
    assert!(xoj::decode(&bytes[..bytes.len() - 3], xoj::MAX).is_err());
    p.background = Some(3);
    assert!(validate_pages(&[p.clone()], Some(3)).is_err());
    assert!(xoj::encode(&[p.clone()], None, None, xoj::MAX).is_err());
    assert!(xoj::encode(&[p], Some("name"), Some("bad"), xoj::MAX).is_err());
}

#[test]
fn history_is_bounded_and_new_edits_discard_redo() {
    let mut pages = [Page::default(), Page::default()];
    let mut history = History::default();
    for i in 0..101 {
        history.record(1, pages[1].clone());
        pages[1].size[0] = 100. + i as f32;
    }
    for _ in 0..100 {
        assert_eq!(history.step(&mut pages, false), Some(1));
    }
    assert!(!history.can_undo());
    assert_eq!(pages[1].size[0], 100.);
    assert_eq!(history.step(&mut pages, true), Some(1));
    assert_eq!(pages[1].size[0], 101.);
    history.record(0, pages[0].clone());
    assert!(!history.can_redo());
}
