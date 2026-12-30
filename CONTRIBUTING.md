# Contributing to SXournal

Use `dev` for ongoing work. Keep `main` ready to release. Published version tags identify specific releases.

## Start a change

Start with a clean working tree. For example, to work on issue 1, run the following from the repository root.

```sh
git fetch origin
git switch -c feature/1-annotation-space origin/dev
```

Commit the change and its tests together. Push the branch with `git push -u origin HEAD` and open a pull request with **dev** as the base. Link the issue, describe the user-visible behavior and list the checks you ran. Confirm the base before merging because GitHub may suggest `main`.

## Rust safety

Ask Samuel for explicit approval before introducing any unsafe code or relaxing the compiler safeguard. Wait for approval for each proposed use, including in tests, examples and build scripts. Identify the file and symbol, explain why safe alternatives are insufficient, and describe the risks, safety requirements and verification plan.

The [issue #2](https://github.com/samuelxs/SXournal/issues/2) audit found **no first-party unsafe Rust and no required exceptions**. It covered all nine Rust files under `src/` at `915bedb`, including tests and platform-specific modules. Cargo metadata listed one binary and no custom build script. The Android client contained no Rust targets.

Windows PDF handling in `src/document.rs` uses the safe Windows.Data.Pdf bindings. Linux rendering in `src/poppler.rs` runs Poppler utilities through `std::process::Command`. The audit covers SXournal's calls. Third-party crates, operating system libraries and external programs may use unsafe code internally and were outside its scope.

`Cargo.toml` sets `unsafe_code = "forbid"` for the package. Cargo applies this to application code, tests and future targets in this package. A local `#[allow(unsafe_code)]` cannot override it. Use the same lint for any new first-party Rust package.

Run `cargo check --workspace --locked --all-targets --all-features` and `cargo test --workspace --locked` on both Windows and Linux to cover code selected by platform.

## Shared Rust core

The [issue #3](https://github.com/samuelxs/SXournal/issues/3) migration introduced two Rust packages. All three workspace packages forbid unsafe code.

| Component | Responsibility |
| --- | --- |
| `crates/core` | Pages, marks, hit testing, stroke geometry, validation, history, SHA-256, linked PDF metadata and the Xournal codec. The codec converts between 96 units per inch and 72 PDF points per inch. |
| `src` | Desktop interaction and rendering, dialogs, local PDF resolution, recovery storage, ZIP archives and PDF export. Windows uses Windows.Data.Pdf and Ubuntu uses Poppler. |
| `crates/android` | A Rust executable packaged for each supported ABI. It converts Android's in-memory snapshots to and from the core model. |
| `android/src` | Java handles the system keyboard, S Pen, Canvas, PdfRenderer, file permissions and lifecycle. The live canvas keeps local marks, measured text bounds, hit testing and undo so input events never wait for a helper process. Android hashes PDFs while copying their content streams. |

Both clients now use one gzip/XML implementation for reading and writing `.xoj`, including text sizes, point conversion, colors, background references and hash metadata. The core uses `emath` for geometry, `serde` for model serialization, `flate2` and `xml-rs` for files, and `sha2` for desktop hashing. These were already in the lockfile. The core has no windowing, dialog or PDF rendering dependency.

### Android process boundary

The signed APK contains a position-independent executable named `libsxournal.so` so Android installs it in the native library directory. Java runs it with `ProcessBuilder` on a background worker for opening, saving and recovery. The helper uses standard streams and exits after one operation. This avoids handwritten JNI, additional binding frameworks and sharing memory across languages. The tradeoff is a process launch and a snapshot copy per operation.

The private version 1 protocol in `RustCore.java` and `crates/android/src/main.rs` uses big-endian numbers, length-prefixed UTF-8 strings and coordinates in PDF points. Only the Xournal file is persisted. For Android, the limits are 16 MiB of uncompressed XML, 600,000 annotation points and a 32 MiB request. Conversion finishes before the app opens an existing notebook for replacement. Run the [Android interoperability test](android/README.md#instrumented-test) after changing either endpoint.

## Test the change

Run the checks for each affected platform. For documentation changes, check links, examples and `git diff --check`.

| Platform | Checks |
| --- | --- |
| Windows | Run `cargo test --locked` and launch with `cargo run --locked`. |
| Ubuntu | Run `cargo test --release --locked` and `bash packaging/ubuntu/build.sh`. |
| Android | Follow the [Android build and emulator instructions](android/README.md). Test changes to S Pen gestures on a physical device as well. |

For annotation changes, open a PDF, draw, erase, move, undo, save and reopen the notebook. For file format changes, reopen the same files on all affected platforms.

On Windows, check PDF shutdown on a physical machine as well. Run the packaged executable with `--check-render` and the path to a PDF containing dark text on a white first page. Wait for the process and verify exit code 0. The Windows UI thread owns its COM apartment and must finish before the process exits. A valid screenshot alone cannot detect an Intel driver crash during shutdown. Also open the file normally and close the window.

## Maintain the changelog

Update [Unreleased](CHANGELOG.md#unreleased) alongside each user-visible change. Group related commits by outcome, label affected platforms and use Added, Changed, Fixed, Removed and Upgrading as appropriate. Include migration steps and compatibility limits. Keep project-only changes separate.

For a release or hotfix, review the diff since the previous tag and check the actual published assets for later additions. Move the pending entries under a heading such as `## v0.2.0 — YYYY-MM-DD` using the actual release date in UTC. Add the permanent GitHub release link, restore a fresh `## Unreleased` above it and update the comparison link to start at the new tag. Keep older sections intact.

## Update delivery

Use a stable `vMAJOR.MINOR.PATCH` tag. Match the desktop Cargo package version and Android versionName to the numeric part and increase the Android versionCode. Keep signing identities and the MSI UpgradeCode stable. Build these files before publishing the release, replacing VERSION with the numeric version.

- `SXournal-VERSION-x64.msi`
- `sxournal_VERSION-1_amd64.deb`
- `SXournal-VERSION.apk`

Start the GitHub notes with a short plain-language summary covering major changes, fixes and upgrade steps. Use bullets starting with **Windows**, **Ubuntu**, **Windows and Ubuntu** or **Android** in bold for platform-specific entries. Keep the summary within 1,000 characters. Then add a `## Full changelog` heading and the complete dated entry. The prompt uses this opening summary for each newer stable version in the most recent 100 releases.

Before publication, check that each uploaded asset has a SHA-256 digest matching the local file. The downloader trusts GitHub and the project's release permissions. Matching a GitHub digest detects corruption but does not independently authenticate a publisher. Keep release access restricted.

Run `cargo test -p sxournal --locked live_release -- --ignored --nocapture` to download and verify the three published packages without installing them. Test upgrades on disposable systems with a previous build, including decline, interrupted download, installer cancellation and preservation of settings and linked notebooks.

The public repository needs no token. For authorized private access, desktop builds accept a read-only, repository-scoped GitHub token in the process environment variable `SXOURNAL_GITHUB_TOKEN`. Do not distribute it. Android uses the public API or a signed-in browser for manual downloads. Only the direct APK build adds install permission and a private read-only update provider. Use the unmodified manifest for Play builds.

## Release from dev

1. Prepare version numbers and finalize the changelog on `dev` as described above.
2. Open a pull request from `dev` into `main`. Test the release candidate on all supported platforms. Send fixes through `dev` and repeat affected checks.
3. Merge with a merge commit to preserve the shared history. Tag the resulting `main` commit with a new version such as `v0.1.1`. Build packages from that tag.
4. Copy the complete dated section from the tag's changelog into the GitHub release notes. Publish the installers, checksums and notes on GitHub. Verify the published notes match the section. Download each package and compare its checksum with the local build.
5. Verify the update prompt's **Full release notes** link opens the exact offered tag and the prompt includes relevant changes from skipped versions.
6. Bring `main` back into `dev` using the sync procedure below.

## Hotfixes and branch sync

For an urgent production fix, branch from the latest `origin/main`, test the fix and open a pull request into `main`. If publishing a patch, use a new patch version. Leave existing tags unchanged.

After a release or hotfix, fetch both branches with `git fetch origin`. Run `git log --oneline origin/dev..origin/main` to see which commits are missing from development. If any are listed, open a pull request from `main` into `dev` and merge with a merge commit. If conflicts arise, create a temporary branch from `origin/dev`, merge `origin/main` there, resolve conflicts, retest and submit that branch to `dev`.

After merging, fetch again. Verify that `git merge-base --is-ancestor origin/main origin/dev` exits with status 0. This confirms that development includes the released fixes.
