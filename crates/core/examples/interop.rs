//! Host side of android/test.sh. Only synthetic notebook data crosses adb.
use std::{env, fs, path::PathBuf};
use sxournal_core::{Mark, Page, Result, Tool, hash, xoj};

fn main() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let mode = args.next().ok_or("Expected write or verify")?;
    let path = PathBuf::from(args.next().ok_or("Missing test file")?);
    let digest = hash(b"fixture");
    if mode == "write" {
        let page = Page {
            background: Some(0),
            marks: vec![
                Mark {
                    tool: Tool::Text,
                    points: vec![[100., 80.]],
                    color: [210, 54, 66],
                    width: 32.,
                    text: "Café & <notes>".into(),
                    extent: [0.; 2],
                },
                Mark {
                    tool: Tool::Highlight,
                    points: vec![[12., 24.], [96., 24.]],
                    color: [255, 211, 35],
                    width: 16.,
                    text: String::new(),
                    extent: [0.; 2],
                },
            ],
            ..Page::default()
        };
        fs::write(
            path,
            xoj::encode(
                &[page, Page::default()],
                Some(r"C:\notes\source.pdf"),
                Some(&digest),
                xoj::MAX,
            )?,
        )?;
    } else if mode == "verify" {
        let returned = xoj::decode(fs::File::open(path)?, xoj::MAX)?;
        assert_eq!(returned.source.as_deref(), Some("source.pdf"));
        assert_eq!(returned.digest, Some(digest));
        assert_eq!(returned.pages.len(), 2);
        assert_eq!(returned.pages[0].background, Some(0));
        assert_eq!(returned.pages[1].background, None);
        let marks = &returned.pages[0].marks;
        assert_eq!(marks[0].text, "Café & <notes> ✓");
        assert_eq!(marks[0].width, 36.);
        assert_eq!(marks[0].color, [210, 54, 66]);
        assert_eq!(marks[1].tool, Tool::Highlight);
        assert_eq!(marks[1].points, [[12., 24.], [96., 24.]]);
        println!("PASS desktop -> Android edit -> desktop");
    } else {
        return Err("Expected write or verify".into());
    }
    Ok(())
}
