# L9: text on Android

Question (ROAD, lab L9; NUM5, NUM6, STR3): does the Kotlin runtime of Canoa (`crates/canoa_emit_kotlin/runtime/cn_rt.kt`) give on Android
the tables that it gives on a JVM: the text of 1,000,000 `float` values, `int.parse`, `float.parse`, `toFixed` and the functions of STR3?

Status: **the gate holds on the floor, Android 14 (API level 34)**, run on 2026-12-21 (`results/`). The first run on API 34 found that the
`Double.toString` of Android 14 does not give the shortest digits, and that the runtime did not notice: kotlinc had folded its start test
to the answer of the JDK that compiled it. The runtime now follows `targets/kotlin.md`, section 12.6: a build for the platform `android`
writes `CN_ANDROID = true` and always takes the exact routine, and the start test of the JVM cannot be folded. An earlier run on Android 17
(API 37.1) also gave the tables of the JVM.

## What is in this folder

| Path | What it is |
| --- | --- |
| `cases.mjs` | Writes the tables: 10,462 cases for NUM5, NUM6 and STR3, and 1,000,000 floats (bits), each with the result that the spec or Node gives where the lab has one. Deterministic. |
| `src/Probe.kt` | The program. It calls the real runtime functions (`cnAppendFloat`, `cnParseInt`, `cnParseFloat`, `cnToFixed`, `cnStr*`, `cnJoin`, `uppercase`, `lowercase`, `contains`, `startsWith`, `endsWith`: the functions that the Kotlin emitter prints) and writes one ASCII line for each case. |
| `compare.mjs` | Compares the output of Android with the output of the JVM line by line (the gate), and the JVM with the oracle (information). |
| `run.sh` | One command: builds, runs the JVM, starts the emulator, runs Android, stops the emulator, compares. |
| `results/` | `compare.txt`, the logs of the two runs, and the SHA-256 of every input and output. |

The runtime file is not copied: `run.sh` prepends `package canoa` to the file of `crates/canoa_emit_kotlin/runtime/cn_rt.kt` (as `project_files` does) and compiles it with the probe,
twice: as `project_files` writes it for the platform `jvm` (`CN_ANDROID = false`) and for the platform `android` (`CN_ANDROID = true`; kotlin.md 12.1, rule 4).
It does not use `cn_rt_async.kt` (no table needs `async`). The `canoa` compiler is not used by this lab.

## Run it

```sh
labs/android-text/run.sh
```

Needs a JDK and `node` on `PATH`, `kotlinc` (`KOTLINC_LIB`, default `target/ci/kotlin/kotlinc/lib`), and the Android SDK (`ANDROID_HOME`, default `~/Android/Sdk`) with build tools,
`platforms/android-36`, the emulator and an image for the AVD `AVD` (default `Medium_Phone`).
The script starts the AVD with `-read-only -no-window -no-audio -no-snapshot-save -no-boot-anim -gpu swiftshader_indirect` on port 5590, and stops it at the end
(`adb emu kill`). A device that is already running can be used with `ANDROID_SERIAL=<serial>`; then the script stops nothing. The AVD is not changed (`-read-only`).
Everything it writes is in `labs/android-text/target/`. A full run takes about 6 minutes, 90 s of them for the exact routine on the emulator.
The results of a run are copied by hand to `results/`: the two logs (`jvm.txt`, and `android.txt` without the lines of `adb push` and `adb pull`), `compare.txt`, and the SHA-256 of the inputs and outputs.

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
   (libcore) and not on a JDK. Each device runs the tables and the floats with the runtime of its own platform (`floats`): the JVM with the runtime for `jvm`, Android with the runtime for `android`,
   which takes the exact routine (`cnShortestDigits`). The floats run once more with the runtime of the other platform (`floats-other`): on the JVM that forces the exact routine (the forced run of TEST6),
   and on Android it shows that the start test of the runtime for `jvm` finds the old `Double.toString` by itself.
4. `compare.mjs` compares every line.

