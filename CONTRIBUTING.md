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

Windows PDF handling in `src/document.rs` calls safe APIs from the `windows` crate. Linux rendering in `src/poppler.rs` runs Poppler utilities through `std::process::Command`. The audit covers SXournal's calls. Third-party crates, operating system libraries and external programs may use unsafe code internally and were outside its scope.

`Cargo.toml` sets `unsafe_code = "forbid"` for the package. Cargo applies this to application code, tests and future targets in this package. A local `#[allow(unsafe_code)]` cannot override it. Use the same lint for any new first-party Rust package.

Run `cargo check --locked --all-targets --all-features` and `cargo test --locked --all-targets --all-features` on both Windows and Linux to cover code selected by platform.

## Test the change

Run the checks for each affected platform. For documentation changes, check links, examples and `git diff --check`.

| Platform | Checks |
| --- | --- |
| Windows | Run `cargo test --locked` and launch with `cargo run --locked`. |
| Ubuntu | Run `cargo test --release --locked` and `bash packaging/ubuntu/build.sh`. |
| Android | Follow the [Android build and emulator instructions](android/README.md). Test changes to S Pen gestures on a physical device as well. |

For annotation changes, open a PDF, draw, erase, move, undo, save and reopen the notebook. For file format changes, reopen the same files on all affected platforms.

## Release from dev

1. Prepare version numbers and release notes on `dev`. Review the changes since the last tag.
2. Open a pull request from `dev` into `main`. Test the release candidate on all supported platforms. Send fixes through `dev` and repeat affected checks.
3. Merge with a merge commit to preserve the shared history. Tag the resulting `main` commit with a new version such as `v0.1.1`. Build packages from that tag.
4. Publish the installers, checksums and notes on GitHub. Download each package and compare its checksum with the local build.
5. Bring `main` back into `dev` using the sync procedure below.

## Hotfixes and branch sync

For an urgent production fix, branch from the latest `origin/main`, test the fix and open a pull request into `main`. If publishing a patch, use a new patch version. Leave existing tags unchanged.

After a release or hotfix, fetch both branches with `git fetch origin`. Run `git log --oneline origin/dev..origin/main` to see which commits are missing from development. If any are listed, open a pull request from `main` into `dev` and merge with a merge commit. If conflicts arise, create a temporary branch from `origin/dev`, merge `origin/main` there, resolve conflicts, retest and submit that branch to `dev`.

After merging, fetch again. Verify that `git merge-base --is-ancestor origin/main origin/dev` exits with status 0. This confirms that development includes the released fixes.
