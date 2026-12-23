# SXournal 0.1.0

A Windows notebook for marking up PDFs and blank pages. All document processing is local.

## First minute

Open a PDF or use the blank sheet. Hold L and drag the left button under a sentence. Release L, right-click that line to erase it, and press Ctrl+Z to restore it. Point at the margin and press T to type a note. Press Esc, then drag the note with the middle button. The left button is still a pen.

Open **Controls** to reassign any of the five mouse buttons. Choose **Apply** to remember the assignments in `%APPDATA%\SXournal\bindings.json`. A toolbar choice changes the left button for this session. Mouse drivers may intercept the side buttons.

| Action | Default input |
| --- | --- |
| Pen | Left drag |
| Straight line | Hold L and left drag. Nearly horizontal lines snap automatically. Hold Shift to constrain to either axis. |
| Erase whole annotations | Right click or drag, or hold E and left drag |
| Move a mark or select a group | Middle drag, or hold S and left drag. Start on blank paper for a box. Shift toggles items. Delete removes the selection. |
| Insert or edit text | T at the pointer or back mouse button. Enter adds a line. Esc finishes. |
| Highlight | Forward mouse button or hold H and left drag. Select Highlight on the toolbar to change its color. |
| Pan and zoom | Space and left drag, wheel to scroll, Ctrl+wheel to zoom. Click the percentage to reset. |
| Navigate | Page Up and Page Down. + Page appends a blank sheet. |
| Undo and redo annotations | Ctrl+Z and Ctrl+Y. History covers up to 100 gestures. |
| New, open, save, save as | Ctrl+N, Ctrl+O, Ctrl+S, Ctrl+Shift+S |

## Files

Save an editable **.sxournal** notebook to keep the original PDF and the annotation objects together. The file is a ZIP with pages-v1.json and an optional original.pdf. Keep the notebook for future edits. Save regularly as there is no crash recovery.

**Export PDF** creates a flattened image of each page. Text search, links and original PDF objects are lost in that copy. Use a separate filename. Export runs synchronously and may take time on large files. PDF loading uses Windows.Data.Pdf and supports unencrypted files up to 512 MiB. Ink uses fixed width. This version focuses on mouse and keyboard.

## Development

Use Windows x64 with stable Rust (MSVC), Visual Studio C++ Build Tools and Windows SDK. Run `cargo run --locked` or pass a document with `cargo run --locked -- "path to file.pdf"`. Run `cargo test --locked` for the model, canvas interaction and PDF round-trip tests. The local build enables optimization for the application and image processing.
