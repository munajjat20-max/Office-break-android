# Third-party notices (`NOTICE.md`)

Office Break (`com.storytold.officebreak.molten`, maintained by **Zenithal**) includes the components below. This file is a summary and not legal advice.

## 1. Office engines

The engines are Rust libraries built from source into the app's native library. `native/engines.pin` records the versions used.

| Engine | Used for | License | Files |
| --- | --- | --- | --- |
| WordCraft | Doc Break | MIT OR Apache-2.0 | `WORDCRAFT-LICENSE-MIT`, `WORDCRAFT-LICENSE-APACHE` |
| GridCraft | Eclipse Break | MIT OR Apache-2.0 | `GRIDCRAFT-LICENSE-MIT`, `GRIDCRAFT-LICENSE-APACHE`, `GRIDCRAFT-NOTICE` |
| DeckCraft | Slide Break | MIT OR Apache-2.0 | `DECKCRAFT-LICENSE-MIT`, `DECKCRAFT-LICENSE-APACHE`, `DECKCRAFT-NOTICE` |

The build changes the default font names in WordCraft's `crates/doc/src/styles.rs` (Aptos to Carlito, Aptos Display to Inter).

The native library also links other Rust crates (including egui, eframe, wgpu and winit) under their own licenses. `Cargo.lock` lists the exact versions of a build.

## 2. Fonts

See [`FONTS-NOTICE.md`](./FONTS-NOTICE.md) for the full list.

- **SIL Open Font License 1.1** (`licenses/OFL-1.1.txt`): every bundled family except the URW fonts.
- **GNU AGPL v3.0 with font exception** (`licenses/AGPL-3.0-Font-Exception.txt`): C059, P052, URW Bookman, URW Gothic, Z003.

## 3. Office Break itself

MIT OR Apache-2.0 (`LICENSE-MIT`, `LICENSE-APACHE`).
