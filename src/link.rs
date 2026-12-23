use crate::document::Result;
use rfd::{MessageButtons, MessageDialog, MessageDialogResult, MessageLevel};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};

pub fn hash(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}
pub enum Choice {
    Use,
    Search,
    Cancel,
}
pub trait Prompt {
    fn confirm(&mut self, path: &Path, known: bool) -> Choice;
    fn choose(&mut self, folder: &Path) -> Option<PathBuf>;
}
pub struct Dialogs;
impl Prompt for Dialogs {
    fn confirm(&mut self, path: &Path, known: bool) -> Choice {
        let why = if known {
            "The SHA-256 hash differs from the PDF you annotated."
        } else {
            "This notebook has no saved PDF hash."
        };
        let msg = format!(
            "{}\n\n{why}\nAnnotations may not line up. Use this PDF?\n\nYes — use this file and update the link on save.\nNo — keep looking for the original.\nCancel — stop opening the notebook.",
            path.display()
        );
        match MessageDialog::new()
            .set_level(MessageLevel::Warning)
            .set_title("Check the linked PDF")
            .set_description(msg)
            .set_buttons(MessageButtons::YesNoCancel)
            .show()
        {
            MessageDialogResult::Yes => Choice::Use,
            MessageDialogResult::No => Choice::Search,
            _ => Choice::Cancel,
        }
    }
    fn choose(&mut self, folder: &Path) -> Option<PathBuf> {
        rfd::FileDialog::new()
            .set_title("Locate the original PDF for these annotations")
            .set_directory(folder)
            .add_filter("PDF", &["pdf"])
            .pick_file()
    }
}
fn read(p: &Path) -> Result<Vec<u8>> {
    if !p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf")) {
        return Err("Select a PDF file".into());
    }
    let f = fs::File::open(p)?;
    let mut data = Vec::new();
    f.take((512 << 20) + 1).read_to_end(&mut data)?;
    if data.len() > 512 << 20 {
        return Err("PDF exceeds 512 MiB".into());
    }
    Ok(data)
}
fn check(path: &Path, data: &[u8], expected: Option<&str>, ui: &mut impl Prompt) -> Result<bool> {
    if expected.is_some_and(|s| hash(data) == s) {
        return Ok(true);
    }
    match ui.confirm(path, expected.is_some()) {
        Choice::Use => Ok(true),
        Choice::Search => Ok(false),
        Choice::Cancel => Err("Cancelled".into()),
    }
}
pub fn resolve(
    notebook: &Path,
    original: &Path,
    expected: Option<&str>,
    ui: &mut impl Prompt,
) -> Result<(PathBuf, Vec<u8>, bool)> {
    let notebook = std::path::absolute(notebook)?;
    let folder = notebook.parent().ok_or("Missing notebook directory")?;
    let name = original.file_name().ok_or("Invalid PDF name")?;
    // Windows absolute paths in shared Xournal files use backslashes.
    #[cfg(target_os = "linux")]
    let name = name
        .to_str()
        .and_then(|n| n.rsplit_once('\\'))
        .map_or(name, |(_, file)| std::ffi::OsStr::new(file));
    let local = folder.join(name);
    let mut named = vec![local.clone()];
    // Avoid automatically following network/device paths supplied by a notebook.
    if (cfg!(target_os = "linux")
        || matches!(original.components().next(),Some(std::path::Component::Prefix(p)) if matches!(p.kind(),std::path::Prefix::Disk(_))))
        && original.is_absolute()
        && original != local
    {
        named.push(original.to_owned());
    }
    for path in &named {
        if !path.is_file() {
            continue;
        }
        let Ok(bytes) = read(path) else { continue };
        let matches = expected.is_some_and(|s| hash(&bytes) == s);
        if matches
            || match ui.confirm(path, expected.is_some()) {
                Choice::Use => true,
                Choice::Search => false,
                Choice::Cancel => return Err("Cancelled".into()),
            }
        {
            return Ok((path.clone(), bytes, !matches || path != original));
        }
    }
    // A name alone is never enough for automatic recovery.
    if let Some(expected) = expected
        && let Ok(entries) = fs::read_dir(folder)
    {
        for entry in entries.flatten() {
            let p = entry.path();
            if named.contains(&p) || !entry.file_type().is_ok_and(|t| t.is_file()) {
                continue;
            }
            if let Ok(bytes) = read(&p)
                && hash(&bytes) == expected
            {
                return Ok((p, bytes, true));
            }
        }
    }
    loop {
        let path = ui.choose(folder).ok_or("Cancelled")?;
        let bytes = read(&path)?;
        if check(&path, &bytes, expected, ui)? {
            return Ok((path, bytes, true));
        }
    }
}
pub fn locate_embedded(dest: &Path, bytes: &[u8]) -> Result<PathBuf> {
    let mut dialog = Dialogs;
    let file = dialog
        .choose(dest.parent().unwrap_or(Path::new(".")))
        .ok_or("Cancelled")?;
    if read(&file)? != bytes {
        return Err("Choose the exact PDF embedded in this notebook to link it.".into());
    }
    Ok(file)
}
