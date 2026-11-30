#!/usr/bin/env python3
"""
Office Break — Shared Font Library & Tofu Guard (F6)
Verifies:
  1. fonts/manifest.json schema, file existence, and zero rogue/untracked font files in fonts/.
  2. Every manifest licenseFile exists in licenses/ and is non-empty.
  3. Internal OpenType `name` tables match manifest.family and NEVER impersonate proprietary
     Microsoft/commercial font names.
  4. Real `cmap` glyph coverage via fontTools for printable ASCII (U+0020..U+007E) and UI
     punctuation/symbols on UI roles.
  5. Alias integrity (every alias target exists in manifest, Aptos -> Carlito marked approximate).
  6. Native Rust `android_pc_suite.rs` registers all custom egui FontFamily::Name keys required
     by WordCraft, GridCraft, and DeckCraft.
  7. License copies packaged in the app match the originals.
"""
import json
import os
import sys
from pathlib import Path
from fontTools.ttLib import TTFont

ROOT = Path(__file__).resolve().parent.parent
FONTS_DIR = ROOT / "fonts"
MANIFEST_PATH = FONTS_DIR / "manifest.json"
RUST_SUITE_PATH = ROOT / "native" / "officebreak-rust" / "src" / "android_pc_suite.rs"
PACKAGED_LICENSES = ROOT / "android" / "app" / "src" / "main" / "assets" / "licenses"
AGPL_TEXT = PACKAGED_LICENSES / "AGPL-3.0.txt"

FORBIDDEN_INTERNAL_NAMES = {
    "arial",
    "aptos",
    "calibri",
    "cambria",
    "candara",
    "consolas",
    "courier new",
    "garamond",
    "georgia",
    "helvetica",
    "helvetica neue",
    "impact",
    "palatino",
    "palatino linotype",
    "segoe ui",
    "tahoma",
    "times new roman",
    "trebuchet ms",
    "verdana",
    "bookman old style",
    "century gothic",
    "comic sans ms",
}

REQUIRED_ASCII = list(range(0x20, 0x7F))
REQUIRED_UI_EXTRA = [ord(c) for c in "–—•…©®°±×÷€£¥"]

REQUIRED_RUST_FAMILIES = [
    "medium",
    "semibold",
    "bold",
    "ui",
    "ui-bold",
    "cell",
    "cell-bold",
    "cell-italic",
    "cell-bold-italic",
    "serif",
    "mono",
    "math",
    "math-italic",
    "math-bold",
]


