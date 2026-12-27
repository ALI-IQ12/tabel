#!/usr/bin/env bash
# Run the Rust renderer, input handlers and the real Android solver together.
set -euo pipefail
cd "$(dirname "$0")/.."
: "${ANDROID_SERIAL:?Select your x86_64 test emulator in ANDROID_SERIAL}"
adb_target=(adb -s "$ANDROID_SERIAL")
abi=$("${adb_target[@]}" shell getprop ro.product.cpu.abi | tr -d '\r')
[[ "$abi" == x86_64 ]] || { echo "Expected an x86_64 test emulator" >&2; exit 1; }
ndk=${ANDROID_NDK_HOME:?}/toolchains/llvm/prebuilt/linux-x86_64/bin
export RUSTFLAGS="-C linker=$ndk/x86_64-linux-android29-clang -C link-arg=-Wl,-z,max-page-size=16384 -L native=$PWD/android/vendor/x86_64"
args=(--release --offline --locked --target x86_64-linux-android)
binary=$(cargo test "${args[@]}" --lib --no-run --message-format=json | python3 -c '
import sys, json
for line in sys.stdin:
    item = json.loads(line)
    if item.get("executable") and item["target"]["name"] == "jadwali":
        print(item["executable"])
')
test -x "$binary"
cargo build "${args[@]}" --example search --example review
device_dir=$("${adb_target[@]}" shell mktemp -d /data/local/tmp/jw-check.XXXXXX | tr -d '\r')
[[ "$device_dir" =~ ^/data/local/tmp/jw-check\.[a-zA-Z0-9]+$ ]]
"${adb_target[@]}" push android/vendor/x86_64/libjadwali_highs.so "$device_dir/"
"${adb_target[@]}" push "$binary" "$device_dir/checks"
"${adb_target[@]}" push target/x86_64-linux-android/release/examples/{search,review} "$device_dir/"
"${adb_target[@]}" shell "cd $device_dir && chmod 700 checks search review && mkdir target && export LD_LIBRARY_PATH=. && ./checks --test-threads=1 viewport::tests editor::tests backup::tests engine_tests::cancelled_or_invalid_file engine_tests::touch_ strategy::tests && ./search && ./review"
mkdir -p target/android-checks
"${adb_target[@]}" pull "$device_dir/target/." target/android-checks/
"${adb_target[@]}" shell "cd $device_dir && rm -f checks search review libjadwali_highs.so target/qa-*.png && rmdir target && cd .. && rmdir $device_dir"
