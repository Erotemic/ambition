---
status: current
last_verified: 2026-12-20
---

# Android build and sideload

The supported interface is the repository-root build script. Its `--help` and
`--doctor` output are authoritative.

## Prerequisites

```bash
./scripts/setup/android_prereqs.sh --doctor
./scripts/setup/android_prereqs.sh
./build_for_android.sh --doctor
```

The setup helper manages/checks the Android SDK/NDK, Rust target, `cargo-ndk`,
Gradle, and `adb`. Re-run `--doctor` after shell/environment changes.

## Common workflows

```bash
# Build a debug-signed APK set with the default release Rust profile.
./build_for_android.sh

# Build, install, launch, and follow filtered logs on an attached device.
./build_for_android.sh --run

# Select a device or use/create an emulator.
./build_for_android.sh --run --device <SERIAL>
./build_for_android.sh --run --emulator <AVD_NAME>
./build_for_android.sh --run --create-emulator <AVD_NAME>

# Size-oriented build and report.
./build_for_android.sh --size-profile --fresh-install
```

Use `./build_for_android.sh --help` for current ABI, SDK, feature, profile,
static-asset, logging, and output options. Do not manually maintain a parallel
Gradle recipe in documentation.

## Install the complete APK set

The build writes `base.apk`, `assets-*.apk`, and the asset contract to
`target/android/apks/ambition_platformer2d_actor-<build-type>-<abi>/`.
Keep the APKs together. Use `--install` or `--run` to install them in one
transaction. To install an existing debug build, run this command in its
output directory.

```bash
adb install-multiple -r base.apk assets-*.apk
```

Gradle builds the base APK with the activity and native code. The asset
packager signs the debug splits with the Android debug key and checks each
certificate against the base. The `--apk-release` output is unsigned.
Sign all APKs with the same key before installation.

## Asset delivery

A single ZIP32 archive can run out of entry numbers or byte offsets. The
[Android packager](../../scripts/package/android_apks.py) starts a new asset
split before either limit. It uses the [package guard](../tools/packaged-asset-guard.md)
to select the same game files and libraries as the desktop package. Generate
images and audio on the build host before packaging.

Android requests at most half-resolution textures, the scale used by Medium.
High and Ultra keep their other effects. A saved custom setting or a boot
override uses the same texture limit. The packager omits full-size sheet
pages and parallax layers only when smaller variants can supply them, and it
omits the sprite tables that the app embeds.
[The packaged asset guard](../tools/packaged-asset-guard.md) states the rules.
Direct image references keep their original pixels.

Android exposes all splits through one AssetManager. Each library keeps its
`assets/__libraries/<library-id>/` paths. The packager checks the paths and
SHA-256 hashes in the complete APK set. It rejects duplicate asset paths
across splits. A change to the size or number of assets needs no manual
change to the split list.

## Architecture rules

- Platform/device policy belongs in host/platform composition.
- Game/provider assets are packaged through the same provider/runtime contracts
  used on desktop and web.
- Touch emits semantic control actions; gameplay does not branch on Android.
- Missing audio/window/device capabilities may degrade presentation but cannot
  alter authoritative simulation.

## Validate on the affected device

Use `./build_for_android.sh --doctor` for prerequisite failures. Build and run
the selected profile on the relevant device or emulator, then exercise the
changed input, packaging or presentation behavior. Run focused Rust tests for
shared components when they would catch a specific regression; the touch,
input and content suites are not mandatory for every APK build.

For a failure, record the command, ABI/profile/features, device ID and filtered
logcat output. Inspect the build script and generated project rather than
maintaining a parallel manual build procedure.

If installation fails, the build script reports the device's free space on
`/data` and recent installer messages. Native libraries are compressed in the
base APK. Android needs space for the installed app and the staged update.
The script gives new emulators a 24 GiB data partition. It leaves existing
emulators unchanged.
