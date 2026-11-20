# Office Break — Bundled Fonts & License Notice (`FONTS-NOTICE.md`)

Office Break v2.6.7 bundles **24 authentic open-source font files** in `fonts/`, indexed by `fonts/manifest.json` and shared across Doc Break, Eclipse Break, Slide Break, and the hub.

**Legal & Integrity Policy**
- **No Microsoft or proprietary fonts** are included in this repository or APK.
- **No internal font `name` tables are rewritten** to impersonate proprietary font families. Every file in `fonts/` retains its authentic upstream open-source family name.
- All full license texts are bundled offline in `licenses/`.

## 1. Bundled Open-Source Font Families

| Family | Files in `fonts/` | License | License File | Metric-Compatible With |
| --- | --- | --- | --- | --- |
| **Inter** | `Inter-Regular.otf`, `Inter-Bold.otf` | SIL Open Font License 1.1 (`OFL-1.1`) | `licenses/OFL-1.1.txt` | — (Primary UI font) |
| **Carlito** | `Carlito-Regular.ttf`, `Carlito-Bold.ttf`, `Carlito-Italic.ttf` | SIL Open Font License 1.1 (`OFL-1.1`) | `licenses/OFL-1.1.txt` | Calibri |
| **Caladea** | `Caladea-Regular.ttf`, `Caladea-Bold.ttf`, `Caladea-Italic.ttf` | Apache License 2.0 (`Apache-2.0`) | `licenses/Apache-2.0.txt` | Cambria |
| **Liberation Sans** | `LiberationSans-Regular.ttf`, `LiberationSans-Bold.ttf` | SIL Open Font License 1.1 (`OFL-1.1`) | `licenses/OFL-1.1.txt` | Arial |
| **Liberation Serif** | `LiberationSerif-Regular.ttf`, `LiberationSerif-Bold.ttf` | SIL Open Font License 1.1 (`OFL-1.1`) | `licenses/OFL-1.1.txt` | Times New Roman |
| **Liberation Mono** | `LiberationMono-Regular.ttf` | SIL Open Font License 1.1 (`OFL-1.1`) | `licenses/OFL-1.1.txt` | Courier New |
| **Roboto** | `Roboto-Regular.ttf`, `Roboto-Bold.ttf` | Apache License 2.0 (`Apache-2.0`) | `licenses/Apache-2.0.txt` | — (UI/body fallback) |
| **P052** (URW Base 35) | `P052-Roman.otf`, `P052-Bold.otf` | AGPL-3.0-or-later WITH Font-exception-2.0 | `licenses/AGPL-3.0-Font-Exception.txt` | Palatino, Palatino Linotype |
| **C059** (URW Base 35) | `C059-Roman.otf`, `C059-Bold.otf` | AGPL-3.0-or-later WITH Font-exception-2.0 | `licenses/AGPL-3.0-Font-Exception.txt` | Century Schoolbook |
| **URW Bookman** (URW Base 35) | `URWBookman-Light.otf`, `URWBookman-Demi.otf` | AGPL-3.0-or-later WITH Font-exception-2.0 | `licenses/AGPL-3.0-Font-Exception.txt` | ITC Bookman |
| **URW Gothic** (URW Base 35) | `URWGothic-Book.otf`, `URWGothic-Demi.otf` | AGPL-3.0-or-later WITH Font-exception-2.0 | `licenses/AGPL-3.0-Font-Exception.txt` | ITC Avant Garde Gothic |
| **Z003** (URW Base 35) | `Z003-MediumItalic.otf` | AGPL-3.0-or-later WITH Font-exception-2.0 | `licenses/AGPL-3.0-Font-Exception.txt` | ITC Zapf Chancery |

## 2. Explicit Alias & Substitution Disclosure

When an imported document requests a proprietary font not present on the device, `fonts/manifest.json` declares an explicit alias mapping (never by renaming font binaries):

### Metric-Compatible Substitutes (`approximate: false`)
- `Calibri` → **Carlito**
- `Cambria` → **Caladea**
- `Arial` → **Liberation Sans**
- `Times New Roman` → **Liberation Serif**
- `Courier New` → **Liberation Mono**
- `Palatino` / `Palatino Linotype` → **P052**
- `Century Schoolbook` → **C059**

### Approximate Substitutes — NOT Metric-Compatible (`approximate: true`)
The following mappings are visual/structural substitutes only; line breaks and pagination may differ slightly from Microsoft Office or macOS:
- `Aptos` → **Carlito** *(No open-source metric-compatible Aptos replacement exists; Carlito is used as an approximate humanist sans substitute.)*
- `Segoe UI` → **Inter**
- `Consolas` → **Liberation Mono**
- `Georgia` → **Caladea**
- `Garamond` → **P052**
- `Verdana`, `Helvetica`, `Helvetica Neue` → **Liberation Sans**
- `Tahoma` → **Carlito**
- `Trebuchet MS` → **Inter**
- `Bookman Old Style` → **URW Bookman**
- `Century Gothic` → **URW Gothic**

## 3. Automated Verification

`scripts/check_fonts.py` verifies on every CI run that:
1. Every font in `fonts/` is listed in `fonts/manifest.json` with a valid license file in `licenses/`.
2. No font file's internal `name` table impersonates a proprietary Microsoft or commercial font name.
3. Every bundled font's OpenType `cmap` table covers required ASCII and UI punctuation glyphs without tofu boxes.
