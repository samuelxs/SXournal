use crate::document::{Book, Result, write_file};
use crate::link;
use std::{fs, path::Path};
use sxournal_core::xoj::{self, Notebook};
pub use xoj::PT;
pub fn is_xoj(p: &Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case("xoj"))
}
pub fn save(book: &Book, path: &Path) -> Result<()> {
    let digest = book
        .pages
        .iter()
        .any(|p| p.background.is_some())
        .then(|| link::hash(&book.bytes));
    let source = book.source.as_deref().and_then(Path::to_str);
    write_file(
        path,
        &xoj::encode(&book.pages, source, digest.as_deref(), xoj::MAX)?,
    )
}

pub fn open(path: &Path) -> Result<Book> {
    let Notebook {
        pages,
        source,
        digest,
    } = xoj::decode(fs::File::open(path)?, xoj::MAX)?;
    let mut book = if let Some(pdf) = source {
        let (chosen, bytes, changed) =
            link::resolve(path, Path::new(&pdf), digest.as_deref(), &mut link::Dialogs)?;
        let mut b = Book::from_pdf(bytes)?;
        b.source = Some(chosen);
        b.relinked = changed;
        b
    } else {
        Book::default()
    };

    book.validate_pages(&pages)?;
    book.pages = pages;
    Ok(book)
}