Versions: Kotlin 2.4.10 (`kotlinc`, `-language-version 2.2 -api-version 2.2 -jvm-target 21`), JDK 25.0.5.1+2, Node 26.14.0, Android emulator 37.1.11.0, image
`system-images;android-34;google_apis;x86_64` revision 14 in the AVD `Canoa_API34` (`avdmanager create avd -d medium_phone`, data partition 2 GB):
`google/sdk_gphone64_x86_64/emu64xa:14/UE1A.230829.050/12077443:userdebug/dev-keys`, release 14, `SDK_INT` 34, x86_64 with KVM. D8 9.2.4-dev, build tools 37.0.0.
`cn_rt.kt` SHA-256 `dbb261b79dda6da9b9ac34d1e47b68ee223b08f2f7df5218286bb5f4678c35f5`; `results/inputs.sha256` holds the inputs and `results/outputs.sha256` the outputs.

## Result

```text
tables: 10462 lines, jvm and android differ on 0
floats: 1000000 lines, jvm and android differ on 0
floats-other: 1000000 lines, jvm and android differ on 0
every table of Android is the table of the JVM
```

(`results/compare.txt` has the line for each kind of case.) Also, on the JVM, against the oracle: 1,000,000 of 1,000,000 float texts equal the text of Node (the SHA-256 of every float output is the SHA-256 of the file of Node), the 1,285 `float.text` cases, the
`float.parse` and `int.parse` cases (109 of the lab) and all 327 `toFixed` cases are equal to the oracle. So on Android 14 every table gives the result of the JVM, and the numbers also give the result of ECMAScript.

The first run on API 34, with the runtime as it was then (one runtime, its start test `(5.684341886080802E-14).toString().length > 21`), differed on 27 of the 1,285 `float.text` cases and on 1,541 of the
1,000,000 floats. Android 14 writes `Double.toString` of 2^-44 as `5.6843418860808015E-14`, of the double nearest 10^23 as `9.999999999999999E22` and of 2^56 as `7.2057594037927936E16`, where
the shortest digits are `5.684341886080802`, `1` and `7.205759403792794`. The start test should have seen the first one, but it said `false` on Android: kotlinc evaluates `toString` of a constant
when it compiles, on JDK 25. The other functions (the parsers, `toFixed` and every function of STR3) gave the tables of the JVM in that run too.

| Measure | JVM (Temurin 25, this desktop) | Android 14 emulator (x86_64, KVM) |
| --- | ---: | ---: |
| `cnExactDigits`, runtime for `jvm` | false | true (the start test) |
| `cnExactDigits`, runtime for `android` | true | true |
| `Double.toString` of 2^-44 at run time | `5.684341886080802E-14` | `5.6843418860808015E-14` |
| text of 1,000,000 floats from `Double.toString` | 292 ms | 1,534 ms (first run; wrong on 1,541) |
| text of 1,000,000 floats by the exact routine | 12,270 ms | 45,766 ms (runtime for `android`), 42,014 ms (runtime for `jvm`) |

The times are of one run on a busy desktop, the emulator included; they are information only. The exact routine takes about 46 µs for one float on the emulator, 30 times the time of `Double.toString`.

## Conclusion

On Android 14, the floor of 0.1, the runtime for `android` gives the tables of the JVM, byte for byte. The fallback is the one that `targets/kotlin.md`, section 12.6 specifies: `CN_ANDROID` makes a build for
Android take `cnShortestDigits`, because the `Double.toString` of Android 14 does not give the shortest digits (above). What changed is the runtime, which had not followed that section: it has the part `platform`,
`cnExactDigits` in place of `cnOldDoubleText`, and a start test that kotlinc cannot fold. The regressions: the unit test `the_part_platform_says_whether_the_build_is_for_android` and the target test of
`canoa_emit_kotlin`, which runs the native runtime test with the runtime for `jvm` (`exact digits false` on JDK 25) and for `android` (`exact digits true`), and this lab.

## What this does not show

- **Other versions.** Only API 34 and API 37.1 ran. Android 15 and 16 were not run; the runtime for `android` does not depend on their `Double.toString`, and the other functions gave the same tables on 34 and 37.1.
- **A real app.** `CN_ANDROID` comes from `targets.kotlin.platform`; this lab writes the two texts of the runtime with `sed` on the line that `project_files` changes, and the Gradle module of M6-03 builds the app.
- The tables are chosen by the lab and the floats come from one seed; "equal on 10,462 cases and 1,000,000 floats" is not a proof for every input.
- STR3 has no oracle other than the JVM. The test for ECMAScript semantics of those functions is the conformance suite, not this lab.
- x86_64 only (the emulator image). An ARM device runs the same libcore, but this was not run.
- The code runs through `app_process`, not inside an installed application: it uses the same runtime (ART, libcore, ICU) but not the class loader or the permissions of an app.
