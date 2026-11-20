# Office Break Font Inventory & Attribution (`FONTS-NOTICE.md`)

> **Disclaimer**: This font inventory and license analysis is provided for informational and attribution transparency purposes only and **does not constitute legal advice**.

## How Office Break Registers Fonts in the Rust/WASM Engines
The Rust/WASM layout engines (`wordcraft-web` 0.18.1, `gridcraft-web` 0.19.1, and `deckcraft-web` 0.18.1) resolve document typefaces by parsing the internal TrueType/OpenType `name` table (`nameID 1` Font Family Name) from font binaries passed to `api.execute("font.add", ...)` as well as CSS `@font-face` declarations. Because OOXML documents (`.docx`, `.xlsx`, `.pptx`) frequently reference proprietary Microsoft or Apple font family names (`Arial`, `Times New Roman`, `Courier New`, `Calibri`, `Cambria`, `Consolas`, `Georgia`, `Garamond`, `Helvetica`, `Impact`, `Palatino Linotype`, `Bookman Old Style`, `Segoe UI`, `Tahoma`, `Trebuchet MS`, `Verdana`), several open-source fonts in `fonts/` and `fonts/OfficeBreak-Popular.ttc` have had their internal `name` table family strings rewritten to match those target document family names while preserving their upstream copyright strings.

## Metric-Compatibility Summary
Not all 56 font files in `fonts/` are strictly metric-compatible with the proprietary typeface names they carry:
1. **True Metric-Compatible Open-Source Substitutes**:
   - `Arial-*` / `LiberationSans-*` → **Liberation Sans v2.1.5** (SIL OFL 1.1; metric-compatible with Arial)
   - `TimesNewRoman-*` / `LiberationSerif-*` → **Liberation Serif v2.1.5** (SIL OFL 1.1; metric-compatible with Times New Roman)
   - `CourierNew-*` / `LiberationMono-*` → **Liberation Mono v2.1.5** (SIL OFL 1.1; metric-compatible with Courier New)
   - `Carlito-*` (mapped to `Calibri` & `Aptos`) → **Carlito v1.103** (SIL OFL 1.1; metric-compatible with Calibri)
   - `Caladea-*` (mapped to `Cambria`) → **Caladea v1.001** (SIL OFL 1.1; metric-compatible with Cambria)
   - `Helvetica-*` → **URW++ Nimbus Sans v1.00** (AGPL-3.0 with Font Exception; metric-compatible with Helvetica)
   - `PalatinoLinotype-*` / `P052-*` → **URW++ P052 Palladio v1.00** (AGPL-3.0 with Font Exception; metric-compatible with Palatino)
   - `BookmanOldStyle-*` / `URWBookman-*` → **URW++ Bookman v1.00** (AGPL-3.0 with Font Exception; PostScript Bookman metrics)
2. **Visual Open-Source Substitutes (NOT Strictly Metric-Compatible)**:
   - `Consolas-*` → **DejaVu Sans Mono v2.37** (Bitstream Vera / DejaVu License; monospace fallback, wider advance widths than Microsoft Consolas)
   - `Tahoma-*` & `Verdana-*` → **DejaVu Sans v2.37** (Bitstream Vera / DejaVu License; humanist sans fallback, not metric-identical to Tahoma/Verdana)
   - `SegoeUI-*` & `Impact-*` → **Inter v3.019** (SIL OFL 1.1; neo-grotesque sans fallback, not metric-identical to Segoe UI or Impact)
   - `Georgia-*`, `Garamond-*`, `TrebuchetMS-*` → **URW++ Base35 v1.00** (AGPL-3.0 with Font Exception; serif/sans fallbacks, not metric-identical to Georgia, Monotype Garamond, or Trebuchet MS)

## Complete File-by-File Inventory (`fonts/`)

