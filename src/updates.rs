use eframe::egui::*;
use std::{
    fs,
    io::Write,
    path::PathBuf,
    process::{Command, Stdio},
    thread::JoinHandle,
    time::{Duration, SystemTime},
};
use sxournal_core::updates::{API, Offer, RELEASES, select};
const VERSION: &str = env!("CARGO_PKG_VERSION");
type Outcome<T> = Result<T, String>;

fn setting(name: &str) -> PathBuf {
    super::config().with_file_name(name)
}
fn managed() -> bool {
    std::env::var_os("SNAP").is_some()
        || std::env::var_os("APPX_PACKAGE_FAMILY_NAME").is_some()
        || std::env::current_exe().is_ok_and(|p| {
            p.components()
                .any(|c| c.as_os_str().eq_ignore_ascii_case("WindowsApps"))
        })
}
#[cfg(windows)]
fn system(file: &str) -> PathBuf {
    PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into()))
        .join("System32")
        .join(file)
}
fn fetch(endpoint: &str, limit: u64, binary: bool) -> Outcome<Vec<u8>> {
    #[cfg(windows)]
    let mut cmd = Command::new(system("curl.exe"));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    #[cfg(not(windows))]
    let mut cmd = Command::new("/usr/bin/curl");
    let mut child = cmd
        .args([
            "-q",
            "--silent",
            "--fail",
            "--location",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--max-redirs",
            "4",
            "--connect-timeout",
            "10",
            "--max-time",
            "120",
            "--max-filesize",
            &limit.to_string(),
            "-A",
            "SXournal",
            "-H",
            if binary {
                "Accept: application/octet-stream"
            } else {
                "Accept: application/vnd.github+json"
            },
            "--config",
            "-",
            &format!("{API}{endpoint}"),
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "System curl unavailable")?;
    // Never expose a token in a command line, URL or log. curl strips
    // Authorization on redirects to a different host.
    let mut input = child.stdin.take().unwrap();
    if let Ok(token) = std::env::var("SXOURNAL_GITHUB_TOKEN")
        && !token.is_empty()
        && token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        let _ = writeln!(input, "header = \"Authorization: Bearer {token}\"");
    }
    drop(input);
    let response = child.wait_with_output().map_err(|_| "Network error")?;
    if !response.status.success() || response.stdout.len() as u64 > limit {
        return Err("GitHub request failed. Check connectivity or access and retry later.".into());
    }
    Ok(response.stdout)
}
fn verify(o: &Offer, data: &[u8]) -> Outcome<()> {
    if data.len() as u64 != o.size || sxournal_core::hash(data) != o.sha256 {
        return Err("Installer verification failed. Nothing was installed.".into());
    }
    Ok(())
}
fn stage(o: Offer) -> Outcome<tempfile::TempPath> {
    let bytes = fetch(&format!("/assets/{}", o.asset), o.size, true)?;
    stage_bytes(&o, &bytes)
}
fn stage_bytes(o: &Offer, bytes: &[u8]) -> Outcome<tempfile::TempPath> {
    verify(o, bytes)?;
    let suffix = if cfg!(windows) { ".msi" } else { ".deb" };
    let mut f = tempfile::Builder::new()
        .prefix("sxournal-")
        .suffix(suffix)
        .tempfile()
        .map_err(|e| e.to_string())?;
    f.write_all(bytes)
        .and_then(|_| f.as_file().sync_all())
        .map_err(|e| e.to_string())?;
    Ok(f.into_temp_path())
}
#[cfg(windows)]
fn installer(file: &std::path::Path) -> Command {
    let mut cmd = Command::new(system("msiexec.exe"));
    cmd.env_remove("SXOURNAL_GITHUB_TOKEN")
        .arg("/i")
        .arg(file)
        .arg("/passive")
        .arg("MSIRESTARTMANAGERCONTROL=Disable")
        .arg("/norestart");
    cmd
}
#[cfg(windows)]
fn install(path: tempfile::TempPath) -> Outcome<()> {
    let file = path.keep().map_err(|e| e.to_string())?;
    if let Err(e) = installer(&file).spawn() {
        let _ = fs::remove_file(file);
        return Err(e.to_string());
    }
    Ok(())
}
#[cfg(not(windows))]
fn installer(path: &std::path::Path) -> Command {
    let mut cmd = Command::new("/usr/bin/pkexec");
    cmd.env_remove("SXOURNAL_GITHUB_TOKEN")
        .args(["/usr/bin/apt-get", "--no-remove", "-y", "install"])
        .arg(path);
    cmd
}
#[cfg(not(windows))]
fn install(path: tempfile::TempPath) -> Outcome<()> {
    let status = installer(&path).status().map_err(|e| e.to_string())?;
    if !status.success() {
        return Err("Installation cancelled or failed. Check your package manager.".into());
    }
    Ok(())
}

