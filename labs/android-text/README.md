# L9: text on Android

Question (ROAD, lab L9; NUM5, NUM6, STR3): does the Kotlin runtime of Canoa (`crates/canoa_emit_kotlin/runtime/cn_rt.kt`) give on Android
the tables that it gives on a JVM: the text of 1,000,000 `float` values, `int.parse`, `float.parse`, `toFixed` and the functions of STR3?

Status: run once, on **Android 17, API level 37.1**. The floor of 0.1 is `minSdk` 34 (TGT5), and **no emulator image of API 34 is installed on
this machine** (the only image is `system-images/android-37.1/google_apis_playstore_ps16k`). The task did not allow installing one, so the question for the floor is **open**:
see "What this does not show".

## What is in this folder

| Path | What it is |
| --- | --- |
| `cases.mjs` | Writes the tables: 10,462 cases for NUM5, NUM6 and STR3, and 1,000,000 floats (bits), each with the result that the spec or Node gives where the lab has one. Deterministic. |
| `src/Probe.kt` | The program. It calls the real runtime functions (`cnAppendFloat`, `cnParseInt`, `cnParseFloat`, `cnToFixed`, `cnStr*`, `cnJoin`, `uppercase`, `lowercase`, `contains`, `startsWith`, `endsWith`: the functions that the Kotlin emitter prints) and writes one ASCII line for each case. |
| `compare.mjs` | Compares the output of Android with the output of the JVM line by line (the gate), and the JVM with the oracle (information). |
| `run.sh` | One command: builds, runs the JVM, starts the emulator, runs Android, stops the emulator, compares. |
| `results/` | `compare.txt`, the logs of the two runs, and the SHA-256 of every input and output. |

The runtime file is not copied: `run.sh` prepends `package canoa` to the file of `crates/canoa_emit_kotlin/runtime/cn_rt.kt` (as `project_files` does) and compiles it with the probe.
It does not use `cn_rt_async.kt` (no table needs `async`). The `canoa` compiler is not used by this lab.

## Run it

```sh
labs/android-text/run.sh
```

Needs a JDK and `node` on `PATH`, `kotlinc` (`KOTLINC_LIB`, default `target/ci/kotlin/kotlinc/lib`), and the Android SDK (`ANDROID_HOME`, default `~/Android/Sdk`) with build tools,
`platforms/android-36`, the emulator and an image for the AVD `AVD` (default `Medium_Phone`).
The script starts the AVD with `-read-only -no-window -no-audio -no-snapshot-save -no-boot-anim -gpu swiftshader_indirect` on port 5590, and stops it at the end
(`adb emu kill`). A device that is already running can be used with `ANDROID_SERIAL=<serial>`; then the script stops nothing. The AVD is not changed (`-read-only`).
Everything it writes is in `labs/android-text/target/`. A full run takes about 4 minutes, 76 s of them for the old routine on the emulator.

## Method

1. `cases.mjs` writes the tables. The floats are six classes with one seed (xorshift64\*, seed `0x9e3779b97f4a7c15`): 400,000 random bit patterns (NaNs and infinities included), 200,000 in the unit
   interval with 52 random bits, 200,000 of the form `n / 10^j` (few digits), 100,000 widened `f32` values, 3,165 powers of ten with their four nearest neighbours and 192 powers of two with their neighbours, and
   the rest `n / 1000` with a sign. The oracle for the floats is `String(x)` of Node 26.14 (the text of NUM5).
2. The tables hold: the 285 texts of `labs/number-tower` and the 1,000 of its generator (`float.text`, 1,285 cases, with the text of Node); its 109 parser texts (`int.parse`, `float.parse`) with the expected values of that lab, and more; `toFixed` of 36 values
   by 9 numbers of digits and three digits out of range (the oracle is `Number.prototype.toFixed`); and for STR3, 54 texts (the 16 white-space scalars of ECMAScript with `x` around them, six scalars that are not white space (U+0085, U+180E, U+200B, U+2060, U+001C, U+001F),
   composed and decomposed `é`, scalars above U+FFFF, `İ`, `ı`, `ß`, `ﬃ`, final sigma, `ǅ`, `ŉ`, `ᾳ`, `ΐ`, `$` patterns, ...) with
   `includes`, `startsWith`, `endsWith`, `split`, `trim`, `trimStart`, `trimEnd`, `replaceAll` (6 targets by 11 replacements, so every `$` pattern), `toUpperCase`, `toLowerCase`, `padStart`, `padEnd`, `repeat` (a negative count too), `join` and the scalar `count`.
   The text functions have **no oracle**: their gate is the JVM.
