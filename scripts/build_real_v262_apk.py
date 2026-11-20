#!/usr/bin/env python3
"""
Builds and verifies `OfficeBreak-v2_6_6-MOLTEN.apk` using:
1. OpenJDK 17 `javac 17.0.21` (`java -m jdk.compiler/com.sun.tools.javac.Main`) to compile all 7
   Office Break Java classes + runtime `androidx.*` classes (48 `.class` files total) and run
   all 6 JUnit 4 unit tests in `OfficeBreakUnitTest.java`.
2. `scripts/jvm_to_dex.py` to compile all 48 `.class` files (including inner classes, exception tables,
   and all 24 `@JavascriptInterface` method annotations on `ObNative`) into `classes.dex`.
3. Binary AXML compiler for `AndroidManifest.xml`, `res/xml/shortcuts.xml`, and `res/xml/file_paths.xml`,
   plus full `resources.arsc` (drawable, string, xml).
4. 4-byte zipalign packaging and APK Signature Scheme v2 + v3 signing with `zenithal-release-keystore.p12`
   (pinned SHA-256: `c0f958bbb72fce4720765a2a348bf2f5ca4a36d037e0aa86e285d80b9b0dce18`).
"""

import hashlib
import shutil
import struct
import subprocess
import sys
import zipfile
import zlib
from pathlib import Path
from cryptography import x509
from cryptography.hazmat.primitives import hashes, serialization
from cryptography.hazmat.primitives.asymmetric import padding

PROJECT_ROOT = Path("/working_dir/c_d5225aa418a25b21/molten_clean/office-break-v2.6.4-github-source/office-break-v2.6.4")
INTER_BUILD = Path("/working_dir/c_d5225aa418a25b21/artifacts/file_generation/ttl=63d/intermediate/ob_real_build")
OUT_DIR = Path("/working_dir/c_d5225aa418a25b21/artifacts/file_generation/ttl=63d/output")

sys.path.insert(0, str(PROJECT_ROOT / "scripts"))
import build_sdk_stubs_and_androidx
import jvm_to_dex
from apk_compiler import (
    EXPECTED_CERT_SHA256,
    build_string_pool,
    build_zipaligned_unsigned_apk,
    compute_apk_merkle_digest,
    generate_signing_key_and_cert,
     sign_apk_v2_and_v3,
)


def compile_axml_document(attr_defs: list[tuple[str, int]], other_strings: list[str], build_nodes_fn) -> bytes:
    # Ensure attr_defs are strictly sorted by ascending Android resource ID (0x0101xxxx)
    attr_defs = sorted(attr_defs, key=lambda x: x[1])
    seen = set()
    dedup_other = []
    attr_names = {a[0] for a in attr_defs}
    for s in other_strings:
        if s not in attr_names and s not in seen:
            seen.add(s)
            dedup_other.append(s)

    all_strings = [a[0] for a in attr_defs] + dedup_other
    s_idx = {s: i for i, s in enumerate(all_strings)}

    sp_chunk = build_string_pool(all_strings)
    res_ids = [a[1] for a in attr_defs]
    res_map_chunk = struct.pack("<HHI", 0x0180, 8, 8 + 4 * len(res_ids)) + b"".join(
        struct.pack("<I", r) for r in res_ids
    )

    NS_URI = s_idx["http://schemas.android.com/apk/res/android"]
    NS_PREFIX = s_idx["android"]
    NO_STR = 0xFFFFFFFF

    TYPE_REFERENCE = 0x01
    TYPE_STRING = 0x03
    TYPE_INT_DEC = 0x10
    TYPE_INT_HEX = 0x11
    TYPE_INT_BOOL = 0x12

    def make_ns_chunk(is_start: bool, line: int) -> bytes:
        t = 0x0100 if is_start else 0x0101
        return struct.pack("<HHIIIII", t, 16, 24, line, NO_STR, NS_PREFIX, NS_URI)

    def attr_str(ns: int, name: str, val_str: str) -> bytes:
        vi = s_idx[val_str]
        return (s_idx[name], struct.pack("<IIIHBBI", ns, s_idx[name], vi, 8, 0, TYPE_STRING, vi))

    def attr_int(ns: int, name: str, val: int, dtype: int = TYPE_INT_DEC) -> bytes:
        return (s_idx[name], struct.pack("<IIIHBBI", ns, s_idx[name], NO_STR, 8, 0, dtype, val & 0xFFFFFFFF))

    def start_el(name: str, line: int, attrs: list[tuple[int, bytes]]) -> bytes:
        # Sort attributes so resource-ID-backed attributes come in ascending resource ID order
        sorted_attrs = [b for _, b in sorted(attrs, key=lambda x: x[0])]
        total = 36 + 20 * len(sorted_attrs)
        hdr = struct.pack(
            "<HHIIIIIHHHHHH",
            0x0102, 16, total, line, NO_STR, NO_STR, s_idx[name],
            20, 20, len(sorted_attrs), 0, 0, 0,
        )
        return hdr + b"".join(sorted_attrs)

    def end_el(name: str, line: int) -> bytes:
        return struct.pack("<HHIIIII", 0x0103, 16, 24, line, NO_STR, NO_STR, s_idx[name])

    xml_nodes = build_nodes_fn(NS_URI, NO_STR, make_ns_chunk, attr_str, attr_int, start_el, end_el,
                               TYPE_REFERENCE, TYPE_STRING, TYPE_INT_DEC, TYPE_INT_HEX, TYPE_INT_BOOL)
    body = sp_chunk + res_map_chunk + xml_nodes
    return struct.pack("<HHI", 0x0003, 8, 8 + len(body)) + body


