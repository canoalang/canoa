#!/usr/bin/env bash
# Lab L9: the runtime of Canoa for Kotlin on a JVM and on an Android emulator, over the tables of NUM5, NUM6 and STR3.
#   labs/android-text/run.sh
# Needs: kotlinc and kotlin-stdlib (KOTLINC_LIB, the `lib` folder of kotlinc; default target/ci/kotlin/kotlinc/lib), a JDK on PATH,
# node, and the Android SDK (ANDROID_HOME, default ~/Android/Sdk) with the build tools, a platform and an emulator image.
# AVD names the virtual device (default Medium_Phone): the lab starts it read-only and headless, and stops it at the end.
# When ANDROID_SERIAL names a device that is already running, the lab uses it and stops nothing.
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$lab/../.." && pwd)
out=$lab/target
: "${ANDROID_HOME:=$HOME/Android/Sdk}"
: "${KOTLINC_LIB:=$root/target/ci/kotlin/kotlinc/lib}"
: "${AVD:=Medium_Phone}"
build_tools=$(ls -d "$ANDROID_HOME"/build-tools/* | sort -V | tail -1)
android_jar=$(ls -d "$ANDROID_HOME"/platforms/android-36/android.jar)
adb=$ANDROID_HOME/platform-tools/adb
stdlib=$KOTLINC_LIB/kotlin-stdlib.jar
runtime=$root/crates/canoa_emit_kotlin/runtime/cn_rt.kt
min_api=34

mkdir -p "$out/cases" "$out/jvm" "$out/android"
echo "== cases"; node "$lab/cases.mjs" "$out/cases"

echo "== build"
# The runtime for each value of `targets.kotlin.platform`: `project_files` writes `CN_ANDROID` true for `android` (kotlin.md 12.1, rule 4).
for platform in jvm android; do
  android=false; [ $platform = android ] && android=true
  { echo "package canoa"; sed "s/^const val CN_ANDROID: Boolean = false\$/const val CN_ANDROID: Boolean = $android/" "$runtime"; } > "$out/cn_rt_$platform.kt"
  grep -q "^const val CN_ANDROID: Boolean = $android\$" "$out/cn_rt_$platform.kt"
  "$KOTLINC_LIB/../bin/kotlinc" -language-version 2.2 -api-version 2.2 -jvm-target 21 -nowarn -d "$out/probe-$platform.jar" "$lab/src/Probe.kt" "$out/cn_rt_$platform.kt"
  "$build_tools/d8" --release --min-api $min_api --lib "$android_jar" --output "$out/probe-$platform-dex.jar" "$out/probe-$platform.jar" "$stdlib"
done

# Each device runs the runtime of its own platform; `floats-other` runs the runtime of the other platform.
probe_jvm() { local platform=$1; shift; java -cp "$out/probe-$platform.jar:$stdlib" labprobe.ProbeKt "$@"; }
{
  echo "== jvm"
  probe_jvm jvm info
  probe_jvm android info
  probe_jvm jvm tables "$out/cases/tables.txt" "$out/jvm/tables.out"
  probe_jvm jvm floats "$out/cases/floats.txt" "$out/jvm/floats.out"
  probe_jvm android floats "$out/cases/floats.txt" "$out/jvm/floats-other.out"
} 2>&1 | tee "$out/jvm/log.txt"

started=
cleanup() { if [ -n "$started" ]; then "$adb" -s "$serial" emu kill >/dev/null 2>&1 || true; wait "$started" 2>/dev/null || true; fi; }
trap cleanup EXIT
if [ -n "${ANDROID_SERIAL:-}" ]; then
  serial=$ANDROID_SERIAL
else
  serial=emulator-5590
  "$ANDROID_HOME/emulator/emulator" -avd "$AVD" -port 5590 -read-only -no-window -no-audio -no-snapshot-save -no-boot-anim \
    -gpu swiftshader_indirect > "$out/emulator.log" 2>&1 &
  started=$!
fi
adb() { "$adb" -s "$serial" "$@"; }
echo "== waiting for $serial"
adb wait-for-device
for _ in $(seq 300); do [ "$(adb shell getprop sys.boot_completed | tr -d '\r')" = 1 ] && break; sleep 2; done
[ "$(adb shell getprop sys.boot_completed | tr -d '\r')" = 1 ] || { echo "the device does not boot" >&2; exit 1; }

dir=/data/local/tmp/l9
probe_android() { local platform=$1; shift; adb shell "CLASSPATH=$dir/probe-$platform-dex.jar app_process /system/bin labprobe.ProbeKt $*" | tr -d '\r'; }
{
  echo "== android"
  adb shell "getprop ro.build.version.release; getprop ro.build.version.sdk; getprop ro.build.version.sdk_full; getprop ro.product.cpu.abi; getprop ro.build.fingerprint" | tr -d '\r'
  adb shell "mkdir -p $dir"
  adb push "$out/probe-android-dex.jar" "$out/probe-jvm-dex.jar" "$out/cases/tables.txt" "$out/cases/floats.txt" "$dir/" > /dev/null
  probe_android android info
  probe_android jvm info
  probe_android android tables $dir/tables.txt $dir/tables.out
  probe_android android floats $dir/floats.txt $dir/floats.out
  probe_android jvm floats $dir/floats.txt $dir/floats-other.out
  for f in tables.out floats.out floats-other.out; do adb pull "$dir/$f" "$out/android/$f" > /dev/null; done
  adb shell "rm -r $dir"
} 2>&1 | tee "$out/android/log.txt"

echo "== compare"
node "$lab/compare.mjs" "$out/cases" "$out/jvm" "$out/android" | tee "$out/compare.txt"
