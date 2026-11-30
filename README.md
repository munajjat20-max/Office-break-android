# Office Break (native Rust Android suite)

Office Break is an offline Android 3-in-1 office suite. **Doc Break** (WordCraft v0.18.1), **Eclipse Break** (GridCraft v0.19.1) and **Slide Break** (DeckCraft v0.18.1) are built into one native `wgpu` library, `libofficebreak_native.so`, with no WebView.

## Highlights
- Native `egui` interface hosted by `OfficeBreakActivity` (`android.app.NativeActivity`).
- Files open and save through Android's system file picker, including "Open with".
- Optional save folder: each save to My documents is also copied to a folder you pick, and you choose whether to overwrite an existing file or save under another name.
- 55 open-source fonts (`fonts/`, `FONTS-NOTICE.md`, `licenses/`).
- No `INTERNET` permission.

## Known limits
- A cell that is still being typed is not in the recovery copy until it is entered.

## Building

Requires Rust with the Android targets, `cargo-ndk`, the Android NDK and SDK, JDK 17 and Gradle 8.11.1.

```sh
bash scripts/fetch_engines.sh
(cd native/officebreak-rust && cargo ndk -t arm64-v8a -o ../../android/app/src/main/jniLibs build --release)
(cd android && gradle assembleDebug)
```

The debug build installs as a separate app (`com.storytold.officebreak.molten.debug`).

## Tests

```sh
python3 scripts/check_fonts.py        # needs fonttools
rustc --edition 2021 --test native/officebreak-rust/src/storage.rs -o /tmp/storage-tests && /tmp/storage-tests
(cd android && gradle testDebugUnitTest lintDebug)
```

## GitHub Actions (`.github/workflows/build.yml`)

| Job | Runs on | Result |
| --- | --- | --- |
| Tests and lint | every run | font audit, storage tests, Android unit tests, lint |
| Debug APK | every run | ARM64 debug APK, `Cargo.lock` and engine commits as artifacts |
| Signed release APK | pushes and tags | needs the signing secret |
| Publish GitHub Release | `v*` tags | attaches the verified APK |

| Secret | Purpose |
| --- | --- |
| `OB_KEYSTORE_B64`, `OB_KEYSTORE_PASSWORD`, `OB_KEY_ALIAS`, `OB_KEY_PASSWORD` | Release signing. The certificate must match `signing/expected-cert-sha256.txt`. |
| `OB_DEBUG_KEYSTORE_B64`, `OB_DEBUG_KEYSTORE_PASSWORD` | Optional. A private debug key (alias `androiddebugkey`) so each new debug APK installs over the last one. Without it, uninstall the previous debug app first. |

## Releasing
1. Set `version` in `native/officebreak-rust/Cargo.toml` (it also sets the Android version).
2. After a successful build, commit `Cargo.lock` from the `build-versions` artifact and record the engine commits in `native/engines.pin`.
3. Save the AGPL-3.0 text from <https://www.gnu.org/licenses/agpl-3.0.txt> as `android/app/src/main/assets/licenses/AGPL-3.0.txt`.
4. Tag `v<version>` and push the tag.