3. The probe runs on the JVM (Temurin 25.0.5.1, `java -cp`), then on Android through `app_process` with `CLASSPATH` set to a dex file (`d8 --min-api 34 --lib android-36/android.jar`, D8 9.2.4-dev, build tools 37.0.0), so the code runs on the Java library of Android
   (libcore) and not on a JDK. The floats run twice: with the runtime as it is, and with `cnOldDoubleText = true`, which forces the routine for a JDK older than 19 (`cnShortestDigits`, by exact arithmetic).
4. `compare.mjs` compares every line.

Versions: Kotlin 2.4.10 (`kotlinc`, `-language-version 2.2 -api-version 2.2 -jvm-target 21`), JDK 25.0.5.1+2, Node 26.14.0, Android emulator 37.1.11, AVD `Medium_Phone`
(`google/sdk_gphone16k_x86_64/emu64xa16k:17/CP31.260623.012/16064790:user/dev-keys`, release 17, `SDK_INT` 37, `SDK_INT_FULL` 3700001, x86_64 with KVM, 16 KB pages).
`cn_rt.kt` SHA-256 `63d394ec4fae463eeedd114baf602b55a778106ec2e89a04748dc122c1b72cee`; `results/inputs.sha256` holds the inputs and `results/outputs.sha256` the outputs.

## Result

```text
tables: 10462 lines, jvm and android differ on 0
floats: 1000000 lines, jvm and android differ on 0
floats-old: 1000000 lines, jvm and android differ on 0
every table of Android is the table of the JVM
```

(`results/compare.txt` has the line for each kind of case.) Also, on the JVM, against the oracle: 1,000,000 of 1,000,000 float texts equal the text of Node (the SHA-256 of the output is the SHA-256 of the file of Node), the 1,285 `float.text` cases, the
`float.parse` and `int.parse` cases (109 of the lab) and all 327 `toFixed` cases are equal to the oracle. So on this Android version every table gives the result of the JVM, and the numbers also give the result of ECMAScript.

| Measure | JVM (Temurin 25, this desktop) | Android 17 emulator (x86_64, KVM) |
| --- | ---: | ---: |
| `cnOldDoubleText` at start | false | false |
| `Double.toString(5.684341886080802E-14)` | `5.684341886080802E-14` | `5.684341886080802E-14` |
| text of 1,000,000 floats, the runtime as it is | 306 ms | 1,088 ms |
| text of 1,000,000 floats, the routine for a JDK older than 19 forced | 11,837 ms | 76,025 ms |

The times are of one run on a busy desktop (load average 14 to 26 on 20 cores), the emulator included; they are information only. The old routine is 39 times slower than the normal one on the JVM and 70 times on the emulator.

## Conclusion

On Android 17 (API 37.1) no table fails, so no function needs its own routine for the platform `android` **on this version**. `Double.toString` on this libcore already gives the shortest digits (`cnOldDoubleText` is false),
and the routine for a JDK older than 19, forced on Android, also gives the text of Node for 1,000,000 floats, so the fallback is correct on Android if it is needed. No fallback was specified or changed, so there is no regression to add.

**The gate of L9 is not met by this run**: it asks for the oldest version that 0.1 supports (API 34), and the run is on API 37.1.

## What this does not show

- **API 34.** Android 14 has a libcore based on OpenJDK 17 (to be checked on the image), where `Double.toString` is expected not to give the shortest digits, so the runtime would take the routine for a JDK older than 19 by itself. Here that routine was only forced.
  The detection `cnOldDoubleText` (a probe of `Double.toString`) was not run on a libcore with the old behavior; the JVM here is JDK 25 and no older JDK is installed.
  ICU, `String.uppercase` and `BigDecimal` of API 34 can also differ from API 37 (Unicode version of the case mappings, for example); the tables of STR3 are not measured there.
  To close the lab: install `system-images;android-34;google_apis;x86_64` (or `android-34;default`), create an AVD, and run `ANDROID_SERIAL=<its serial> labs/android-text/run.sh`.
- The tables are chosen by the lab and the floats come from one seed; "equal on 10,462 cases and 1,000,000 floats" is not a proof for every input.
- STR3 has no oracle other than the JVM. The test for ECMAScript semantics of those functions is the conformance suite, not this lab.
- x86_64 only (the emulator image). An ARM device runs the same libcore, but this was not run.
- The code runs through `app_process`, not inside an installed application: it uses the same runtime (ART, libcore, ICU) but not the class loader or the permissions of an app.