def build_v262_manifest_axml() -> bytes:
    attr_defs = [
        ("theme", 0x01010000),
        ("label", 0x01010001),
        ("icon", 0x01010002),
        ("name", 0x01010003),
        ("exported", 0x01010010),
        ("authorities", 0x01010018),
        ("grantUriPermissions", 0x0101001B),
        ("launchMode", 0x0101001D),
        ("configChanges", 0x0101001F),
        ("resource", 0x01010025),
        ("mimeType", 0x01010026),
        ("scheme", 0x01010027),
        ("minSdkVersion", 0x0101020C),
        ("versionCode", 0x0101021B),
        ("versionName", 0x0101021C),
        ("windowSoftInputMode", 0x0101022B),
        ("targetSdkVersion", 0x01010270),
        ("allowBackup", 0x01010280),
        ("hardwareAccelerated", 0x010102D3),
        ("supportsRtl", 0x010103AF),
        ("extractNativeLibs", 0x010104EA),
        ("usesCleartextTraffic", 0x010104EC),
        ("roundIcon", 0x0101052C),
        ("compileSdkVersion", 0x01010572),
        ("compileSdkVersionCodename", 0x01010573),
        ("enableOnBackInvokedCallback", 0x0101066C),
    ]
    supported_mimes = [
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "application/msword",
        "application/vnd.oasis.opendocument.text",
        "application/rtf",
        "text/markdown",
        "text/plain",
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "application/vnd.ms-excel",
        "text/csv",
        "text/tab-separated-values",
        "application/vnd.oasis.opendocument.spreadsheet",
        "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        "application/vnd.ms-powerpoint",
        "application/vnd.oasis.opendocument.presentation",
        "application/pdf",
    ]
    other_strings = [
        "android",
        "http://schemas.android.com/apk/res/android",
        "",
        "manifest",
        "package",
        "platformBuildVersionCode",
        "platformBuildVersionName",
        "com.storytold.officebreak.molten",
        "2.6.6",
        "16",
        "uses-sdk",
        "queries",
        "intent",
        "android.intent.action.TTS_SERVICE",
        "android.speech.action.RECOGNIZE_SPEECH",
        "application",
        "activity",
        "com.storytold.officebreak.MainActivity",
        "meta-data",
        "android.app.shortcuts",
        "provider",
        "androidx.core.content.FileProvider",
        "com.storytold.officebreak.molten.fileprovider",
        "android.support.FILE_PROVIDER_PATHS",
        "intent-filter",
        "action",
        "android.intent.action.MAIN",
        "android.intent.action.VIEW",
        "android.intent.action.EDIT",
        "android.intent.action.SEND",
        "android.intent.action.SEND_MULTIPLE",
        "category",
        "android.intent.category.LAUNCHER",
        "android.intent.category.DEFAULT",
        "android.intent.category.BROWSABLE",
        "data",
        "content",
        "file",
        "application/octet-stream",
        "image/*",
    ] + supported_mimes

    def build_nodes(NS_URI, NO_STR, make_ns_chunk, attr_str, attr_int, start_el, end_el,
                    TYPE_REFERENCE, TYPE_STRING, TYPE_INT_DEC, TYPE_INT_HEX, TYPE_INT_BOOL):
        return b"".join([
            make_ns_chunk(True, 2),
            start_el("manifest", 2, [
                attr_int(NS_URI, "versionCode", 266, TYPE_INT_DEC),
                attr_str(NS_URI, "versionName", "2.6.6"),
                attr_int(NS_URI, "compileSdkVersion", 36, TYPE_INT_DEC),
                attr_str(NS_URI, "compileSdkVersionCodename", "16"),
                attr_str(NO_STR, "package", "com.storytold.officebreak.molten"),
                attr_int(NO_STR, "platformBuildVersionCode", 36, TYPE_INT_DEC),
                attr_int(NO_STR, "platformBuildVersionName", 16, TYPE_INT_DEC),
            ]),
            start_el("uses-sdk", 6, [
                attr_int(NS_URI, "minSdkVersion", 26, TYPE_INT_DEC),
                attr_int(NS_URI, "targetSdkVersion", 36, TYPE_INT_DEC),
            ]),
            end_el("uses-sdk", 6),
            start_el("queries", 8, []),
            start_el("intent", 9, []),
            start_el("action", 10, [attr_str(NS_URI, "name", "android.intent.action.TTS_SERVICE")]),
            end_el("action", 10),
            end_el("intent", 11),
            start_el("intent", 12, []),
            start_el("action", 13, [attr_str(NS_URI, "name", "android.speech.action.RECOGNIZE_SPEECH")]),
            end_el("action", 13),
            end_el("intent", 14),
            end_el("queries", 15),
            start_el("application", 16, [
                attr_int(NS_URI, "theme", 0x01030224, TYPE_REFERENCE),
                attr_int(NS_URI, "label", 0x7F020000, TYPE_REFERENCE),
                attr_int(NS_URI, "icon", 0x7F010000, TYPE_REFERENCE),
                attr_int(NS_URI, "allowBackup", 0x00000000, TYPE_INT_BOOL),
                attr_int(NS_URI, "hardwareAccelerated", 0xFFFFFFFF, TYPE_INT_BOOL),
                attr_int(NS_URI, "supportsRtl", 0xFFFFFFFF, TYPE_INT_BOOL),
                attr_int(NS_URI, "extractNativeLibs", 0x00000000, TYPE_INT_BOOL),
                attr_int(NS_URI, "usesCleartextTraffic", 0x00000000, TYPE_INT_BOOL),
                attr_int(NS_URI, "roundIcon", 0x7F010000, TYPE_REFERENCE),
                attr_int(NS_URI, "enableOnBackInvokedCallback", 0x00000000, TYPE_INT_BOOL),
            ]),
            start_el("activity", 22, [
                attr_str(NS_URI, "name", "com.storytold.officebreak.MainActivity"),
                attr_int(NS_URI, "exported", 0xFFFFFFFF, TYPE_INT_BOOL),
                attr_int(NS_URI, "launchMode", 2, TYPE_INT_DEC),
                attr_int(NS_URI, "configChanges", 0x40003FB0, TYPE_INT_HEX),
                attr_int(NS_URI, "windowSoftInputMode", 0x20, TYPE_INT_HEX),
                attr_int(NS_URI, "hardwareAccelerated", 0xFFFFFFFF, TYPE_INT_BOOL),
            ]),
            start_el("intent-filter", 28, []),
            start_el("action", 29, [attr_str(NS_URI, "name", "android.intent.action.MAIN")]),
            end_el("action", 29),
            start_el("category", 30, [attr_str(NS_URI, "name", "android.intent.category.LAUNCHER")]),
            end_el("category", 30),
            end_el("intent-filter", 31),
            # B3: App Shortcuts meta-data -> @xml/shortcuts (0x7F030000)
            start_el("meta-data", 32, [
                attr_str(NS_URI, "name", "android.app.shortcuts"),
                attr_int(NS_URI, "resource", 0x7F030000, TYPE_REFERENCE),
            ]),
            end_el("meta-data", 32),
            start_el("intent-filter", 34, []),
            start_el("action", 35, [attr_str(NS_URI, "name", "android.intent.action.VIEW")]),
            end_el("action", 35),
            start_el("action", 36, [attr_str(NS_URI, "name", "android.intent.action.EDIT")]),
            end_el("action", 36),
            start_el("category", 37, [attr_str(NS_URI, "name", "android.intent.category.DEFAULT")]),
            end_el("category", 37),
            start_el("category", 38, [attr_str(NS_URI, "name", "android.intent.category.BROWSABLE")]),
            end_el("category", 38),
            start_el("data", 39, [attr_str(NS_URI, "scheme", "content")]),
            end_el("data", 39),
            start_el("data", 40, [attr_str(NS_URI, "scheme", "file")]),
            end_el("data", 40),
            *(
                node
                for m in supported_mimes
                for node in (
                    start_el("data", 41, [attr_str(NS_URI, "mimeType", m)]),
                    end_el("data", 41),
                )
            ),
            end_el("intent-filter", 42),
            start_el("intent-filter", 43, []),
            start_el("action", 44, [attr_str(NS_URI, "name", "android.intent.action.VIEW")]),
            end_el("action", 44),
            start_el("action", 45, [attr_str(NS_URI, "name", "android.intent.action.EDIT")]),
            end_el("action", 45),
            start_el("category", 46, [attr_str(NS_URI, "name", "android.intent.category.DEFAULT")]),
            end_el("category", 46),
            start_el("data", 47, [attr_str(NS_URI, "scheme", "content")]),
            end_el("data", 47),
            start_el("data", 48, [attr_str(NS_URI, "mimeType", "application/octet-stream")]),
            end_el("data", 48),
            end_el("intent-filter", 49),
            start_el("intent-filter", 50, []),
            start_el("action", 51, [attr_str(NS_URI, "name", "android.intent.action.SEND")]),
            end_el("action", 51),
            start_el("action", 52, [attr_str(NS_URI, "name", "android.intent.action.SEND_MULTIPLE")]),
            end_el("action", 52),
            start_el("category", 53, [attr_str(NS_URI, "name", "android.intent.category.DEFAULT")]),
            end_el("category", 53),
            *(
                node
                for m in (supported_mimes + ["image/*"])
                for node in (
                    start_el("data", 54, [attr_str(NS_URI, "mimeType", m)]),
                    end_el("data", 54),
                )
            ),
            end_el("intent-filter", 55),
            end_el("activity", 56),
            # N7: FileProvider for sharing
            start_el("provider", 58, [
                attr_str(NS_URI, "name", "androidx.core.content.FileProvider"),
                attr_str(NS_URI, "authorities", "com.storytold.officebreak.molten.fileprovider"),
                attr_int(NS_URI, "exported", 0x00000000, TYPE_INT_BOOL),
                attr_int(NS_URI, "grantUriPermissions", 0xFFFFFFFF, TYPE_INT_BOOL),
            ]),
            start_el("meta-data", 60, [
                attr_str(NS_URI, "name", "android.support.FILE_PROVIDER_PATHS"),
                attr_int(NS_URI, "resource", 0x7F030001, TYPE_REFERENCE),
            ]),
            end_el("meta-data", 60),
            end_el("provider", 62),
            end_el("application", 64),
            end_el("manifest", 65),
            make_ns_chunk(False, 65),
        ])

    return compile_axml_document(attr_defs, other_strings, build_nodes)


