<img align="right" src="packaging/ubuntu/sxournal.svg" width="76" alt="SXournal icon">

# SXournal

**Annotate PDFs without losing your place.** Draw an underline, erase a slip, type a question in the margin, then keep drawing. Your mouse buttons or S Pen let you switch tasks right where you’re working.

[Download v0.1.0](https://github.com/samuelxs/SXournal/releases/tag/v0.1.0) · [Changelog](CHANGELOG.md) · [Quick start](#try-it-in-a-minute) · [Android guide](android/README.md) · [MIT license](LICENSE)

![Illustrated example of a PDF with a yellow highlight, red underline, green check mark and blue margin note](docs/annotation.svg)

## Get SXournal

| Platform | Download | Install |
| --- | --- | --- |
| Windows x64 | [Windows installer](https://github.com/samuelxs/SXournal/releases/download/v0.1.0/SXournal-0.1.0-x64.msi) | Run the MSI, then open SXournal from Start. This release is unsigned. |
| Ubuntu 24.04 LTS amd64 | [Ubuntu package](https://github.com/samuelxs/SXournal/releases/download/v0.1.0/sxournal_0.1.0-1_amd64.deb) | In the download folder, run `sudo apt install ./sxournal_0.1.0-1_amd64.deb`. |
| Android 11+ | [Android APK](https://github.com/samuelxs/SXournal/releases/download/v0.1.0/SXournal-0.1.0.apk) | Open the APK on your device. See the [S Pen gestures](android/README.md#quick-start). |

These are direct GitHub downloads. The [release notes](https://github.com/samuelxs/SXournal/releases/tag/v0.1.0) include SHA-256 checksums.

### Open files from your file manager

Right-click a PDF or an `.xoj` notebook and choose **Open with → SXournal**. Ubuntu supports this in v0.1.0. On Windows, install the updated development MSI. Your existing defaults stay in place unless you choose SXournal as the default.

On Android, tap a PDF and choose SXournal. The development build also accepts Xournal files. If a file manager hides the file type and filename, use **More → Open PDF or .xoj** inside SXournal.

### Updates in development builds

Open **File → Updates** on Windows or Ubuntu, or **More → Updates → Check now** in the direct Android APK. The v0.1.0 installers predate this feature.

SXournal checks GitHub at startup, normally once a day. It shows your installed version, the latest stable version, highlights from intervening releases and a link to the full release notes. No notes or PDF contents are sent.

- **Update once** starts this update and leaves your preference unchanged.
- **Enable automatic updates** includes the offered version. Future startup checks can download, verify and start the installer automatically. Turn this off in the same Updates menu.
- **Later** dismisses the offer. Use the Updates menu to check again at any time.

Save your work first. SXournal checks the package size and SHA-256 against GitHub before handing it to the system installer. Windows closes SXournal for the MSI. Ubuntu asks for authorization through PolicyKit. Android can ask for permission to install apps from this source and for confirmation. After granting permission, check again. Reopen SXournal after installation.

If a check or download fails, retry later or use [GitHub Releases](https://github.com/samuelxs/SXournal/releases). Store builds use their store's update mechanism.

## Try it in a minute

**With a mouse**, open a paper and hold **L** while dragging under a sentence. Middle-click the line to erase it, then press **Ctrl+Z** to bring it back. Right-click in the margin, type a note and press **Esc**. Your left button is still a pen.

**With an S Pen**, hold the side button and tap to erase. To move a note, hold the button and rest the tip on the note until a teal outline appears. Drag and lift to place it. To type, long-press without the button, lift the pen and tap **Show keyboard** with a finger.

### Desktop controls

Change any of the five mouse assignments in **Controls**. The keyboard alternatives also work with a two-button mouse.

| Action | Default mouse button | Keyboard alternative |
| --- | --- | --- |
| Draw | Left drag | Hold **L** and drag for a straight line |
| Type | Right click | **T** at the pointer, **Esc** to finish |
| Erase a whole mark | Middle click or drag | **E** + left drag |
| Select or move | Back button | **S** + left drag |
| Highlight | Forward button | **H** + left drag |

Drag from blank paper with Select to move a group. **Shift** toggles individual marks and **Delete** removes the selection. Hold **Space** to pan, use **Ctrl+wheel** to zoom and press **Page Up / Page Down** to turn pages.

## Keep your notes editable

Start with a PDF or a blank notebook. SXournal processes documents locally and keeps recovery copies of unsaved work. You can use it offline without an account.

| Goal | What to save |
| --- | --- |
| Continue on another device | Save a linked **.xoj** and transfer it with the original PDF. SXournal checks the PDF by content. Desktop can find a renamed copy in the same folder. Android may ask you to select the PDF. |
| Keep everything in one desktop file | Save a **.sxournal** notebook. It includes the original PDF and editable annotations. Android uses linked .xoj files. |
| Share a finished copy | **Export PDF** to a new filename. The pages are flattened into images, so keep the editable notebook for later changes. |

Use unencrypted PDFs. SXournal supports its own subset of Xournal files. Older notebooks with attached PDF backgrounds are unsupported.

## Desktop workspace on dev

The compact interface is on the development branch. The published 0.1.0 installers still have the earlier layout.

- **File** contains notebook commands, PDF export and mouse controls.
- Hover over the floating **dot** or **A** and scroll to cycle colors. **Ctrl+wheel** over the dot changes stroke width. Pen and Line share a width setting, while Highlight has its own. Each tool remembers its own color. Click the dot for swatches and a width slider.
- For text, click the colored **A** for colors, size presets and **− / +**. Hover over the **A** and use **Ctrl+wheel** to resize text one point per notch. Changes preview immediately. Press Esc to finish, then Ctrl+Z to undo that edit. New notes use the last size and color chosen in this session.
- Drag the dot or **A** itself to reposition it, including in Focus mode. **Ctrl+wheel** over the page still zooms.
- Click the **page count** to add a page, zoom or reset the view.
- Click **Focus** or press **F11** to hide the toolbar. Mouse bindings and shortcuts still work. Press **F11** to bring it back.

- Hold the configured **Erase** button still on a mark for 400 ms. When the teal outline appears, drag to move the mark. Release to return to your previous tool.
- Hold **Ctrl** while drawing with Pen to make a straight line. Release the mouse button to place it. Hold Shift to constrain it to either axis.

See the [shared Rust core](CONTRIBUTING.md#shared-rust-core) for how the desktop and Android apps share notebook logic.

## Build and contribute

[Report a problem or suggest a feature](https://github.com/samuelxs/SXournal/issues). Include your platform, app version and steps to reproduce. Use a sample notebook if the original contains private information.

<details>
<summary>Desktop build and installation details</summary>

### Ubuntu

The app also appears in the desktop application menu. To open a file, run `sxournal "/path/to/paper.pdf"`. Use `sudo apt remove sxournal` to uninstall. Settings and recovery copies live under `~/.config/sxournal` and `~/.local/state/sxournal/recovery` respectively, respecting XDG overrides. Keep a linked PDF beside its .xoj file when transferring between computers.

To build with current stable Rust, install the Ubuntu prerequisites and run these commands from the repository root.

```sh
sudo apt install build-essential pkg-config libgtk-3-dev libgl1-mesa-dri libxkbcommon-x11-0 poppler-utils desktop-file-utils curl ca-certificates pkexec
cargo test --release --locked
bash packaging/ubuntu/build.sh
```

The package is written to `target/dist`. On Ubuntu with a graphical display, run `sxournal --check-render /usr/share/doc/shared-mime-info/shared-mime-info-spec.pdf` to check a known nonblank PDF. The diagnostic reports pixel counts and closes the test window.

### Windows

Use Windows x64 with stable Rust (MSVC), Visual Studio C++ Build Tools and Windows SDK. Run `cargo run --locked` or pass a document with `cargo run --locked -- "path to file.pdf"`. Run `cargo test --locked` for the model, canvas interaction and PDF round-trip tests. The local build enables optimization for the application and image processing.

To build the per-user installer, extract the WiX 3.14.1 binaries to `target\wix` or pass their directory with `-Wix`. Run these commands in PowerShell from the repository root.

```powershell
cargo build --locked
.\packaging\build.ps1
```

For a release build, run `cargo build --release --locked` and then `.\packaging\build.ps1 -Profile release`.

</details>

See the [Android build instructions](android/README.md#build) for the phone client and emulator tests.

## License

SXournal is released under the [MIT License](LICENSE). Third-party components retain their own licenses.
