# SXournal Android

The development APK targets Android 15 (API 35) and requires Android 11 or later on ARM64 or x86-64. The Galaxy S25 uses ARM64. The published 0.1.0 APK predates the [shared Rust core](../CONTRIBUTING.md#shared-rust-core).

## Quick start

On `dev`, **More** contains file commands, **Add page**, help and **Focus mode**. Focus hides the top row while keeping all six annotation tools and S Pen gestures available. Tap **More → Show toolbar** to restore page navigation, color, undo, redo and save. The dot beside Save or More indicates unsaved edits. The published 0.1.0 APK uses the previous three-row layout.

- **Pen** draws. Select **Line** for straight underlines and **Mark** for highlighting. Tap the floating color dot to change the tool's color, or drag the dot out of the way. Each tool remembers its own color. Pen and Line share a width setting.
- **Text formatting** appears when adding or editing a note. Tap **A−** or **A+** to resize, or tap the point size to pick a preset. Choose a swatch for text color. Tap **Done** to apply or **Cancel** to discard. Tap **Show keyboard** with your finger to open the system keyboard. Hold that button to open the Android input method picker.
- **With the side button pressed**, tap or drag immediately to erase. To move one annotation, hold the tip still on it until the teal outline appears, then drag without lifting. Lift to place it and resume the previous tool. The **Erase** button erases for one gesture.
- **Hold the tip still** at the desired insertion point, then lift the pen to open the editor. Tap **Show keyboard** with your finger. A hold on an existing note edits it. Tap **Done** to return to ink. The **Text** button opens the keyboard directly near the last stroke. SXournal disables automatic Android handwriting on this field where the OS supports it. The keyboard app and Samsung system settings may also affect input.
- Select **Move** to drag an annotation. Pinch and pan with two fingers. Tap the page count to fit the sheet. Undo and redo history is for the active page and resets on navigation.
- **Open** accepts an unencrypted PDF or an SXournal-compatible linked .xoj. When asked, select its original PDF. Android grants access to the individual file you select. The client remembers previously granted PDFs by hash. A different hash requires confirmation.
- **Save** uses the system file creator to write an editable .xoj. It can create a numbered copy if a name is already in use. Keep the source PDF. **More → Export flattened PDF** creates a copy for sharing. Desktop .sxournal archives are not supported.
- The app saves one local recovery draft for completed edits every ten seconds and when backgrounded. An open text dialog is not saved until Done. Save before uninstalling, since uninstall removes private data.

## Build

From the repository root on x86-64 Linux or WSL, install stable Rust with rustup, JDK 17, zip, OpenSSL, and Android SDK Platform 35, Build Tools 35.0.0 and platform-tools. Set ANDROID_HOME and add platform-tools to PATH. Use NDK r28c or set ANDROID_NDK_HOME to an equivalent NDK installation.

    rustup target add aarch64-linux-android x86_64-linux-android
    "$ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager" "ndk;28.2.13676358"
    export CARGO_TARGET_DIR="$HOME/.cache/sxournal/android"
    bash android/build.sh

The signed development APK is generated at `target/dist/SXournal-dev-core.apk`. Keep using the original signing key to update preview installations. The first build creates a private preview key and password file in the build user's ~/.android folder. Protect and retain both files for signing updates. Do not commit them. Increment versionCode before distributing a subsequent release.

## Instrumented test

Use only a dedicated, empty x86-64 emulator with an on-screen keyboard.

    adb -e install -r target/dist/SXournal-dev-core.apk
    bash android/test.sh

The script generates a synthetic notebook with the host Rust codec, sends it to Android as a test asset, edits it through the packaged helper and checks the returned file on the host. The test uses no personal notebooks.

The separate instrumentation package checks pen gestures, keyboard visibility, text and Xournal I/O, PDF export, rendering and linked file hashing. The Android 15 x86_64 emulator used 1080 × 2340 at 420 dpi. Synthetic stylus input cannot validate Samsung firmware or its physical S Pen.