def main() -> int:
    errors = []
    if not MANIFEST_PATH.is_file():
        print(f"FAIL: Missing {MANIFEST_PATH}")
        return 1

    manifest = json.loads(MANIFEST_PATH.read_text(encoding="utf-8"))
    fonts = manifest.get("fonts", [])
    aliases = manifest.get("aliases", [])
    if not fonts:
        errors.append("manifest.json has no fonts entries")

    manifest_files = set()
    families_present = set()
    checked_count = 0

    for entry in fonts:
        for req in ("family", "style", "weight", "file", "license", "licenseFile", "provenance", "roles", "metricCompatibleWith"):
            if req not in entry:
                errors.append(f"Font entry {entry.get('file')} missing required key '{req}'")

        fname = entry["file"]
        manifest_files.add(fname)
        families_present.add(entry["family"])

        fpath = FONTS_DIR / fname
        if not fpath.is_file():
            errors.append(f"Missing font file: fonts/{fname}")
            continue

        lic_path = ROOT / entry["licenseFile"]
        if not lic_path.is_file() or lic_path.stat().st_size == 0:
            errors.append(f"Missing or empty license file for {fname}: {entry['licenseFile']}")

        try:
            tt = TTFont(str(fpath))
            name_tbl = tt["name"]
            internal_fam = (name_tbl.getDebugName(16) or name_tbl.getDebugName(1) or "").strip()
            if not internal_fam:
                errors.append(f"{fname}: empty internal font family name")
            elif internal_fam.lower() in FORBIDDEN_INTERNAL_NAMES:
                errors.append(f"{fname}: forbidden proprietary internal family name '{internal_fam}'")
            elif internal_fam.lower() != entry["family"].lower():
                errors.append(f"{fname}: internal name '{internal_fam}' != manifest family '{entry['family']}'")

            cmap = tt.getBestCmap() or {}
            missing_ascii = [cp for cp in REQUIRED_ASCII if cp not in cmap]
            if missing_ascii:
                errors.append(f"{fname}: missing {len(missing_ascii)} printable ASCII glyphs (first: U+{missing_ascii[0]:04X})")

            roles = set(entry.get("roles", []))
            if roles & {"ui", "ui-bold", "medium", "semibold", "bold"}:
                missing_ui = [cp for cp in REQUIRED_UI_EXTRA if cp not in cmap]
                if missing_ui:
                    chars = "".join(chr(cp) for cp in missing_ui)
                    errors.append(f"{fname}: UI role font missing punctuation/symbol glyphs: {chars}")

            tt.close()
            checked_count += 1
        except Exception as exc:
            errors.append(f"{fname}: fontTools parse error: {exc}")

    # Ensure zero rogue/untracked font binaries in fonts/
    actual_font_files = {
        p.name for p in FONTS_DIR.iterdir()
        if p.is_file() and p.name != "manifest.json"
    }
    rogue = sorted(actual_font_files - manifest_files)
    if rogue:
        errors.append(f"Untracked/rogue files in fonts/: {', '.join(rogue)}")

    # Validate aliases
    aptos_found = False
    for a in aliases:
        target = a.get("to")
        if target not in families_present:
            errors.append(f"Alias '{a.get('from')}' -> '{target}' references unknown family")
        if str(a.get("from", "")).lower() == "aptos":
            aptos_found = True
            if a.get("approximate") is not True:
                errors.append("Alias 'Aptos' must have approximate: true")
    if not aptos_found:
        errors.append("Missing explicit 'Aptos' alias entry in fonts/manifest.json")

    # Validate native Rust unified egui FontDefinitions coverage
    if RUST_SUITE_PATH.is_file():
        rs = RUST_SUITE_PATH.read_text(encoding="utf-8")
        for fam in REQUIRED_RUST_FAMILIES:
            if f'FontFamily::Name("{fam}".into())' not in rs:
                errors.append(f"android_pc_suite.rs missing unified FontFamily::Name(\"{fam}\") registration")
    else:
        errors.append(f"Missing {RUST_SUITE_PATH}")

    # The license texts shipped inside the app must match the originals
    copy_list = PACKAGED_LICENSES / "copies.json"
    if not copy_list.is_file():
        errors.append(f"Missing {copy_list.relative_to(ROOT)}")
    else:
        for source, packaged in json.loads(copy_list.read_text(encoding="utf-8")).items():
            original, copy = ROOT / source, PACKAGED_LICENSES / packaged
            if not copy.is_file():
                errors.append(f"Packaged license missing: {packaged}")
            elif original.read_text(encoding="utf-8") != copy.read_text(encoding="utf-8"):
                errors.append(f"Packaged license {packaged} differs from {source}; copy it again")

    if any(e.get("license", "").startswith("AGPL") for e in fonts) and not AGPL_TEXT.is_file():
        print(
            "::warning::AGPL fonts are bundled without the license text. Save "
            "https://www.gnu.org/licenses/agpl-3.0.txt as "
            f"{AGPL_TEXT.relative_to(ROOT).as_posix()}"
        )

    if errors:
        print("FONT CHECK FAILED:")
        for e in errors:
            print("  -", e)
        return 1

    print(json.dumps({
        "suite": "OfficeBreak_Font_Audit",
        "status": "PASS",
        "fontsChecked": checked_count,
        "families": sorted(families_present),
        "aliasesChecked": len(aliases),
        "rustFamiliesVerified": len(REQUIRED_RUST_FAMILIES),
    }, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
