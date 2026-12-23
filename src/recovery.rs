use super::*;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::Path,
    thread::JoinHandle,
    time::{Duration, Instant},
};
const INTERVAL: Duration = Duration::from_secs(10);
#[derive(Serialize, Deserialize)]
struct Snapshot {
    pdf_hash: String,
    page: usize,
    pages: Vec<Page>,
}
#[derive(Default)]
pub struct Recovery {
    root: Option<PathBuf>,
    file: Option<PathBuf>,
    lock: Option<fs::File>,
    due: Option<Instant>,
    writer: Option<JoinHandle<std::result::Result<(), String>>>,
    hash: Option<String>,
    pub pending: bool,
    pub error: String,
}
fn location(root: Option<&Path>, document: Option<&Path>) -> PathBuf {
    let folder = root.map(Path::to_owned).unwrap_or_else(|| {
        #[cfg(target_os = "linux")]
        return xdg_dir("XDG_STATE_HOME", ".local/state").join("recovery");
        #[cfg(windows)]
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("SXournal")
            .join("Recovery")
    });
    let key = document
        .map(|p| {
            let path = fs::canonicalize(p)
                .or_else(|_| std::path::absolute(p))
                .unwrap_or_else(|_| p.to_owned());
            #[cfg(target_os = "linux")]
            return link::hash(path.as_os_str().as_encoded_bytes());
            #[cfg(windows)]
            link::hash(path.to_string_lossy().to_lowercase().as_bytes())
        })
        .unwrap_or_else(|| "untitled".to_string());
    folder.join(format!("{key}.json"))
}
fn acquire(path: &Path) -> Result<fs::File> {
    fs::create_dir_all(path.parent().unwrap())?;
    let file = fs::File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(path.with_extension("lock"))?;
    file.try_lock()
        .map_err(|_| "Another window is editing this document")?;
    Ok(file)
}
pub enum Decision {
    Restore,
    Discard,
    Cancel,
}
pub fn prompt(name: &str, changed: bool) -> Decision {
    use rfd::*;
    let warning = if changed {
        "\n\nThe PDF has changed. Annotations may not line up."
    } else {
        ""
    };
    match MessageDialog::new().set_title("Recover unsaved annotations?")
 .set_description(format!("{name}\n\nSXournal found unsaved edits from an earlier session.{warning}\n\nYes — restore the edits for review.\nNo — delete the recovery copy.\nCancel — keep the copy for later and stop opening."))
 .set_buttons(MessageButtons::YesNoCancel).show(){
 MessageDialogResult::Yes=>Decision::Restore,
 MessageDialogResult::No=>Decision::Discard,
 _=>Decision::Cancel
 }
}
impl Recovery {
    fn join(&mut self) -> std::result::Result<(), String> {
        if let Some(job) = self.writer.take() {
            job.join()
                .map_err(|_| "Recovery worker stopped".to_string())??;
        }
        Ok(())
    }
    pub fn clear(&mut self) {
        // A queued write must never resurrect a snapshot after Save or Discard.
        let _ = self.join();
        let root = self.root.take();
        if let Some(path) = &self.file
            && let Err(e) = fs::remove_file(path)
            && e.kind() != std::io::ErrorKind::NotFound
        {
            self.error = format!("Could not clear recovery copy: {e}");
            return;
        }
        *self = Self {
            root,
            ..Default::default()
        };
    }
    fn launch(&mut self, key: Option<&Path>, book: &Book, page: usize) -> Result<()> {
        if self.file.is_none() {
            let file = location(self.root.as_deref(), key);
            let lock = acquire(&file)?;
            if file.try_exists()? {
                return Err("Reopen this document to review its existing recovery copy".into());
            }
            self.lock = Some(lock);
            self.file = Some(file);
        }
        let path = self.file.clone().unwrap();
        let pdf_hash = self
            .hash
            .get_or_insert_with(|| link::hash(&book.bytes))
            .clone();
        let snap = Snapshot {
            pdf_hash,
            page,
            pages: book.pages.clone(),
        };
        self.writer = Some(std::thread::Builder::new().name("autosave".into()).spawn(
            move || {
                let data = serde_json::to_vec(&snap).map_err(|e| e.to_string())?;
                write_file(&path, &data).map_err(|e| e.to_string())
            },
        )?);
        self.pending = false;
        Ok(())
    }
}
impl App {
    pub(super) fn recovery_key(&self) -> Option<&Path> {
        self.path.as_deref().or(self.book.source.as_deref())
    }
    pub fn offer_recovery(&mut self, ask: impl FnOnce(&str, bool) -> Decision) -> Result<bool> {
        let path = location(self.recovery.root.as_deref(), self.recovery_key());
        if !path.try_exists()? {
            return Ok(true);
        }
        let lock = acquire(&path)?;
        let mut snap: Snapshot = serde_json::from_slice(&fs::read(&path)?)?;
        let name = self
            .recovery_key()
            .and_then(|p| p.file_name())
            .map(|s| s.to_string_lossy())
            .unwrap_or("Untitled notebook".into());
        let hash = link::hash(&self.book.bytes);
        match ask(&name, snap.pdf_hash != hash) {
            Decision::Cancel => return Ok(false),
            Decision::Discard => fs::remove_file(path)?,
            Decision::Restore => {
                self.book.validate_pages(&snap.pages)?;
                for p in &mut snap.pages {
                    p.marks
                        .retain(|m| m.tool != Text || !m.text.trim().is_empty())
                }
                self.book.pages = snap.pages;
                self.index = snap.page.min(self.book.pages.len() - 1);
                self.recovery.lock = Some(lock);
                self.recovery.file = Some(path);
                self.recovery.hash = Some(hash);
                self.dirty = true;
                self.cached = None;
                self.message = "Recovered edits. Save to keep them.".into();
            }
        }
        Ok(true)
    }
    pub fn autosave(&mut self, ctx: &Context, now: Instant) {
        let key = self.recovery_key().map(Path::to_owned);
        let r = &mut self.recovery;
        if let Some(job) = &r.writer {
            if !job.is_finished() {
                ctx.request_repaint_after(Duration::from_millis(250));
                return;
            }
            match r.join() {
                Ok(()) => r.error.clear(),
                Err(e) => {
                    r.error = format!("Recovery failed: {e}");
                    r.pending = true
                }
            }
        }
        if !self.dirty && self.before.is_none() {
            if r.file.is_some() || r.pending {
                r.clear()
            }
            return;
        }
        if !r.pending {
            return;
        }
        let due = *r.due.get_or_insert(now + INTERVAL);
        if now < due {
            ctx.request_repaint_after(due - now);
            return;
        }
        r.due = None;
        if let Err(e) = r.launch(key.as_deref(), &self.book, self.index) {
            r.error = format!("Recovery unavailable: {e}");
        }
        ctx.request_repaint_after(Duration::from_millis(250));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn app(folder: &Path, name: &str) -> App {
        let mut app = App {
            path: Some(folder.join(name)),
            ..Default::default()
        };
        app.recovery.root = Some(folder.join("copies"));
        app
    }
    fn tick(a: &mut App) {
        let ctx = Context::default();
        let now = Instant::now();
        a.autosave(&ctx, now);
        a.autosave(&ctx, now + INTERVAL);
        a.recovery.join().unwrap();
    }
    #[test]
    fn crash_restore_and_save() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path();
        let mut a = app(folder, "notes.sxournal");
        let path = a.path.clone().unwrap();
        a.book.save(&path).unwrap();
        let original = fs::read(&path).unwrap();
        a.start(Text, PointerButton::Secondary, pos2(20., 40.), 2., false);
        a.marks()[0].text = "in progress".into();
        a.recovery.pending = true;
        tick(&mut a);
        assert_eq!(fs::read(&path).unwrap(), original);
        assert!(a.recovery.file.as_ref().unwrap().is_file());
        drop(a); // No normal close or discard.
        let mut other = app(folder, "different.sxournal");
        assert!(
            other
                .offer_recovery(|_, _| panic!("wrong notebook"))
                .unwrap()
        );
        let mut b = app(folder, "notes.sxournal");
        assert!(!b.offer_recovery(|_, _| Decision::Cancel).unwrap());
        assert!(
            b.offer_recovery(|_, changed| {
                assert!(!changed);
                Decision::Restore
            })
            .unwrap()
        );
        assert!(b.dirty);
        assert_eq!(b.page().marks[0].text, "in progress");
        assert_eq!(fs::read(&path).unwrap(), original);
        assert!(b.save(false));
        assert_eq!(Book::open(&path).unwrap().pages, b.book.pages);
        assert!(b.offer_recovery(|_, _| panic!("stale recovery")).unwrap());
    }
    #[test]
    fn repeat_snapshot_and_discard() {
        let d = tempfile::tempdir().unwrap();
        let mut a = app(d.path(), "file.xoj");
        for x in [10., 40.] {
            a.start(Pen, PointerButton::Primary, pos2(x, 20.), 2., false);
            a.finish();
            tick(&mut a);
        }
        let path = a.recovery.file.clone().unwrap();
        let snap: Snapshot = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(snap.pages[0].marks.len(), 2);
        drop(a);
        let mut b = app(d.path(), "file.xoj");
        b.offer_recovery(|_, _| Decision::Discard).unwrap();
        assert!(!path.exists());
        assert!(!b.dirty);
    }
}