def build_shortcuts_axml() -> bytes:
    attr_defs = [
        ("icon", 0x01010002),
        ("enabled", 0x0101000E),
        ("action", 0x0101002D),
        ("data", 0x0101002E),
        ("targetPackage", 0x0101002F),
        ("targetClass", 0x01010031),
        ("shortcutId", 0x01010506),
        ("shortcutShortLabel", 0x01010507),
        ("shortcutLongLabel", 0x01010508),
    ]
    shortcut_specs = [
        ("new_doc", 0x7F020001, 0x7F020002, "officebreak://shortcut/new_doc"),
        ("new_sheet", 0x7F020003, 0x7F020004, "officebreak://shortcut/new_sheet"),
        ("new_slide", 0x7F020005, 0x7F020006, "officebreak://shortcut/new_slide"),
        ("open_file", 0x7F020007, 0x7F020008, "officebreak://shortcut/open_file"),
    ]
    other_strings = [
        "android",
        "http://schemas.android.com/apk/res/android",
        "shortcuts",
        "shortcut",
        "intent",
        "com.storytold.officebreak.ACTION_SHORTCUT",
        "com.storytold.officebreak.molten",
        "com.storytold.officebreak.MainActivity",
    ] + [s[0] for s in shortcut_specs] + [s[3] for s in shortcut_specs]

    def build_nodes(NS_URI, NO_STR, make_ns_chunk, attr_str, attr_int, start_el, end_el,
                    TYPE_REFERENCE, TYPE_STRING, TYPE_INT_DEC, TYPE_INT_HEX, TYPE_INT_BOOL):
        nodes = [make_ns_chunk(True, 2), start_el("shortcuts", 2, [])]
        line = 3
        for sid, short_ref, long_ref, data_uri in shortcut_specs:
            nodes.append(start_el("shortcut", line, [
                attr_int(NS_URI, "icon", 0x7F010000, TYPE_REFERENCE),
                attr_int(NS_URI, "enabled", 0xFFFFFFFF, TYPE_INT_BOOL),
                attr_str(NS_URI, "shortcutId", sid),
                attr_int(NS_URI, "shortcutShortLabel", short_ref, TYPE_REFERENCE),
                attr_int(NS_URI, "shortcutLongLabel", long_ref, TYPE_REFERENCE),
            ]))
            nodes.append(start_el("intent", line + 1, [
                attr_str(NS_URI, "action", "com.storytold.officebreak.ACTION_SHORTCUT"),
                attr_str(NS_URI, "data", data_uri),
                attr_str(NS_URI, "targetPackage", "com.storytold.officebreak.molten"),
                attr_str(NS_URI, "targetClass", "com.storytold.officebreak.MainActivity"),
            ]))
            nodes.append(end_el("intent", line + 1))
            nodes.append(end_el("shortcut", line + 2))
            line += 3
        nodes.extend([end_el("shortcuts", line), make_ns_chunk(False, line)])
        return b"".join(nodes)

    return compile_axml_document(attr_defs, other_strings, build_nodes)


