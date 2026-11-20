# THIRD-PARTY OPEN SOURCE NOTICES (`NOTICE.md`)

**Office Break v2.6.2** (`com.storytold.officebreak`, maintained by **Zenithal**) integrates the following open-source WebAssembly engines and open-source font packages:

## 1. WebAssembly Office Engines
- **WordCraft (`0.18.1`)** — Powers **Doc Break** (`.docx`, `.doc`, `.odt`, `.rtf`, `.md`, `.txt` word processor). Licensed under MIT OR Apache-2.0 (`LICENSE-MIT`, `LICENSE-APACHE`).
- **GridCraft (`0.19.1`)** — Powers **Eclipse Break** (`.xlsx`, `.xls`, `.csv`, `.tsv`, `.ods` spreadsheet engine). Licensed under MIT OR Apache-2.0 (`GRIDCRAFT-LICENSE-MIT`, `GRIDCRAFT-LICENSE-APACHE`, `GRIDCRAFT-NOTICE`).
- **DeckCraft (`0.18.1`)** — Powers **Slide Break** (`.pptx`, `.ppt`, `.odp` presentation engine). Licensed under MIT OR Apache-2.0 (`DECKCRAFT-LICENSE-MIT`, `DECKCRAFT-LICENSE-APACHE`, `DECKCRAFT-NOTICE`).

## 2. Bundled Open-Source Fonts & License Texts
Office Break ships open-source fonts under `fonts/` (and `fonts/OfficeBreak-Popular.ttc`). Some font files carry modified internal `name` table family strings so documents referencing common desktop font names render offline without missing-glyph boxes. Only the Liberation, Carlito, Caladea, Nimbus Sans (Helvetica), and P052 (Palatino) families are metric-compatible with their desktop counterparts; the remaining substitutes are visual fallbacks. See [`FONTS-NOTICE.md`](./FONTS-NOTICE.md) for the complete file-by-file inventory and metric-compatibility table (not legal advice):

- **SIL Open Font License 1.1 (`licenses/OFL-1.1.txt`)**: Liberation Sans, Liberation Serif, Liberation Mono, Carlito, Caladea, and Inter (including files mapped to Arial, Times New Roman, Courier New, Segoe UI, and Impact).
- **Apache License 2.0 (`licenses/Apache-2.0.txt`)**: Roboto.
- **GNU AGPL v3.0 with Font Exception (`licenses/AGPL-3.0-Font-Exception.txt`)**: URW++ Base35 fonts (C059, P052, URW Bookman, URW Gothic, Z003, and URW++ derivatives mapped to Helvetica, Palatino Linotype, Bookman Old Style, Georgia, Garamond, and Trebuchet MS).
- **Bitstream Vera / DejaVu License (`licenses/Bitstream-Vera-DejaVu.txt`)**: DejaVu Sans and DejaVu Sans Mono derivatives (mapped to Consolas, Tahoma, and Verdana).

## Shared Font Library (v2.6.7)

All bundled fonts are authentic open-source fonts indexed in `fonts/manifest.json` and documented with full license attributions and approximate-substitution disclosures in `FONTS-NOTICE.md` (license texts in `licenses/`). No Microsoft fonts and no name-rewritten font binaries are distributed.