enum Task {
    Check(Option<Offer>),
    Ready(tempfile::TempPath),
    Installed,
}
#[derive(Clone, Copy)]
enum Choice {
    Automatic,
    Once,
    Later,
}
#[derive(Default)]
pub struct Updates {
    pub visible: bool,
    automatic: bool,
    background: bool,
    status: String,
    offer: Option<Offer>,
    job: Option<JoinHandle<Outcome<Task>>>,
    installing: bool,
    #[cfg(test)]
    fixture: Option<Vec<u8>>,
}
impl Updates {
    pub fn start(&mut self) {
        self.automatic = setting("automatic").is_file();
        if !managed()
            && !cfg!(test)
            && !fs::metadata(setting("last-check"))
                .and_then(|f| f.modified())
                .is_ok_and(|t| {
                    SystemTime::now()
                        .duration_since(t)
                        .is_ok_and(|d| d < Duration::from_secs(86400))
                })
        {
            self.check(true);
        }
    }
    pub fn open(&mut self) {
        self.visible = true;
        self.background = false;
        if self.job.is_none() && self.offer.is_none() && !managed() {
            self.check(false);
        }
    }
    fn check(&mut self, background: bool) {
        self.background = background;
        self.status = "Checking GitHub…".into();
        self.job = Some(std::thread::spawn(|| {
            let bytes = fetch("?per_page=100", 8 << 20, false)?;
            let result = select(&bytes, VERSION, std::env::consts::OS)?;
            let path = setting("last-check");
            let _ = fs::create_dir_all(path.parent().unwrap());
            let _ = fs::write(path, []);
            Ok(Task::Check(result))
        }));
    }
    fn preference(&mut self, enable: bool, p: PathBuf) -> bool {
        let result = if enable {
            fs::create_dir_all(p.parent().unwrap()).and_then(|_| fs::write(p, []))
        } else {
            match fs::remove_file(p) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                result => result,
            }
        };
        if let Err(e) = result {
            self.status = format!("Could not change preference: {e}");
            return false;
        }
        self.automatic = enable;
        true
    }
    fn choose(&mut self, choice: Choice, path: PathBuf) -> bool {
        match choice {
            Choice::Automatic => self.preference(true, path) && self.offer.is_some(),
            Choice::Once => self.offer.is_some(),
            Choice::Later => {
                self.visible = false;
                self.offer = None;
                false
            }
        }
    }
    fn download(&mut self) {
        let Some(o) = self.offer.clone() else { return };
        self.status = "Downloading and verifying installer…".into();
        #[cfg(test)]
        if let Some(bytes) = self.fixture.take() {
            self.job = Some(std::thread::spawn(move || {
                stage_bytes(&o, &bytes).map(Task::Ready)
            }));
            return;
        }
        self.job = Some(std::thread::spawn(move || stage(o).map(Task::Ready)));
    }
    fn apply(&mut self, result: Outcome<Task>, dirty: bool) -> bool {
        match result {
            Ok(Task::Check(offer)) => {
                self.offer = offer;
                if self.offer.is_none() {
                    self.status = "You’re up to date.".into();
                } else {
                    self.visible = true;
                    self.status.clear();
                    if self.background && self.automatic && !dirty {
                        self.download();
                    }
                }
            }
            Ok(Task::Ready(path)) if !dirty => {
                self.installing = true;
                self.status = "Starting system installer…".into();
                self.job = Some(std::thread::spawn(move || {
                    install(path).map(|_| Task::Installed)
                }));
            }
            Ok(Task::Ready(_)) => self.status = "Save your work and try again.".into(),
            Ok(Task::Installed) => return true,
            Err(e) => {
                self.installing = false;
                self.status = e;
            }
        }
        false
    }
    pub fn poll(&mut self, ctx: &Context, idle: bool, dirty: bool) -> bool {
        if self.job.is_some() {
            ctx.request_repaint_after(Duration::from_millis(200));
            if idle && self.job.as_ref().unwrap().is_finished() {
                let result = self
                    .job
                    .take()
                    .unwrap()
                    .join()
                    .unwrap_or_else(|_| Err("Update interrupted".into()));
                if self.apply(result, dirty) {
                    return true;
                }
            }
        }
        if !self.visible {
            return false;
        }
        Modal::new(Id::new("updates")).show(ctx, |ui| self.dialog(ui, dirty));
        false
    }
    fn dialog(&mut self, ui: &mut Ui, dirty: bool) {
        ui.set_max_width(490.);
        ui.heading(format!("SXournal · installed v{VERSION}"));
        if managed() {
            ui.label("Use your app store to check for updates.");
            if ui.button("Close").clicked() {
                self.visible = false;
            }
            return;
        }
        if let Some(o) = &self.offer {
            ui.heading(format!("What’s new in {}", o.tag));
            ScrollArea::vertical()
                .max_height(ui.ctx().screen_rect().height() * 0.35)
                .show(ui, |ui| {
                    ui.label(&o.notes);
                });
            ui.hyperlink_to("Full release notes", &o.url);
            if dirty {
                ui.label("Save your annotations before updating.");
            } else {
                ui.label("SXournal closes for installation. Automatic updates include this release. Your system may ask for approval.");
            }
        } else {
            ui.label("Automatic updates start verified installers after a startup check. Your system may ask for approval.");
            ui.hyperlink_to("Releases and manual downloads", RELEASES);
        }
        ui.label(&self.status);
        if self.job.is_some() {
            ui.spinner();
            // A detached download can only return a temporary file. Dropping
            // the handle discards that file without ever launching it.
            if !self.installing && ui.button("Cancel").clicked() {
                self.job = None;
                self.visible = false;
                self.offer = None;
            }
            return;
        }
        let mut decision = None;
        if self.automatic && ui.button("Disable automatic updates").clicked() {
            self.preference(false, setting("automatic"));
        }
        ui.horizontal_wrapped(|ui| {
            if !self.automatic
                && ui
                    .add_enabled(
                        !dirty || self.offer.is_none(),
                        Button::new("Enable automatic updates"),
                    )
                    .clicked()
            {
                decision = Some(Choice::Automatic);
            }
            if self.offer.is_some() {
                if ui.add_enabled(!dirty, Button::new("Update once")).clicked() {
                    decision = Some(Choice::Once);
                }
            } else if ui.button("Check again").clicked() {
                self.check(false);
            }
            if ui.button("Later").clicked() {
                decision = Some(Choice::Later);
            }
        });
        if let Some(choice) = decision
            && self.choose(choice, setting("automatic"))
        {
            self.download();
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    // Stop at the installer boundary. Never replace the developer's application.
    #[test]
    #[ignore = "Requires the three local release packages in target/dist"]
    fn candidate_update() {
        let platforms = [
            ("windows", format!("SXournal-{VERSION}-x64.msi")),
            ("linux", format!("sxournal_{VERSION}-1_amd64.deb")),
            ("android", format!("SXournal-{VERSION}.apk")),
        ];
        let assets: Vec<_> = platforms
            .iter()
            .enumerate()
            .map(|(i, (_, name))| {
                let bytes = fs::read(PathBuf::from("target/dist").join(name)).unwrap();
                serde_json::json!({"id":i+1,"name":name,"size":bytes.len(),"state":"uploaded",
                "digest":format!("sha256:{}",sxournal_core::hash(&bytes))})
            })
            .collect();
        let feed=serde_json::to_vec(&serde_json::json!([{
            "tag_name":format!("v{VERSION}"),"draft":false,"prerelease":false,
            "published_at":"2026-12-26T00:00:00Z","body":"Focus mode and editable font sizes\n## Full changelog\nDetails",
            "assets":assets
        }])).unwrap();
        for (platform, name) in platforms {
            assert!(select(&feed, VERSION, platform).unwrap().is_none());
            let offer = select(&feed, "0.1.0", platform).unwrap().unwrap();
            assert_eq!(
                offer.notes,
                format!("v{VERSION}\nFocus mode and editable font sizes\n\n")
            );
            assert_eq!(offer.url, format!("{RELEASES}/tag/v{VERSION}"));
            let data = fs::read(PathBuf::from("target/dist").join(name)).unwrap();
            verify(&offer, &data).unwrap();
            if platform != std::env::consts::OS {
                continue;
            }
            for action in [Choice::Later, Choice::Once, Choice::Automatic] {
                let dir = tempfile::tempdir().unwrap();
                let pref = dir.path().join("automatic");
                let mut u = Updates {
                    fixture: Some(data.clone()),
                    ..Default::default()
                };
                u.apply(Ok(Task::Check(Some(offer.clone()))), false);
                assert!(u.visible && u.job.is_none());
                if !u.choose(action, pref.clone()) {
                    assert!(matches!(action, Choice::Later) && u.job.is_none() && !pref.exists());
                    continue;
                }
                u.download();
                let Task::Ready(path) = u.job.take().unwrap().join().unwrap().unwrap() else {
                    panic!()
                };
                assert_eq!(fs::read(&path).unwrap(), data);
                assert!(installer(&path).get_args().any(|a| a == path.as_os_str()));
                let mut next = Updates {
                    background: true,
                    automatic: pref.is_file(),
                    fixture: Some(data.clone()),
                    ..Default::default()
                };
                next.apply(Ok(Task::Check(Some(offer.clone()))), false);
                if matches!(action, Choice::Once) {
                    assert!(next.job.is_none());
                    continue;
                }
                let ready = next.job.take().unwrap().join().unwrap().unwrap();
                assert!(matches!(ready, Task::Ready(_)));
                // An edit completed while the download was in flight.
                assert!(!next.apply(Ok(ready), true));
                assert!(!next.installing && next.job.is_none());
                let mut broken = data.clone();
                broken.pop();
                next.fixture = Some(broken);
                next.apply(Ok(Task::Check(Some(offer.clone()))), false);
                let failure = next.job.take().unwrap().join().unwrap();
                assert!(failure.is_err());
                assert!(!next.apply(failure, false) && !next.installing);
            }
        }
    }
    #[test]
    fn installer_arguments_are_separate_and_do_not_force_a_restart() {
        let file = std::path::Path::new("folder with spaces/package");
        let cmd = installer(file);
        let args: Vec<_> = cmd.get_args().collect();
        #[cfg(windows)]
        {
            assert!(std::path::Path::new(cmd.get_program()).ends_with("msiexec.exe"));
            assert_eq!(
                args,
                [
                    "/i",
                    "folder with spaces/package",
                    "/passive",
                    "MSIRESTARTMANAGERCONTROL=Disable",
                    "/norestart"
                ]
            );
        }
        #[cfg(not(windows))]
        {
            assert_eq!(cmd.get_program(), "/usr/bin/pkexec");
            assert_eq!(
                args,
                [
                    "/usr/bin/apt-get",
                    "--no-remove",
                    "-y",
                    "install",
                    "folder with spaces/package"
                ]
            );
        }
    }
    #[test]
    #[ignore = "Read-only GitHub integration check. Downloads without executing."]
    fn live_release() {
        let bytes = fetch("?per_page=100", 8 << 20, false).unwrap();
        for os in ["windows", "linux", "android"] {
            let offer = select(&bytes, "0.0.0", os).unwrap().unwrap();
            let data = fetch(&format!("/assets/{}", offer.asset), offer.size, true).unwrap();
            verify(&offer, &data).unwrap();
            println!("{os} {} verified {} bytes", offer.tag, offer.size);
        }
    }
    fn sample() -> Offer {
        Offer {
            tag: "v1.0.0".into(),
            notes: "Notes".into(),
            url: String::new(),
            asset: 1,
            size: 3,
            sha256: sxournal_core::hash(b"abc"),
        }
    }
    #[test]
    fn choices_and_persistence() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("automatic");
        let mut u = Updates {
            visible: true,
            offer: Some(sample()),
            ..Default::default()
        };
        assert!(u.choose(Choice::Once, p.clone()));
        assert!(!u.automatic && !p.exists());
        assert!(!u.choose(Choice::Later, p.clone()));
        assert!(!u.visible && u.offer.is_none() && u.job.is_none() && !p.exists());
        u.offer = Some(sample());
        assert!(u.choose(Choice::Automatic, p.clone()));
        assert!(u.automatic && p.is_file());
        assert!(u.preference(false, p.clone()));
        assert!(!u.automatic && !p.exists());
        assert!(!u.choose(Choice::Automatic, dir.path().to_owned()));
        assert!(!u.automatic);
    }
    #[test]
    fn incomplete_and_modified_installers() {
        assert!(verify(&sample(), b"ab").is_err());
        assert!(verify(&sample(), b"abd").is_err());
        assert!(verify(&sample(), b"abc").is_ok());
    }
    #[test]
    fn unsaved_changes_block_handoff() {
        let mut u = Updates {
            automatic: true,
            background: true,
            ..Default::default()
        };
        assert!(!u.apply(Ok(Task::Check(Some(sample()))), true));
        assert!(u.visible && u.job.is_none());
        let file = tempfile::NamedTempFile::new().unwrap().into_temp_path();
        let p = file.to_path_buf();
        assert!(!u.apply(Ok(Task::Ready(file)), true));
        assert!(u.job.is_none() && !p.exists());
        assert!(!u.apply(Err("offline".into()), false));
        assert!(u.job.is_none());
    }
}
