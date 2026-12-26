#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
sdk="${ANDROID_HOME:?Set ANDROID_HOME to the Android SDK}"
export PATH="$HOME/.cargo/bin:$PATH"
ndk="${ANDROID_NDK_HOME:-$sdk/ndk/28.2.13676358}"
if [[ ! -f "$ndk/source.properties" && -z "${ANDROID_NDK_HOME:-}" ]]; then
    ndk="$sdk/android-ndk-r28c"
fi
bin="$ndk/toolchains/llvm/prebuilt/linux-x86_64/bin"
[[ -x "$bin/llvm-strip" ]] || { echo "Set ANDROID_NDK_HOME to an installed Linux NDK (r28 or later)" >&2; exit 1; }
tools="$sdk/build-tools/35.0.0"
platform="$sdk/platforms/android-35/android.jar"
stage=$(mktemp -d)
trap 'rm -rf -- "$stage"' EXIT
out="$(pwd)/../target/dist"
mkdir -p "$out" "$stage/classes" "$stage/dex" "$stage/gen"
"$tools/aapt2" compile --dir res -o "$stage/res.zip"
# Only direct APKs may request installation. The Play manifest stays store-managed.
sed '/<uses-sdk/a\    <uses-permission android:name="android.permission.INTERNET"/>\n    <uses-permission android:name="android.permission.REQUEST_INSTALL_PACKAGES"/>
/<application /a\        <provider android:name=".UpdateProvider" android:authorities="io.github.samuelxs.sxournal.update" android:exported="false" android:grantUriPermissions="true"/>
' AndroidManifest.xml > "$stage/AndroidManifest.xml"
"$tools/aapt2" link --manifest "$stage/AndroidManifest.xml" -I "$platform" --java "$stage/gen" -o "$stage/app.apk" "$stage/res.zip"
# Android installs signed native artifacts under nativeLibraryDir. This one is
# a standalone PIE using stdin/stdout, not a dynamically loaded JNI library.
build_core() {
    local target="$1" abi="$2"
    local linker="$bin/${target}30-clang"
    local dest="$stage/lib/$abi"
    mkdir -p "$dest"
    local key="CARGO_TARGET_${target^^}_LINKER"
    env "${key//-/_}=$linker" cargo build --locked --release --target "$target" \
        --target-dir "$rust_target" -p sxournal-android
    "$bin/llvm-strip" -o "$dest/libsxournal.so" "$rust_target/$target/release/sxournal-android"
}
rust_target="${CARGO_TARGET_DIR:-$(pwd)/../target}"
build_core aarch64-linux-android arm64-v8a
build_core x86_64-linux-android x86_64
(cd "$stage" && zip -q app.apk lib/*/libsxournal.so)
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
version=$(sed -n 's/.*android:versionName="\([^"]*\)".*/\1/p' AndroidManifest.xml)
apk="$out/SXournal-${version:?Missing versionName}.apk"
"$tools/apksigner" sign --ks "$key" --ks-pass "file:$pass" --v4-signing-enabled false --out "$apk" "$stage/aligned.apk"
"$tools/apksigner" verify --verbose "$apk"
sha256sum "$apk"
