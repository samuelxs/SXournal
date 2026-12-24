#!/usr/bin/env bash
# Run only on a dedicated clean emulator without user notebooks.
set -euo pipefail
cd "$(dirname "$0")"
sdk="${ANDROID_HOME:?}"
tools="$sdk/build-tools/35.0.0"
platform="$sdk/platforms/android-35/android.jar"
stage=$(mktemp -d)
trap 'rm -rf -- "$stage"' EXIT
export PATH="$HOME/.cargo/bin:$PATH"
mkdir -p "$stage/classes" "$stage/dex" "$stage/assets"
interop=(cargo run --quiet --locked -p sxournal-core --example interop --)
"${interop[@]}" write "$stage/assets/desktop.xoj"
"$tools/aapt2" link --manifest test/AndroidManifest.xml -A "$stage/assets" -I "$platform" -o "$stage/test.apk"
javac --release 8 -encoding UTF-8 -cp "$platform" -d "$stage/classes" $(find src test -name '*.java')
"$tools/d8" --min-api 30 --lib "$platform" --classpath "$stage/classes" --output "$stage/dex" "$stage/classes/io/github/samuelxs/sxournal/PenTests.class"
(cd "$stage/dex" && zip -q -0 ../test.apk classes.dex)
"$tools/apksigner" sign --ks "$HOME/.android/sxournal-preview.p12" --ks-pass "file:$HOME/.android/sxournal-preview.pass" "$stage/test.apk"
adb -e install -r "$stage/test.apk"
adb -e shell am instrument -w io.github.samuelxs.sxournal.test/io.github.samuelxs.sxournal.PenTests | tee "$stage/report"
grep -q 'result=PASS' "$stage/report"
sed -n 's/^INSTRUMENTATION_RESULT: edited=//p' "$stage/report" | tr -d '\r' | base64 -d > "$stage/returned.xoj"
"${interop[@]}" verify "$stage/returned.xoj"