| Bundled Filename | Internal `name` Table Family | True Upstream Typeface & Version | True License | Metric-Compatible with Target Name? |
| :--- | :--- | :--- | :--- | :--- |
| `Arial-Regular.ttf`, `Arial-Bold.ttf`, `Arial-Italic.ttf`, `Arial-BoldItalic.ttf` | `Arial` | Liberation Sans 2.1.5 (Red Hat / Google) | SIL OFL 1.1 (`licenses/OFL-1.1.txt`) | **Yes** (Arial metrics) |
| `TimesNewRoman-Regular.ttf`, `TimesNewRoman-Bold.ttf`, `TimesNewRoman-Italic.ttf` | `Times New Roman` | Liberation Serif 2.1.5 (Red Hat / Google) | SIL OFL 1.1 (`licenses/OFL-1.1.txt`) | **Yes** (Times New Roman metrics) |
| `CourierNew-Regular.ttf`, `CourierNew-Bold.ttf` | `Courier New` | Liberation Mono 2.1.5 (Red Hat / Google) | SIL OFL 1.1 (`licenses/OFL-1.1.txt`) | **Yes** (Courier New metrics) |
| `LiberationSans-Regular.ttf`, `LiberationSans-Bold.ttf` | `Liberation Sans` | Liberation Sans 2.1.5 | SIL OFL 1.1 (`licenses/OFL-1.1.txt`) | **Yes** (Native family + Arial metrics) |
| `LiberationSerif-Regular.ttf`, `LiberationSerif-Bold.ttf` | `Liberation Serif` | Liberation Serif 2.1.5 | SIL OFL 1.1 (`licenses/OFL-1.1.txt`) | **Yes** (Native family + Times New Roman metrics) |
| `LiberationMono-Regular.ttf` | `Liberation Mono` | Liberation Mono 2.1.5 | SIL OFL 1.1 (`licenses/OFL-1.1.txt`) | **Yes** (Native family + Courier New metrics) |
| `Carlito-Regular.ttf`, `Carlito-Bold.ttf`, `Carlito-Italic.ttf` | `Carlito` | Carlito 1.103 (tyPoland Lukasz Dziedzic) | SIL OFL 1.1 (`licenses/OFL-1.1.txt`) | **Yes** (Calibri metrics) |
| `Caladea-Regular.ttf`, `Caladea-Bold.ttf`, `Caladea-Italic.ttf` | `Caladea` | Caladea 1.001 (Huerta Tipográfica) | SIL OFL 1.1 (`licenses/OFL-1.1.txt`) | **Yes** (Cambria metrics) |
| `Inter-Regular.otf`, `Inter-Bold.otf` | `Inter` | Inter 3.019 (Rasmus Andersson / Inter Authors) | SIL OFL 1.1 (`licenses/OFL-1.1.txt`) | **Yes** (Native family) |
| `Roboto-Regular.ttf`, `Roboto-Bold.ttf` | `Roboto` | Roboto 2.003 (Google Inc.) | Apache-2.0 (`licenses/Apache-2.0.txt`) | **Yes** (Native family) |
| `Helvetica-Regular.otf`, `Helvetica-Bold.otf` | `Helvetica` | URW++ Nimbus Sans 1.00 | AGPL-3.0 + Font Exception (`licenses/AGPL-3.0-Font-Exception.txt`) | **Yes** (Helvetica PostScript metrics) |
| `PalatinoLinotype-Regular.otf`, `PalatinoLinotype-Bold.otf` | `Palatino Linotype` | URW++ P052 (Palladio) 1.00 | AGPL-3.0 + Font Exception (`licenses/AGPL-3.0-Font-Exception.txt`) | **Yes** (Palatino metrics) |
| `P052-Roman.otf`, `P052-Bold.otf` | `P052` | URW++ P052 (Palladio) 1.00 | AGPL-3.0 + Font Exception (`licenses/AGPL-3.0-Font-Exception.txt`) | **Yes** (Native family + Palatino metrics) |
| `BookmanOldStyle-Regular.otf`, `BookmanOldStyle-Bold.otf` | `Bookman Old Style` | URW++ Bookman 1.00 | AGPL-3.0 + Font Exception (`licenses/AGPL-3.0-Font-Exception.txt`) | **Partial** (PostScript Bookman metrics) |
| `URWBookman-Light.otf`, `URWBookman-Demi.otf` | `URW Bookman` | URW++ Bookman 1.00 | AGPL-3.0 + Font Exception (`licenses/AGPL-3.0-Font-Exception.txt`) | **Yes** (Native family) |
| `C059-Roman.otf`, `C052-Bold.otf` (`C059-Bold.otf`) | `C059` | URW++ C059 (Century Schoolbook) 1.00 | AGPL-3.0 + Font Exception (`licenses/AGPL-3.0-Font-Exception.txt`) | **Yes** (Native family + Century Schoolbook metrics) |
| `URWGothic-Book.otf`, `URWGothic-Demi.otf` | `URW Gothic` | URW++ Gothic (Avant Garde) 1.00 | AGPL-3.0 + Font Exception (`licenses/AGPL-3.0-Font-Exception.txt`) | **Yes** (Native family + Avant Garde metrics) |
| `Z003-MediumItalic.otf` | `Z003` | URW++ Z003 (Chancery) 1.00 | AGPL-3.0 + Font Exception (`licenses/AGPL-3.0-Font-Exception.txt`) | **Yes** (Native family + Zapf Chancery metrics) |
| `Georgia-Regular.otf`, `Georgia-Bold.otf`, `Georgia-Italic.otf` | `Georgia` | URW++ Nimbus Roman / C059 derivative 1.00 | AGPL-3.0 + Font Exception (`licenses/AGPL-3.0-Font-Exception.txt`) | **No** (Visual serif substitute; Gelasio OFL tracked in backlog) |
| `Garamond-Regular.otf`, `Garamond-Bold.otf`, `Garamond-Italic.otf` | `Garamond` | URW++ Nimbus Roman derivative 1.00 | AGPL-3.0 + Font Exception (`licenses/AGPL-3.0-Font-Exception.txt`) | **No** (Visual serif substitute) |
| `TrebuchetMS-Regular.otf`, `TrebuchetMS-Bold.otf` | `Trebuchet MS` | URW++ Nimbus Sans derivative 1.00 | AGPL-3.0 + Font Exception (`licenses/AGPL-3.0-Font-Exception.txt`) | **No** (Visual sans substitute) |
| `Consolas-Regular.ttf`, `Consolas-Bold.ttf` | `Consolas` | Bitstream Vera / DejaVu Sans Mono 2.37 | Bitstream Vera / DejaVu (`licenses/Bitstream-Vera-DejaVu.txt`) | **No** (Visual monospace substitute) |
| `Tahoma-Regular.ttf`, `Tahoma-Bold.ttf` | `Tahoma` | Bitstream Vera / DejaVu Sans 2.37 | Bitstream Vera / DejaVu (`licenses/Bitstream-Vera-DejaVu.txt`) | **No** (Visual sans substitute; Wine Tahoma tracked in backlog) |
| `Verdana-Regular.ttf`, `Verdana-Bold.ttf` | `Verdana` | Bitstream Vera / DejaVu Sans 2.37 | Bitstream Vera / DejaVu (`licenses/Bitstream-Vera-DejaVu.txt`) | **No** (Visual sans substitute) |
| `SegoeUI-Regular.otf`, `SegoeUI-Bold.otf` | `Segoe UI` | Inter 3.019 (The Inter Project Authors) | SIL OFL 1.1 (`licenses/OFL-1.1.txt`) | **No** (Visual UI sans substitute; Selawik OFL tracked in backlog) |
| `Impact-Regular.otf` | `Impact` | Inter 3.019 Bold/Black (The Inter Project Authors) | SIL OFL 1.1 (`licenses/OFL-1.1.txt`) | **No** (Visual sans substitute) |
| `OfficeBreak-Popular.ttc` | Collection (`Arial`, `Times New Roman`, `Courier New`, `Carlito`, `Caladea`, etc.) | Packed TrueType Collection of the above open-source substitutes | Mixed: SIL OFL 1.1, Apache-2.0, AGPL-3.0 + Font Exception, Bitstream/DejaVu | **Mixed** (See individual family entries above) |
