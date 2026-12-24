#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
sdk="${ANDROID_HOME:?Set ANDROID_HOME to the Android SDK}"
tools="$sdk/build-tools/35.0.0"
platform="$sdk/platforms/android-35/android.jar"
stage=$(mktemp -d)
trap 'rm -rf -- "$stage"' EXIT
out="$(pwd)/../target/dist"
mkdir -p "$out" "$stage/classes" "$stage/dex" "$stage/gen"
"$tools/aapt2" compile --dir res -o "$stage/res.zip"
"$tools/aapt2" link --manifest AndroidManifest.xml -I "$platform" --java "$stage/gen" -o "$stage/app.apk" "$stage/res.zip"
javac --release 8 -encoding UTF-8 -cp "$platform" -d "$stage/classes" $(find src "$stage/gen" -name '*.java')
jar cf "$stage/code.jar" -C "$stage/classes" .
"$tools/d8" --release --min-api 30 --lib "$platform" --output "$stage/dex" "$stage/code.jar"
(cd "$stage/dex" && zip -q -0 ../app.apk classes.dex)
"$tools/zipalign" -f 4 "$stage/app.apk" "$stage/aligned.apk"
key="$HOME/.android/sxournal-preview.p12"
pass="$HOME/.android/sxournal-preview.pass"
if [[ ! -f "$key" ]]; then
  (umask 077
   mkdir -p "$HOME/.android"
   openssl rand -hex 32 > "$pass"
   keytool -genkeypair -alias sxournal -keystore "$key" -storepass:file "$pass" -keyalg RSA -keysize 3072 -validity 10000 -dname "CN=SXournal Android Preview")
fi
apk="$out/SXournal-0.1.0.apk"
"$tools/apksigner" sign --ks "$key" --ks-pass "file:$pass" --v4-signing-enabled false --out "$apk" "$stage/aligned.apk"
"$tools/apksigner" verify --verbose "$apk"
sha256sum "$apk"
