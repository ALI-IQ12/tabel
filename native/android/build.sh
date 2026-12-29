#!/usr/bin/env bash
set -eu
cd "$(dirname "$0")/.."
tools=${APK_TOOLS:-$ANDROID_HOME/build-tools/35.0.0}
ndk=${ANDROID_NDK_HOME:?}/toolchains/llvm/prebuilt/linux-x86_64/bin
dir=$(mktemp -d)
mkdir -p "$dir/assets/licenses" "$dir/lib"
manifest=android/AndroidManifest.xml
package_flags=()
if [[ "${JADWALI_BETA:-0}" == 1 ]]; then
 # Keep Java class paths and JNI descriptors unchanged. Only the install ID
 # and launcher name differ, so the stable installation keeps its data.
 sed -e 's/android:versionName="[^"]*"/android:versionName="2.0.1-ui.beta2"/' \
     -e 's/android:versionCode="[0-9]*"/android:versionCode="124"/' \
     -e 's/android:label="جدولي المدرسي"/android:label="جدولي التجريبي"/' \
     "$manifest" > "$dir/AndroidManifest.xml"
 manifest="$dir/AndroidManifest.xml"
 package_flags=(--rename-manifest-package iq.school.timetable.beta)
fi
cp assets/Alexandria-LICENSE.txt assets/Lucide-LICENSE.txt android/licenses/* "$dir/assets/licenses"
cp assets/Alexandria.ttf "$dir/assets/"
if [[ -n "${CP_VENDOR:-}" ]]; then
 cp "$CP_VENDOR"/assets/licenses/{OR-Tools,absl,protobuf,re2,Eigen}.txt "$dir/assets/licenses/"
 for extra in bzip2.txt OR-Tools-NOTICE.txt; do
   if [[ -f "$CP_VENDOR/assets/licenses/$extra" ]]; then
     cp "$CP_VENDOR/assets/licenses/$extra" "$dir/assets/licenses/"
   fi
 done
fi
platform=${ANDROID_JAR:-$ANDROID_HOME/platforms/android-35/android.jar}
mkdir -p "$dir/classes" "$dir/gensrc"
"$tools/aapt" package -f -m -J "$dir/gensrc" -M "$manifest" "${package_flags[@]}" -S android/res -I "$platform"
java -m jdk.compiler/com.sun.tools.javac.Main -source 8 -target 8 -bootclasspath "$platform" -d "$dir/classes" android/*.java "$dir/gensrc/iq/school/timetable/R.java"
"$tools/d8" --min-api 29 --lib "$platform" --output "$dir" "$dir/classes/iq/school/timetable/"*.class
for arch in ${ABIS:-x86_64 arm64-v8a armeabi-v7a}; do
 case $arch in
 x86_64) target=x86_64-linux-android; cc=$target;;
 arm64-v8a) target=aarch64-linux-android; cc=$target;;
 armeabi-v7a) target=armv7-linux-androideabi; cc=armv7a-linux-androideabi;;
 *) exit 2;;
 esac
 export RUSTFLAGS="-C linker=$ndk/${cc}29-clang -C link-arg=-Wl,-z,max-page-size=16384 -L native=$PWD/android/vendor/$arch"
 cpdir=android/vendor/$arch
 if [[ -n "${CP_VENDOR:-}" ]]; then cpdir="$CP_VENDOR/lib/$arch"; export RUSTFLAGS="$RUSTFLAGS -L native=$cpdir"; fi
 if [ ! -s "$cpdir/libjadwali_cpsat.so" ]; then
   echo "Build CP-SAT for $arch as described in native/README.md" >&2
   exit 1
 fi
 cargo build --offline --lib --release --locked --target "$target"
 mkdir -p "$dir/lib/$arch"
 cp "${CARGO_TARGET_DIR:-target}/$target"/release/libjadwali.so android/vendor/"$arch"/libjadwali_highs.so "$cpdir"/libjadwali_cpsat.so "$dir/lib/$arch/"
 "$ndk/llvm-readelf" --dyn-syms --wide "$dir/lib/$arch/libjadwali.so" | grep 'ANativeActivity_onCreate'
done
"$tools/aapt" package -f -M "$manifest" "${package_flags[@]}" -S android/res -A "$dir/assets" -I "${ANDROID_JAR:-$ANDROID_HOME/platforms/android-35/android.jar}" -F "$dir/raw.apk"
(cd "$dir"; zip -qr raw.apk lib classes.dex)
"$tools/zipalign" -P 16 -f 4 "$dir/raw.apk" "$dir/aligned.apk"
if [[ "${JADWALI_BETA:-0}" != 1 && -n "${JADWALI_RELEASE_SIGNER:-}" ]]; then
 for arch in x86_64 arm64-v8a armeabi-v7a; do
   test -f "$dir/lib/$arch/libjadwali.so"
 done
 "$JADWALI_RELEASE_SIGNER" "$dir/aligned.apk" "${JADWALI_OUTPUT:?Choose a new output path}"
 exit 0
fi
out=target/qa.apk
key="$HOME/.jadwali-lab/debug.jks"
if [[ "${JADWALI_BETA:-0}" == 1 ]]; then
 out="${JADWALI_OUTPUT:-target/jadwali-beta.apk}"
 key="${JADWALI_TEST_KEY:-$HOME/.jadwali-lab/jadwali-beta.jks}"
fi
if [[ ! -f "$key" ]]; then
 mkdir -p "$(dirname "$key")"
 keytool -genkeypair -keystore "$key" -storepass android -keypass android -alias androiddebugkey -keyalg RSA -keysize 2048 -dname "CN=Jadwali native local QA" -validity 3650 >/dev/null
fi
"$tools/apksigner" sign --ks "$key" --ks-pass pass:android --key-pass pass:android --v4-signing-enabled false --out "$out" "$dir/aligned.apk"
"$tools/apksigner" verify --verbose "$out"
