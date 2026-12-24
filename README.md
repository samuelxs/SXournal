# SXournal 0.1.0

A Windows, Linux and Android notebook for marking up PDFs and blank pages. All document processing is local.

For development, start from `dev` and target it with pull requests. See the [shared Rust core](CONTRIBUTING.md#shared-rust-core) for the desktop and Android architecture and the [contribution workflow](CONTRIBUTING.md) for testing, releases and hotfixes.

## Android 11 and later

Install the signed APK from the [v0.1.0 release](https://github.com/samuelxs/SXournal/releases/tag/v0.1.0). With the S Pen button pressed, drag immediately to erase or hold still until the outline appears, then drag to move. To type, long-press without the button, lift the pen and tap **Show keyboard** with a finger. See the [Android guide](android/README.md) for file support, builds and tests.

## Windows x64

Run the SXournal MSI and open SXournal from the Start menu. To build the MSI from source, see [Windows development](#windows-development). Both Windows and Ubuntu use the same Cargo project. Generated installers are local build outputs in `target/dist`.

## Ubuntu 24.04 LTS (amd64)

Install from the directory containing the package.

```sh
sudo apt install ./sxournal_0.1.0-1_amd64.deb
sxournal
```

The app also appears in the desktop application menu. To open a file, run `sxournal "/path/to/paper.pdf"`. Use `sudo apt remove sxournal` to uninstall. Settings and recovery copies live under `~/.config/sxournal` and `~/.local/state/sxournal/recovery` respectively, respecting XDG overrides. Keep a linked PDF beside its .xoj file when transferring between computers.

To build with current stable Rust, install the Ubuntu prerequisites and run these commands from the repository root.

```sh
sudo apt install build-essential pkg-config libgtk-3-dev libgl1-mesa-dri libxkbcommon-x11-0 poppler-utils desktop-file-utils
cargo test --release --locked
bash packaging/ubuntu/build.sh
```

The package is written to `target/dist`. On Ubuntu with a graphical display, run `sxournal --check-render /usr/share/doc/shared-mime-info/shared-mime-info-spec.pdf` to check a known nonblank PDF. The diagnostic reports pixel counts and closes the test window.

## Desktop workspace on dev

The compact interface is on the development branch. The published 0.1.0 installers still have the earlier layout.

- **File** contains notebook commands, PDF export and mouse controls.
- Hover over the floating **dot** or **A** and scroll to cycle colors. **Ctrl+wheel** over the dot changes stroke width. Pen and Line share a width setting, while Highlight has its own. Each tool remembers its own color. Click the dot for swatches and a width slider.
- For text, click the colored **A** for colors, size presets and **− / +**. Hover over the **A** and use **Ctrl+wheel** to resize text one point per notch. Changes preview immediately. Press Esc to finish, then Ctrl+Z to undo that edit. New notes use the last size and color chosen in this session.
- Drag the dot or **A** itself to reposition it, including in Focus mode. **Ctrl+wheel** over the page still zooms.
- Click the **page count** to add a page, zoom or reset the view.
- Click **Focus** or press **F11** to hide the toolbar. Mouse bindings and shortcuts still work. Press **F11** to bring it back.

## First minute

Open a PDF or use the blank sheet. Hold L and drag the left button under a sentence. Release L, middle-click that line to erase it, and press Ctrl+Z to restore it. Point at the margin and press T to type a note. Press Esc, then drag the note with the back button. The left button is still a pen.

Open **File → Mouse controls & shortcuts** to reassign any of the five mouse buttons. Choose **Apply** to remember the assignments. A toolbar choice changes the left button for this session. Mouse drivers may intercept the side buttons.

| Action | Default input |
| --- | --- |
| Pen | Left drag |
| Straight line | Hold Ctrl while drawing with Pen to straighten the current stroke. Release the mouse button to place it. L + left drag uses the Line tool's color. Nearly horizontal lines snap automatically. Hold Shift to constrain to either axis. |
| Erase whole annotations | Click or drag immediately with the button assigned to Erase (middle by default), or hold E and left drag. |
| Move one annotation temporarily | Hold the Erase button still on a mark for 400 ms. When the teal outline appears, drag the topmost mark and release to place it. The previous tool stays active. |
| Move a mark or select a group | Back button drag, or hold S and left drag. Start on blank paper for a box. Shift toggles items. Delete removes the selection. |
| Insert or edit text | T at the pointer or right mouse button. Enter adds a line. Esc finishes. |
| Highlight | Forward mouse button or hold H and left drag. Select Highlight and click the color dot to change its color. |
| Pan and zoom | Space and left drag, wheel to scroll, Ctrl+wheel to zoom. Click the percentage to reset. |
| Navigate | Page Up and Page Down. + Page appends a blank sheet. |
| Undo and redo annotations | Ctrl+Z and Ctrl+Y. History covers up to 100 gestures. |
| New, open, save, save as | Ctrl+N, Ctrl+O, Ctrl+S, Ctrl+Shift+S |

## Files

When annotating a PDF, Save suggests the original name and folder with the .xoj extension. The .xoj contains editable annotations, the original PDF path and its SHA-256 hash. Keep the PDF with the notebook. SXournal checks the named PDF and searches the notebook folder for a renamed copy by content. If no match is found, choose the PDF manually. A mismatch requires confirmation. Choose Yes to use the changed PDF, No to continue looking, or Cancel to leave the current notebook open. Save to remember a new link. Older attached .xoj files are no longer supported. Existing files are left untouched.

Save an editable **.sxournal** notebook to keep the original PDF and the annotation objects together. The file is a ZIP with pages-v1.json and an optional original.pdf. Keep the notebook for future edits. SXournal writes unsaved annotations to %LOCALAPPDATA%\SXournal\Recovery every 10 seconds while editing. After an interruption, reopen the same PDF or notebook at the same path. For an untitled notebook, start SXournal without a file. Choose Yes to restore, No to delete the recovery copy, or Cancel to keep it for later. Save restored edits explicitly. Recovery never overwrites the original file. The last few seconds of changes may be lost.

**Export PDF** creates a flattened image of each page. Text search, links and original PDF objects are lost in that copy. Use a separate filename. Export runs synchronously and may take time on large files. PDF loading uses Windows.Data.Pdf on Windows and Poppler on Linux and supports unencrypted files up to 512 MiB. Ink uses fixed width. This version focuses on mouse and keyboard.

## Windows development

Use Windows x64 with stable Rust (MSVC), Visual Studio C++ Build Tools and Windows SDK. Run `cargo run --locked` or pass a document with `cargo run --locked -- "path to file.pdf"`. Run `cargo test --locked` for the model, canvas interaction and PDF round-trip tests. The local build enables optimization for the application and image processing.

To build the per-user installer, extract the WiX 3.14.1 binaries to `target\wix` or pass their directory with `-Wix`. Run these commands in PowerShell from the repository root.

```powershell
cargo build --locked
.\packaging\build.ps1
```

For a release build, run `cargo build --release --locked` and then `.\packaging\build.ps1 -Profile release`.
