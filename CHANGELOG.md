# Changelog

Each dated section describes a published version. [Compare development with v0.1.0](https://github.com/samuelxs/SXournal/compare/v0.1.0...dev).

## Unreleased

### Added

- **Windows, Ubuntu and direct Android APKs** — Review changes since your installed version, update once, enable automatic updates or decide later. Use **File → Updates** on desktop or **More → Updates** on Android. Automatic installation is off by default. The updater verifies GitHub's package size and SHA-256 and defers installation while you have unsaved annotations.

- **Windows and Ubuntu** — Move a single annotation without switching tools. Hold your configured eraser button still on the mark for 400 ms, then drag when the teal outline appears. Release to resume the previous tool. A click or immediate drag still erases.
- **Windows and Ubuntu** — Hold **Ctrl** while drawing with Pen to straighten the stroke. Release the mouse button to place the line. Hold **Shift** to constrain it to an axis.
- **All platforms** — Set font size and color for new notes or edit existing text. Each drawing tool remembers its color. Pen and Line share a width, and Highlight has its own.
- **Windows and Ubuntu** — Click the floating dot or **A** for colors and sizing. Scroll over it to cycle colors, or hold **Ctrl** and scroll to change stroke width or font size. The current size appears briefly beside the control. Drag the control to reposition it. **Ctrl+wheel** over the page still zooms.
- **Android** — Drag the floating color dot to move it or tap it for swatches. In the text editor, use **A−**, **A+** or a preset to resize a note. **Done** applies the changes and **Cancel** discards them.
- **Windows** — The MSI registers SXournal in **Open with** and **Default apps** for PDFs and `.xoj` notebooks without overriding existing choices. Ubuntu already offered both file types.
- **Android** — Open `.xoj` files from compatible file managers alongside PDFs. New notebooks use the Xournal file type. If a provider hides the file type and extension, use **More → Open PDF or .xoj**.

### Changed

- **Windows and Ubuntu** — The compact toolbar leaves more room for annotations. Find file commands, PDF export and mouse settings under **File**. Click the page count for page and zoom controls. **F11** toggles Focus mode while keeping shortcuts, mouse bindings and floating controls available.
- **Android** — The compact layout replaces the three-row toolbar. **More → Focus mode** hides the top row while keeping all six tools and S Pen gestures available. Use **More → Show toolbar** to restore it. A dot beside Save or More signals unsaved edits.
- **All platforms** — Desktop and Android now use the same Rust code to read and write Xournal files, including font sizes, colors, coordinates and PDF references. Android runs the conversion in a background helper for open, save and recovery.

### Fixed

- **Windows** — Closing SXournal after viewing a PDF could crash on systems with Intel Arc graphics. SXournal now finishes the Windows UI thread before process exit and keeps PDF bitmaps aligned with annotations when Windows scales the display.

### Upgrading

- Install the first version containing the updater manually. v0.1.0 cannot check for updates. Future updates may still need system approval. Store-managed installations use the store's update controls.

- Keep the original PDF with its linked `.xoj`. No notebook conversion is required. Use `.xoj` to move annotations between desktop and Android. Desktop `.sxournal` archives remain desktop-only.
- Install the updated Windows MSI to register the file types. On Android, save any recovery draft before uninstalling, since uninstalling deletes private app data.
- Android accepts up to 16 MiB of uncompressed notebook XML and 600,000 annotation points, with a 32 MiB limit per conversion request. Conversion completes before the app opens an existing notebook for replacement.

### Project and development

- Made the repository public, adopted the MIT license and added an illustrated quick start, platform downloads and development instructions. The Windows installer includes the license.
- Established `dev` for ongoing changes and documented release promotion, hotfixes and branch synchronization. Added this changelog and the release-note procedure.
- Audited first-party Rust and found no unsafe code. All three workspace packages now forbid unsafe Rust. Any exception requires Samuel’s prior approval.
- Split the Rust workspace into the desktop app, shared notebook core and Android helper. Added shared codec and model tests and expanded Android emulator tests. Building the Android app now requires Rust targets and the Android NDK for ARM64 and x86-64.

## v0.1.0 — 2026-12-23

[Download v0.1.0](https://github.com/samuelxs/SXournal/releases/tag/v0.1.0)

### Initial desktop release

- **Windows x64 and Ubuntu 24.04 amd64** — Annotate PDFs or blank pages with freehand ink, lines, highlights and typed notes. Assign tools to mouse buttons or use temporary keyboard shortcuts to erase, select, move and draw. Undo and redo edits.
- Save editable notebooks, export annotated PDFs and recover unsaved work from periodic local snapshots. Linked `.xoj` files identify the original PDF by SHA-256. SXournal can find renamed copies nearby and asks before using a different PDF.
- Install with the per-user Windows MSI or Ubuntu Debian package. Ubuntu includes desktop menu and file manager integration.

### Android added on 2026-12-24

The signed APK joined the existing release after the desktop tag. Its [Android source](https://github.com/samuelxs/SXournal/tree/e5b913791714f10d03e7e28963308d36b673cac3/android) is newer than that tag.

- **Android 11 and later** — Annotate PDFs and blank pages, save linked `.xoj` files, export flattened PDFs and recover local drafts. Use pinch gestures to zoom and two fingers to pan.
- **S Pen** — Press the side button and drag to erase, or hold still with the button pressed and drag to move a mark. Long-press without the button to add text, then tap **Show keyboard** with a finger to use the system keyboard.
