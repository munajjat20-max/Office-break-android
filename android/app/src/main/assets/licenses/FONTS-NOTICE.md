# Office Break — Bundled Fonts & License Notice (`FONTS-NOTICE.md`)

Office Break bundles **55 open-source font files** (24 families) in `fonts/`, indexed by `fonts/manifest.json`.

- No Microsoft or other proprietary fonts are included.
- Font files keep their upstream family names.
- Full license texts are in `licenses/`; copies are packaged in the app under About.

## 1. Bundled font families

| Family | Files in `fonts/` | License | License file | Metric-compatible with |
| --- | --- | --- | --- | --- |
| **C059** | `C059-Roman.otf`, `C059-Bold.otf` | `AGPL-3.0-or-later WITH Font-exception-2.0` | `licenses/AGPL-3.0-Font-Exception.txt` | Century Schoolbook |
| **Caladea** | `Caladea-Regular.ttf`, `Caladea-Bold.ttf`, `Caladea-Italic.ttf` | `OFL-1.1` | `licenses/OFL-1.1.txt` | Cambria |
| **Carlito** | `Carlito-Regular.ttf`, `Carlito-Bold.ttf`, `Carlito-Italic.ttf` | `OFL-1.1` | `licenses/OFL-1.1.txt` | Calibri |
| **Caveat** | `Caveat-Regular.ttf`, `Caveat-Bold.ttf` | `OFL-1.1` | `licenses/OFL-1.1.txt` | — |
| **Comic Neue** | `ComicNeue-Regular.ttf`, `ComicNeue-Bold.ttf` | `OFL-1.1` | `licenses/OFL-1.1.txt` | — |
| **EB Garamond** | `EBGaramond-Regular.ttf`, `EBGaramond-Bold.ttf`, `EBGaramond-Italic.ttf` | `OFL-1.1` | `licenses/OFL-1.1.txt` | — |
| **Inter** | `Inter-Regular.otf`, `Inter-Bold.otf` | `OFL-1.1` | `licenses/OFL-1.1.txt` | — |
| **Lato** | `Lato-Regular.ttf`, `Lato-Bold.ttf`, `Lato-Italic.ttf` | `OFL-1.1` | `licenses/OFL-1.1.txt` | — |
| **Liberation Mono** | `LiberationMono-Regular.ttf` | `OFL-1.1` | `licenses/OFL-1.1.txt` | Courier New |
| **Liberation Sans** | `LiberationSans-Regular.ttf`, `LiberationSans-Bold.ttf` | `OFL-1.1` | `licenses/OFL-1.1.txt` | Arial |
| **Liberation Serif** | `LiberationSerif-Regular.ttf`, `LiberationSerif-Bold.ttf` | `OFL-1.1` | `licenses/OFL-1.1.txt` | Times New Roman |
| **Lora** | `Lora-Regular.ttf`, `Lora-Bold.ttf`, `Lora-Italic.ttf` | `OFL-1.1` | `licenses/OFL-1.1.txt` | — |
| **Merriweather** | `Merriweather-Regular.ttf`, `Merriweather-Bold.ttf`, `Merriweather-Italic.ttf` | `OFL-1.1` | `licenses/OFL-1.1.txt` | — |
| **Montserrat** | `Montserrat-Regular.ttf`, `Montserrat-Bold.ttf`, `Montserrat-Italic.ttf` | `OFL-1.1` | `licenses/OFL-1.1.txt` | — |
| **Noto Sans** | `NotoSans-Regular.ttf`, `NotoSans-Bold.ttf` | `OFL-1.1` | `licenses/OFL-1.1.txt` | — |
| **Nunito** | `Nunito-Regular.ttf`, `Nunito-Bold.ttf` | `OFL-1.1` | `licenses/OFL-1.1.txt` | — |
| **Open Sans** | `OpenSans-Regular.ttf`, `OpenSans-Bold.ttf`, `OpenSans-Italic.ttf` | `OFL-1.1` | `licenses/OFL-1.1.txt` | — |
| **Oswald** | `Oswald-Regular.ttf`, `Oswald-Bold.ttf` | `OFL-1.1` | `licenses/OFL-1.1.txt` | — |
| **P052** | `P052-Roman.otf`, `P052-Bold.otf` | `AGPL-3.0-or-later WITH Font-exception-2.0` | `licenses/AGPL-3.0-Font-Exception.txt` | Palatino, Palatino Linotype |
| **Playfair Display** | `PlayfairDisplay-Regular.ttf`, `PlayfairDisplay-Bold.ttf`, `PlayfairDisplay-Italic.ttf` | `OFL-1.1` | `licenses/OFL-1.1.txt` | — |
| **Roboto** | `Roboto-Regular.ttf`, `Roboto-Bold.ttf` | `OFL-1.1` | `licenses/OFL-1.1.txt` | — |
| **URW Bookman** | `URWBookman-Light.otf`, `URWBookman-Demi.otf` | `AGPL-3.0-or-later WITH Font-exception-2.0` | `licenses/AGPL-3.0-Font-Exception.txt` | ITC Bookman |
| **URW Gothic** | `URWGothic-Book.otf`, `URWGothic-Demi.otf` | `AGPL-3.0-or-later WITH Font-exception-2.0` | `licenses/AGPL-3.0-Font-Exception.txt` | ITC Avant Garde Gothic |
| **Z003** | `Z003-MediumItalic.otf` | `AGPL-3.0-or-later WITH Font-exception-2.0` | `licenses/AGPL-3.0-Font-Exception.txt` | ITC Zapf Chancery |

## 2. Substitutions

When a document asks for a font that is not on the device, `fonts/manifest.json` records these mappings.

### Metric-compatible substitutes (`approximate: false`)
- `Calibri` → **Carlito**
- `Cambria` → **Caladea**
- `Arial` → **Liberation Sans**
- `Times New Roman` → **Liberation Serif**
- `Courier New` → **Liberation Mono**
- `Palatino` → **P052**
- `Palatino Linotype` → **P052**
- `Century Schoolbook` → **C059**

### Approximate substitutes, not metric-compatible (`approximate: true`)
Line breaks and pagination may differ from the original font.
- `Aptos` → **Carlito**
- `Segoe UI` → **Inter**
- `Consolas` → **Liberation Mono**
- `Georgia` → **Caladea**
- `Garamond` → **P052**
- `Verdana` → **Liberation Sans**
- `Tahoma` → **Carlito**
- `Trebuchet MS` → **Inter**
- `Helvetica` → **Liberation Sans**
- `Helvetica Neue` → **Liberation Sans**
- `Bookman Old Style` → **URW Bookman**
- `Century Gothic` → **URW Gothic**
- `Comic Sans MS` → **Comic Neue**

## 3. Automated check

`python3 scripts/check_fonts.py` runs in CI. It checks that every font is listed with a non-empty license file, that family names match the manifest and do not use proprietary names, that required characters are present, and that the packaged license copies match the originals.