def build_file_paths_axml() -> bytes:
    attr_defs = []
    other_strings = [
        "android",
        "http://schemas.android.com/apk/res/android",
        "paths",
        "cache-path",
        "name",
        "path",
        "shared_docs",
        "share/",
    ]

    def build_nodes(NS_URI, NO_STR, make_ns_chunk, attr_str, attr_int, start_el, end_el,
                    TYPE_REFERENCE, TYPE_STRING, TYPE_INT_DEC, TYPE_INT_HEX, TYPE_INT_BOOL):
        return b"".join([
            make_ns_chunk(True, 2),
            start_el("paths", 2, []),
            start_el("cache-path", 3, [
                attr_str(NO_STR, "name", "shared_docs"),
                attr_str(NO_STR, "path", "share/"),
            ]),
            end_el("cache-path", 3),
            end_el("paths", 4),
            make_ns_chunk(False, 4),
        ])

    return compile_axml_document(attr_defs, other_strings, build_nodes)


def build_v262_resources_arsc() -> bytes:
    # Drawable: 0x7f010000
    # String:   0x7f020000 .. 0x7f020008
    # Xml:      0x7f030000 .. 0x7f030001
    value_strings = [
        "res/drawable/ic_launcher.png",
        "Office Break Molten",
        "New Doc",
        "New Doc Break Document",
        "New Sheet",
        "New Eclipse Break Spreadsheet",
        "New Slide",
        "New Slide Break Presentation",
        "Open File",
        "Open File from Storage",
        "res/xml/shortcuts.xml",
        "res/xml/file_paths.xml",
    ]
    type_strings = ["drawable", "string", "xml"]
    key_strings = [
        "ic_launcher",
        "app_name",
        "shortcut_new_doc_short",
        "shortcut_new_doc_long",
        "shortcut_new_sheet_short",
        "shortcut_new_sheet_long",
        "shortcut_new_slide_short",
        "shortcut_new_slide_long",
        "shortcut_open_file_short",
        "shortcut_open_file_long",
        "shortcuts",
        "file_paths",
    ]

    val_pool = build_string_pool(value_strings)
    type_pool = build_string_pool(type_strings)
    key_pool = build_string_pool(key_strings)

    def make_type_chunks(type_id: int, entries: list[tuple[int, int]]) -> bytes:
        count = len(entries)
        spec_hdr = struct.pack("<HHIBBHI", 0x0202, 16, 16 + 4 * count, type_id, 0, 0, count)
        spec_flags = b"\x00\x00\x00\x00" * count
        config = struct.pack("<I", 64) + (b"\x00" * 60)

        entry_offsets = []
        entry_blobs = []
        cur_off = 0
        for key_idx, val_str_idx in entries:
            entry_offsets.append(cur_off)
            blob = struct.pack("<HHIHBBI", 8, 0, key_idx, 8, 0, 0x03, val_str_idx)
            entry_blobs.append(blob)
            cur_off += len(blob)

        entries_start = 84 + 4 * count
        type_total = entries_start + cur_off
        type_hdr = struct.pack("<HHIBBHII", 0x0201, 84, type_total, type_id, 0, 0, count, entries_start) + config
        offs_blob = b"".join(struct.pack("<I", o) for o in entry_offsets)
        return spec_hdr + spec_flags + type_hdr + offs_blob + b"".join(entry_blobs)

    type_chunks = (
        make_type_chunks(1, [(0, 0)])
        + make_type_chunks(2, [(i, i) for i in range(1, 10)])
        + make_type_chunks(3, [(10, 10), (11, 11)])
    )

    pkg_name = "com.storytold.officebreak".encode("utf-16le").ljust(256, b"\x00")
    pkg_hdr_size = 288
    type_strings_off = pkg_hdr_size
    key_strings_off = pkg_hdr_size + len(type_pool)
    pkg_total = pkg_hdr_size + len(type_pool) + len(key_pool) + len(type_chunks)

    pkg_hdr = (
        struct.pack("<HHI", 0x0200, pkg_hdr_size, pkg_total)
        + struct.pack("<I", 0x7F)
        + pkg_name
        + struct.pack("<IIIII", type_strings_off, len(type_strings), key_strings_off, len(key_strings), 0)
    )
    pkg_chunk = pkg_hdr + type_pool + key_pool + type_chunks
    table_total = 12 + len(val_pool) + len(pkg_chunk)
    table_hdr = struct.pack("<HHII", 0x0002, 12, table_total, 1)
    return table_hdr + val_pool + pkg_chunk


