#!/usr/bin/env bash
# Builds Blobi-Remote.apk with the Android SDK command-line tools only (no Gradle).
set -euo pipefail
cd "$(dirname "$0")"
SDK="${ANDROID_HOME:-/c/Android-Sdk}"
BT="$SDK/build-tools/35.0.0"
JAR="$SDK/platforms/android-34/android.jar"
OUT=build
mkdir -p "$OUT/classes" "$OUT/gen"

"$BT/aapt2.exe" compile --dir res -o "$OUT/res.zip"
"$BT/aapt2.exe" link -I "$JAR" --manifest AndroidManifest.xml --min-sdk-version 24 --target-sdk-version 34 \
  --version-code 1 --version-name 1.2.0 --java "$OUT/gen" -o "$OUT/base.apk" "$OUT/res.zip"
javac --release 8 -nowarn -cp "$JAR" -d "$OUT/classes" $(find src "$OUT/gen" -name '*.java')
"$BT/d8.bat" --lib "$JAR" --min-api 24 --output "$OUT" $(find "$OUT/classes" -name '*.class')
python -I -c "
import zipfile
z = zipfile.ZipFile('$OUT/base.apk', 'a')
z.write('$OUT/classes.dex', 'classes.dex')
z.close()
"
"$BT/zipalign.exe" -f -p 4 "$OUT/base.apk" "$OUT/aligned.apk"
KS=blobi-debug.keystore
[ -f "$KS" ] || keytool -genkeypair -keystore "$KS" -storepass android -keypass android -alias blobi \
  -keyalg RSA -keysize 2048 -validity 10000 -dname "CN=Blobi Remote, O=Devezio" >/dev/null 2>&1
"$BT/apksigner.bat" sign --ks "$KS" --ks-pass pass:android --key-pass pass:android --out Blobi-Remote.apk "$OUT/aligned.apk"
"$BT/apksigner.bat" verify --verbose Blobi-Remote.apk | head -3
ls -l Blobi-Remote.apk