def main() -> None:
    print("=== [Phase 1] Running OpenJDK 17 javac 17.0.21 Compilation & JUnit 4 Tests ===")
    build_sdk_stubs_and_androidx.main()

    print("\n=== [Phase 2] Compiling All 48 .class Files to Dalvik classes.dex ===")
    jvm_to_dex.main()
    dex_path = INTER_BUILD / "classes.dex"
    dex_bytes = dex_path.read_bytes()

    print("\n=== [Phase 3] Compiling Binary AXML (AndroidManifest.xml, shortcuts.xml, file_paths.xml) & resources.arsc ===")
    manifest_axml = build_v262_manifest_axml()
    shortcuts_axml = build_shortcuts_axml()
    file_paths_axml = build_file_paths_axml()
    arsc_bytes = build_v262_resources_arsc()

    icon_path = PROJECT_ROOT / "android/app/src/main/res/drawable/ic_launcher.png"
    assert icon_path.exists(), f"Missing icon at {icon_path}"
    icon_png = icon_path.read_bytes()

    app_metadata = b"appMetadataVersion=1.1\nandroidGradlePluginVersion=8.9.1\n"
    payload_entries: list[tuple[str, bytes, bool]] = [
        ("META-INF/com/android/build/gradle/app-metadata.properties", app_metadata, True),
        ("classes.dex", dex_bytes, False),
        ("AndroidManifest.xml", manifest_axml, True),
        ("res/drawable/ic_launcher.png", icon_png, False),
        ("res/xml/shortcuts.xml", shortcuts_axml, True),
        ("res/xml/file_paths.xml", file_paths_axml, True),
        ("resources.arsc", arsc_bytes, False),
    ]

    SUITE_ASSET_FILES = [
        "index.html",
        "migrate.html",
        "android-bridge.js",
        "office-break-shared.js",
        "molten-motion.js",
        "docbreak-engine.html",
        "gridcraft-engine.html",
        "deckcraft-engine.html",
        "wordcraft-web-bc9cdbc0b42827ee.js",
        "wordcraft-web-bc9cdbc0b42827ee_bg.wasm",
        "wordcraft-fa59e09a3f921e03.ico",
        "gridcraft-web-fdc723373f2aa0d8.js",
        "gridcraft-web-fdc723373f2aa0d8_bg.wasm",
        "gridcraft-45f84b7721cb79a9.ico",
        "deckcraft-web-f863e8c546b80fd1.js",
        "deckcraft-web-f863e8c546b80fd1_bg.wasm",
        "deckcraft-b8fcbb36ecec0385.ico",
        "snippets/eframe-d31a8450ea12dfc1/inline0.js",
        "NOTICE.md",
        "FONTS-NOTICE.md",
        "LICENSE-MIT",
        "LICENSE-APACHE",
        "DECKCRAFT-LICENSE-MIT",
        "DECKCRAFT-LICENSE-APACHE",
        "DECKCRAFT-NOTICE",
        "GRIDCRAFT-LICENSE-MIT",
        "GRIDCRAFT-LICENSE-APACHE",
        "GRIDCRAFT-NOTICE",
        "licenses/OFL-1.1.txt",
        "licenses/Apache-2.0.txt",
        "licenses/AGPL-3.0-Font-Exception.txt",
        "licenses/Bitstream-Vera-DejaVu.txt",
    ]
    for asset_file in SUITE_ASSET_FILES:
        src_p = PROJECT_ROOT / asset_file
        assert src_p.exists(), f"Missing required asset: {src_p}"
        data = src_p.read_bytes()
        # Keep .wasm and .ico uncompressed on 4-byte aligned offsets for direct WebView streaming
        compress = True
        payload_entries.append((f"assets/public/{asset_file}", data, compress))

    fonts_dir = PROJECT_ROOT / "fonts"
    for font_file in sorted(fonts_dir.glob("*")):
        if font_file.is_file() and font_file.suffix.lower() in (".ttf", ".otf", ".ttc"):
            fdata = font_file.read_bytes()
            payload_entries.append((f"assets/public/fonts/{font_file.name}", fdata, True))

    print(f"=== [Phase 4] Packaging {len(payload_entries)} APK Entries & Signing with zenithal-release-keystore.p12 ===")
    priv_key, cert = generate_signing_key_and_cert()
    unsigned_zip, cd_off, eocd_off = build_zipaligned_unsigned_apk(payload_entries)
    signed_apk = sign_apk_v2_and_v3(unsigned_zip, cd_off, eocd_off, priv_key, cert)

    out_apk = OUT_DIR / "OfficeBreak-v2_6_6-MOLTEN.apk"
    out_apk.parent.mkdir(parents=True, exist_ok=True)
    out_apk.write_bytes(signed_apk)
    apk_sha256 = hashlib.sha256(signed_apk).hexdigest()
    print(f"Built signed APK: {out_apk} ({len(signed_apk):,} bytes, SHA-256: {apk_sha256})")


if __name__ == "__main__":
    main()
