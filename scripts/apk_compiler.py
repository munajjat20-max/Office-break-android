#!/usr/bin/env python3
"""
DEPRECATED OFFLINE FALLBACK APK COMPILER (`scripts/apk_compiler.py`)
Use the standard Gradle build (`cd android && ./gradlew assembleRelease`) or GitHub Actions CI
(`.github/workflows/build.yml`) for full AndroidX / ObNative builds.

This fallback script packages the Track C hand-assembled DEX with fixes for:
- D1: 512 MB read buffer ceiling (0x20000000) instead of 32 MB truncation
- D3: ContentResolver.openOutputStream(uri, "wt") explicit truncation mode
- D4: MainActivity.onNewIntent(Intent) for singleTask second-file Open With routing
- D6: enableOnBackInvokedCallback="false" on <application> so onBackPressed() fires on Android 16
- D10 / N1: allowBackup="false", usesCleartextTraffic="false", extractNativeLibs="false",
  configChanges=0x40003FB0 (includes density|fontScale|layoutDirection|navigation), and <queries>
- N14: WebSettings hardening (setAllowContentAccess(false), setMixedContentMode(1),
  setSupportZoom(false), setBuiltInZoomControls(false))
"""

import base64
import datetime
import hashlib
import shutil
import struct
import subprocess
import sys
import tempfile
import zlib
from pathlib import Path
from PIL import Image
from cryptography import x509
from cryptography.hazmat.primitives import hashes, serialization
from cryptography.hazmat.primitives.asymmetric import padding, rsa
from cryptography.x509.oid import NameOID


def build_string_pool(strings: list[str]) -> bytes:
    encoded = []
    for s in strings:
        u16 = s.encode("utf-16le")
        char_len = len(s)
        encoded.append(struct.pack("<H", char_len) + u16 + b"\x00\x00")

    offsets = []
    cur = 0
    for b in encoded:
        offsets.append(cur)
        cur += len(b)

    strings_blob = b"".join(encoded)
    while len(strings_blob) % 4 != 0:
        strings_blob += b"\x00"

    header_size = 28
    strings_start = header_size + 4 * len(strings)
    total_size = strings_start + len(strings_blob)

    hdr = struct.pack(
        "<HHIIIIII",
        0x0001,
        header_size,
        total_size,
        len(strings),
        0,
        0,
        strings_start,
        0,
    )
    offs_blob = b"".join(struct.pack("<I", o) for o in offsets)
    chunk = hdr + offs_blob + strings_blob
    assert len(chunk) == total_size
    return chunk


def build_axml_manifest() -> bytes:
    # Strictly sorted by ascending Android resource ID (0x0101xxxx)
    attr_defs = [
        ("theme", 0x01010000),
        ("label", 0x01010001),
        ("icon", 0x01010002),
        ("name", 0x01010003),
        ("exported", 0x01010010),
        ("launchMode", 0x0101001D),
        ("configChanges", 0x0101001F),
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
        "com.storytold.officebreak",
        "2.6.2",
        "16",
        "uses-sdk",
        "queries",
        "intent",
        "android.intent.action.TTS_SERVICE",
        "android.speech.action.RECOGNIZE_SPEECH",
        "application",
        "Office Break",
        "activity",
        "com.storytold.officebreak.MainActivity",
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
    all_strings = [a[0] for a in attr_defs] + other_strings
    s_idx = {s: i for i, s in enumerate(all_strings)}

    sp_chunk = build_string_pool(all_strings)
    res_ids = [a[1] for a in attr_defs]
    res_map_chunk = struct.pack("<HHI", 0x0180, 8, 8 + 4 * len(res_ids)) + b"".join(
        struct.pack("<I", r) for r in res_ids
    )

    NS_URI = s_idx["http://schemas.android.com/apk/res/android"]
    NS_PREFIX = s_idx["android"]
    NO_STR = 0xFFFFFFFF

    def make_ns_chunk(is_start: bool, line: int) -> bytes:
        t = 0x0100 if is_start else 0x0101
        c = struct.pack("<HHIIIII", t, 16, 24, line, NO_STR, NS_PREFIX, NS_URI)
        assert len(c) == 24
        return c

    TYPE_STRING = 0x03
    TYPE_INT_DEC = 0x10
    TYPE_INT_HEX = 0x11
    TYPE_INT_BOOL = 0x12
    TYPE_REFERENCE = 0x01

    def attr_str(ns: int, name: str, val_str: str) -> bytes:
        vi = s_idx[val_str]
        a = struct.pack("<IIIHBBI", ns, s_idx[name], vi, 8, 0, TYPE_STRING, vi)
        assert len(a) == 20
        return a

    def attr_int(ns: int, name: str, val: int, dtype: int = TYPE_INT_DEC) -> bytes:
        a = struct.pack("<IIIHBBI", ns, s_idx[name], NO_STR, 8, 0, dtype, val & 0xFFFFFFFF)
        assert len(a) == 20
        return a

    def start_el(name: str, line: int, attrs: list[bytes]) -> bytes:
        total = 36 + 20 * len(attrs)
        hdr = struct.pack(
            "<HHIIIIIHHHHHH",
            0x0102,
            16,
            total,
            line,
            NO_STR,
            NO_STR,
            s_idx[name],
            20,
            20,
            len(attrs),
            0,
            0,
            0,
        )
        assert len(hdr) == 36
        chunk = hdr + b"".join(attrs)
        assert len(chunk) == total
        return chunk

    def end_element(name: str, line: int) -> bytes:
        c = struct.pack("<HHIIIII", 0x0103, 16, 24, line, NO_STR, NO_STR, s_idx[name])
        assert len(c) == 24
        return c

    # D6: enableOnBackInvokedCallback=0x00000000 (false) in Track C so Android 16 dispatches onBackPressed()
    # D10: configChanges=0x40003FB0 (keyboard|keyboardHidden|navigation|orientation|screenLayout|uiMode|screenSize|smallestScreenSize|density|layoutDirection|fontScale)
    xml_nodes = b"".join([
        make_ns_chunk(True, 2),
        start_el(
            "manifest",
            2,
            [
                attr_int(NS_URI, "versionCode", 262, TYPE_INT_DEC),
                attr_str(NS_URI, "versionName", "2.6.2"),
                attr_int(NS_URI, "compileSdkVersion", 36, TYPE_INT_DEC),
                attr_str(NS_URI, "compileSdkVersionCodename", "16"),
                attr_str(NO_STR, "package", "com.storytold.officebreak"),
                attr_int(NO_STR, "platformBuildVersionCode", 36, TYPE_INT_DEC),
                attr_int(NO_STR, "platformBuildVersionName", 16, TYPE_INT_DEC),
            ],
        ),
        start_el(
            "uses-sdk",
            6,
            [
                attr_int(NS_URI, "minSdkVersion", 29, TYPE_INT_DEC),
                attr_int(NS_URI, "targetSdkVersion", 36, TYPE_INT_DEC),
            ],
        ),
        end_element("uses-sdk", 6),
        # D10 / N1: <queries> for TTS_SERVICE and RECOGNIZE_SPEECH
        start_el("queries", 8, []),
        start_el("intent", 9, []),
        start_el("action", 10, [attr_str(NS_URI, "name", "android.intent.action.TTS_SERVICE")]),
        end_element("action", 10),
        end_element("intent", 11),
        start_el("intent", 12, []),
        start_el("action", 13, [attr_str(NS_URI, "name", "android.speech.action.RECOGNIZE_SPEECH")]),
        end_element("action", 13),
        end_element("intent", 14),
        end_element("queries", 15),
        start_el(
            "application",
            16,
            [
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
            ],
        ),
        start_el(
            "activity",
            22,
            [
                attr_str(NS_URI, "name", "com.storytold.officebreak.MainActivity"),
                attr_int(NS_URI, "exported", 0xFFFFFFFF, TYPE_INT_BOOL),
                attr_int(NS_URI, "launchMode", 2, TYPE_INT_DEC),
                attr_int(NS_URI, "configChanges", 0x40003FB0, TYPE_INT_HEX),
                attr_int(NS_URI, "windowSoftInputMode", 0x20, TYPE_INT_HEX),
                attr_int(NS_URI, "hardwareAccelerated", 0xFFFFFFFF, TYPE_INT_BOOL),
            ],
        ),
        start_el("intent-filter", 28, []),
        start_el("action", 29, [attr_str(NS_URI, "name", "android.intent.action.MAIN")]),
        end_element("action", 29),
        start_el("category", 30, [attr_str(NS_URI, "name", "android.intent.category.LAUNCHER")]),
        end_element("category", 30),
        end_element("intent-filter", 31),
        start_el("intent-filter", 32, []),
        start_el("action", 33, [attr_str(NS_URI, "name", "android.intent.action.VIEW")]),
        end_element("action", 33),
        start_el("action", 34, [attr_str(NS_URI, "name", "android.intent.action.EDIT")]),
        end_element("action", 34),
        start_el("category", 35, [attr_str(NS_URI, "name", "android.intent.category.DEFAULT")]),
        end_element("category", 35),
        start_el("category", 36, [attr_str(NS_URI, "name", "android.intent.category.BROWSABLE")]),
        end_element("category", 36),
        start_el("data", 37, [attr_str(NS_URI, "scheme", "content")]),
        end_element("data", 37),
        start_el("data", 38, [attr_str(NS_URI, "scheme", "file")]),
        end_element("data", 38),
        *(
            node
            for m in supported_mimes
            for node in (
                start_el("data", 39, [attr_str(NS_URI, "mimeType", m)]),
                end_element("data", 39),
            )
        ),
        end_element("intent-filter", 40),
        # Content octet-stream fallback filter (N1)
        start_el("intent-filter", 41, []),
        start_el("action", 42, [attr_str(NS_URI, "name", "android.intent.action.VIEW")]),
        end_element("action", 42),
        start_el("action", 43, [attr_str(NS_URI, "name", "android.intent.action.EDIT")]),
        end_element("action", 43),
        start_el("category", 44, [attr_str(NS_URI, "name", "android.intent.category.DEFAULT")]),
        end_element("category", 44),
        start_el("data", 45, [attr_str(NS_URI, "scheme", "content")]),
        end_element("data", 45),
        start_el("data", 46, [attr_str(NS_URI, "mimeType", "application/octet-stream")]),
        end_element("data", 46),
        end_element("intent-filter", 47),
        # ACTION_SEND / ACTION_SEND_MULTIPLE filter (D10 / N1)
        start_el("intent-filter", 48, []),
        start_el("action", 49, [attr_str(NS_URI, "name", "android.intent.action.SEND")]),
        end_element("action", 49),
        start_el("action", 50, [attr_str(NS_URI, "name", "android.intent.action.SEND_MULTIPLE")]),
        end_element("action", 50),
        start_el("category", 51, [attr_str(NS_URI, "name", "android.intent.category.DEFAULT")]),
        end_element("category", 51),
        *(
            node
            for m in (supported_mimes + ["image/*"])
            for node in (
                start_el("data", 52, [attr_str(NS_URI, "mimeType", m)]),
                end_element("data", 52),
            )
        ),
        end_element("intent-filter", 53),
        end_element("activity", 54),
        end_element("application", 55),
        end_element("manifest", 56),
        make_ns_chunk(False, 56),
    ])

    body = sp_chunk + res_map_chunk + xml_nodes
    axml = struct.pack("<HHI", 0x0003, 8, 8 + len(body)) + body
    return axml


def build_resources_arsc() -> bytes:
    value_strings = ["res/drawable/ic_launcher.png", "Office Break"]
    type_strings = ["drawable", "string"]
    key_strings = ["ic_launcher", "app_name"]

    val_pool = build_string_pool(value_strings)
    type_pool = build_string_pool(type_strings)
    key_pool = build_string_pool(key_strings)

    def make_type_chunks(type_id: int, key_idx: int, val_str_idx: int) -> bytes:
        spec_hdr = struct.pack("<HHIBBHI", 0x0202, 16, 20, type_id, 0, 0, 1) + struct.pack("<I", 0)
        config = struct.pack("<I", 64) + (b"\x00" * 60)
        entry_offset = struct.pack("<I", 0)
        entry_data = struct.pack("<HHIHBBI", 8, 0, key_idx, 8, 0, 0x03, val_str_idx)
        entries_start = 84 + 4
        type_total = entries_start + len(entry_data)
        type_hdr = struct.pack("<HHIBBHII", 0x0201, 84, type_total, type_id, 0, 0, 1, entries_start) + config
        chunk = type_hdr + entry_offset + entry_data
        return spec_hdr + chunk

    type_chunks = make_type_chunks(1, 0, 0) + make_type_chunks(2, 1, 1)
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


def uleb128(val: int) -> bytes:
    out = bytearray()
    while True:
        b = val & 0x7F
        val >>= 7
        if val:
            out.append(b | 0x80)
        else:
            out.append(b)
            break
    return bytes(out)


def encode_mutf8(s: str) -> bytes:
    raw = s.encode("utf-8")
    return uleb128(len(s)) + raw + b"\x00"


def shorty_char(desc: str) -> str:
    return "L" if (desc.startswith("L") or desc.startswith("[")) else desc


def make_shorty(ret_type: str, params: tuple[str, ...]) -> str:
    return shorty_char(ret_type) + "".join(shorty_char(p) for p in params)


def build_classes_dex() -> bytes:
    raw_methods = [
        ("Lcom/storytold/officebreak/MainActivity;", "<init>", ("V", ())),
        ("Lcom/storytold/officebreak/MainActivity;", "onActivityResult", ("V", ("I", "I", "Landroid/content/Intent;"))),
        ("Lcom/storytold/officebreak/MainActivity;", "onBackPressed", ("V", ())),
        ("Lcom/storytold/officebreak/MainActivity;", "onCreate", ("V", ("Landroid/os/Bundle;",))),
        ("Lcom/storytold/officebreak/MainActivity;", "onNewIntent", ("V", ("Landroid/content/Intent;",))),
        ("Lcom/storytold/officebreak/WebBridge;", "<init>", ("V", ("Lcom/storytold/officebreak/MainActivity;",))),
        ("Lcom/storytold/officebreak/WebBridge;", "shouldOverrideUrlLoading", ("Z", ("Landroid/webkit/WebView;", "Ljava/lang/String;"))),
        ("Landroid/app/Activity;", "<init>", ("V", ())),
        ("Landroid/app/Activity;", "getContentResolver", ("Landroid/content/ContentResolver;", ())),
        ("Landroid/app/Activity;", "getIntent", ("Landroid/content/Intent;", ())),
        ("Landroid/app/Activity;", "getSystemService", ("Ljava/lang/Object;", ("Ljava/lang/String;",))),
        ("Landroid/app/Activity;", "moveTaskToBack", ("Z", ("Z",))),
        ("Landroid/app/Activity;", "onActivityResult", ("V", ("I", "I", "Landroid/content/Intent;"))),
        ("Landroid/app/Activity;", "onBackPressed", ("V", ())),
        ("Landroid/app/Activity;", "onCreate", ("V", ("Landroid/os/Bundle;",))),
        ("Landroid/app/Activity;", "onNewIntent", ("V", ("Landroid/content/Intent;",))),
        ("Landroid/app/Activity;", "requestWindowFeature", ("Z", ("I",))),
        ("Landroid/app/Activity;", "setContentView", ("V", ("Landroid/view/View;",))),
        ("Landroid/app/Activity;", "setIntent", ("V", ("Landroid/content/Intent;",))),
        ("Landroid/app/Activity;", "startActivityForResult", ("V", ("Landroid/content/Intent;", "I"))),
        ("Landroid/content/ContentResolver;", "getType", ("Ljava/lang/String;", ("Landroid/net/Uri;",))),
        ("Landroid/content/ContentResolver;", "openInputStream", ("Ljava/io/InputStream;", ("Landroid/net/Uri;",))),
        ("Landroid/content/ContentResolver;", "openOutputStream", ("Ljava/io/OutputStream;", ("Landroid/net/Uri;", "Ljava/lang/String;"))),
        ("Landroid/content/Intent;", "<init>", ("V", ("Ljava/lang/String;",))),
        ("Landroid/content/Intent;", "addCategory", ("Landroid/content/Intent;", ("Ljava/lang/String;",))),
        ("Landroid/content/Intent;", "getData", ("Landroid/net/Uri;", ())),
        ("Landroid/content/Intent;", "setData", ("Landroid/content/Intent;", ("Landroid/net/Uri;",))),
        ("Landroid/content/Intent;", "putExtra", ("Landroid/content/Intent;", ("Ljava/lang/String;", "Ljava/lang/String;"))),
        ("Landroid/content/Intent;", "setType", ("Landroid/content/Intent;", ("Ljava/lang/String;",))),
        ("Landroid/net/Uri;", "getLastPathSegment", ("Ljava/lang/String;", ())),
        ("Landroid/net/Uri;", "decode", ("Ljava/lang/String;", ("Ljava/lang/String;",))),
        ("Landroid/net/Uri;", "encode", ("Ljava/lang/String;", ("Ljava/lang/String;",))),
        ("Landroid/util/Base64;", "decode", ("[B", ("Ljava/lang/String;", "I"))),
        ("Landroid/util/Base64;", "encodeToString", ("Ljava/lang/String;", ("[B", "I"))),
        ("Landroid/webkit/WebSettings;", "setAllowContentAccess", ("V", ("Z",))),
        ("Landroid/webkit/WebSettings;", "setAllowFileAccess", ("V", ("Z",))),
        ("Landroid/webkit/WebSettings;", "setAllowFileAccessFromFileURLs", ("V", ("Z",))),
        ("Landroid/webkit/WebSettings;", "setBuiltInZoomControls", ("V", ("Z",))),
        ("Landroid/webkit/WebSettings;", "setCacheMode", ("V", ("I",))),
        ("Landroid/webkit/WebSettings;", "setDatabaseEnabled", ("V", ("Z",))),
        ("Landroid/webkit/WebSettings;", "setDomStorageEnabled", ("V", ("Z",))),
        ("Landroid/webkit/WebSettings;", "setJavaScriptEnabled", ("V", ("Z",))),
        ("Landroid/webkit/WebSettings;", "setLoadWithOverviewMode", ("V", ("Z",))),
        ("Landroid/webkit/WebSettings;", "setMixedContentMode", ("V", ("I",))),
        ("Landroid/webkit/WebSettings;", "setSupportZoom", ("V", ("Z",))),
        ("Landroid/webkit/WebSettings;", "setUseWideViewPort", ("V", ("Z",))),
        ("Landroid/webkit/WebView;", "<init>", ("V", ("Landroid/content/Context;",))),
        ("Landroid/webkit/WebView;", "clearFocus", ("V", ())),
        ("Landroid/webkit/WebView;", "createPrintDocumentAdapter", ("Landroid/print/PrintDocumentAdapter;", ("Ljava/lang/String;",))),
        ("Landroid/print/PrintManager;", "print", ("Landroid/print/PrintJob;", ("Ljava/lang/String;", "Landroid/print/PrintDocumentAdapter;", "Landroid/print/PrintAttributes;"))),
        ("Landroid/webkit/WebView;", "getSettings", ("Landroid/webkit/WebSettings;", ())),
        ("Landroid/webkit/WebView;", "evaluateJavascript", ("V", ("Ljava/lang/String;", "Landroid/webkit/ValueCallback;"))),
        ("Landroid/webkit/WebView;", "loadUrl", ("V", ("Ljava/lang/String;",))),
        ("Landroid/webkit/WebView;", "requestFocus", ("Z", ())),
        ("Landroid/webkit/WebView;", "setWebViewClient", ("V", ("Landroid/webkit/WebViewClient;",))),
        ("Landroid/webkit/WebViewClient;", "<init>", ("V", ())),
        ("Ljava/io/ByteArrayOutputStream;", "<init>", ("V", ())),
        ("Ljava/io/ByteArrayOutputStream;", "size", ("I", ())),
        ("Ljava/io/ByteArrayOutputStream;", "toByteArray", ("[B", ())) ,
        ("Ljava/io/ByteArrayOutputStream;", "write", ("V", ("[B", "I", "I"))),
        ("Ljava/io/InputStream;", "close", ("V", ())),
        ("Ljava/io/InputStream;", "read", ("I", ("[B",))),
        ("Ljava/io/OutputStream;", "close", ("V", ())),
        ("Ljava/io/OutputStream;", "flush", ("V", ())),
        ("Ljava/io/OutputStream;", "write", ("V", ("[B",))),
        ("Ljava/lang/String;", "startsWith", ("Z", ("Ljava/lang/String;",))),
        ("Ljava/lang/String;", "substring", ("Ljava/lang/String;", ("I",))),
        ("Ljava/lang/StringBuilder;", "<init>", ("V", ("Ljava/lang/String;",))),
        ("Ljava/lang/StringBuilder;", "append", ("Ljava/lang/StringBuilder;", ("Ljava/lang/String;",))),
        ("Ljava/lang/StringBuilder;", "toString", ("Ljava/lang/String;", ())),
    ]

    raw_fields = [
        ("Lcom/storytold/officebreak/MainActivity;", "Ljava/lang/String;", "pendingSaveB64"),
        ("Lcom/storytold/officebreak/MainActivity;", "Ljava/lang/String;", "pendingSaveMime"),
        ("Lcom/storytold/officebreak/MainActivity;", "Landroid/webkit/WebView;", "webView"),
        ("Lcom/storytold/officebreak/WebBridge;", "Lcom/storytold/officebreak/MainActivity;", "activity"),
    ]

    proto_sigs = sorted(set(m[2] for m in raw_methods))
    shorties = [make_shorty(ret, params) for ret, params in proto_sigs]

    type_set = set(["I", "V", "Z", "[B"])
    for c, _, (ret, params) in raw_methods:
        type_set.add(c)
        type_set.add(ret)
        for p in params:
            type_set.add(p)
    for c, t, _ in raw_fields:
        type_set.add(c)
        type_set.add(t)

    string_set = (
        set(type_set)
        | set(shorties)
        | set(m[1] for m in raw_methods)
        | set(f[2] for f in raw_fields)
        | {
            "MainActivity.java",
            "Document.docx",
            "image/png",
            "image/*",
            "wt",
            "android.intent.action.OPEN_DOCUMENT",
            "android.intent.action.GET_CONTENT",
            "android.intent.action.CREATE_DOCUMENT",
            "android.intent.category.OPENABLE",
            "android.intent.extra.TITLE",
            "wordcraft://share?",
            "wordcraft://print?",
            "print",
            "file:///android_asset/public/index.html",
            "*/*",
            "application/octet-stream",
            "wordcraft://open-doc",
            "wordcraft://pick-image",
            "wordcraft://save-mime?",
            "wordcraft://save-data?",
            "wordcraft://save-doc?",
            "wordcraft://minimize-app",
            "wordcraft://kbd-lock",
            "wordcraft://kbd-unlock",
            "wordcraft://check-intent",
            "window.onAndroidFileOpened(\"",
            "window.onAndroidImagePicked(\"",
            "window.onAndroidFileSaved('Saved')",
            "if(window.wbOnAndroidBackPressed)window.wbOnAndroidBackPressed();",
            "\",\"",
            "\")",
        }
    )

    strings = sorted(string_set)
    s_idx = {s: i for i, s in enumerate(strings)}

    type_descs = sorted(type_set, key=lambda d: s_idx[d])
    t_idx = {d: i for i, d in enumerate(type_descs)}

    protos = sorted(
        [(make_shorty(ret, params), ret, params) for ret, params in proto_sigs],
        key=lambda p: (t_idx[p[1]], tuple(t_idx[x] for x in p[2])),
    )
    p_idx = {(p[1], p[2]): i for i, p in enumerate(protos)}

    fields = sorted(raw_fields, key=lambda f: (t_idx[f[0]], s_idx[f[2]], t_idx[f[1]]))
    f_idx = {f: i for i, f in enumerate(fields)}

    methods = sorted(
        raw_methods,
        key=lambda m: (t_idx[m[0]], s_idx[m[1]], p_idx[m[2]]),
    )
    m_idx = {m: i for i, m in enumerate(methods)}

    def ins_invoke(op: int, argc: int, mid: int, regs: list[int]) -> bytes:
        for reg in regs:
            assert 0 <= reg <= 15
        r = (regs + [0, 0, 0, 0, 0])[:5]
        b0 = op
        b1 = ((argc & 0xF) << 4) | (r[4] & 0xF)
        cdef = (r[0] & 0xF) | ((r[1] & 0xF) << 4) | ((r[2] & 0xF) << 8) | ((r[3] & 0xF) << 12)
        return struct.pack("<BBHH", b0, b1, mid, cdef)

    def ins_const4(reg: int, val: int) -> bytes:
        assert -8 <= val <= 7
        return struct.pack("<BB", 0x12, ((val & 0xF) << 4) | (reg & 0xF))

    def ins_const16(reg: int, val: int) -> bytes:
        return struct.pack("<BBh", 0x13, reg & 0xFF, val)

    def ins_const_high16(reg: int, high16: int) -> bytes:
        return struct.pack("<BBH", 0x15, reg & 0xFF, high16 & 0xFFFF)

    def ins_const_string(reg: int, sid: int) -> bytes:
        return struct.pack("<BBH", 0x1A, reg & 0xFF, sid)

    def ins_new_instance(reg: int, tid: int) -> bytes:
        return struct.pack("<BBH", 0x22, reg & 0xFF, tid)

    def ins_check_cast(reg: int, tid: int) -> bytes:
        return struct.pack("<BBH", 0x1F, reg & 0xFF, tid)

    def ins_new_array(v_dest: int, v_size: int, tid: int) -> bytes:
        return struct.pack("<BBH", 0x23, ((v_size & 0xF) << 4) | (v_dest & 0xF), tid)

    def ins_iput_obj(v_reg: int, obj_reg: int, fid: int) -> bytes:
        return struct.pack("<BBH", 0x5B, ((obj_reg & 0xF) << 4) | (v_reg & 0xF), fid)

    def ins_iget_obj(v_reg: int, obj_reg: int, fid: int) -> bytes:
        return struct.pack("<BBH", 0x54, ((obj_reg & 0xF) << 4) | (v_reg & 0xF), fid)

    def ins_move_result_obj(reg: int) -> bytes:
        return struct.pack("<BB", 0x0C, reg & 0xFF)

    def ins_move_result(reg: int) -> bytes:
        return struct.pack("<BB", 0x0A, reg & 0xFF)

    def ins_return_void() -> bytes:
        return struct.pack("<BB", 0x0E, 0)

    def ins_return(reg: int) -> bytes:
        return struct.pack("<BB", 0x0F, reg & 0xFF)

    def assemble_code_item(registers_size: int, ins_size: int, outs_size: int, items: list) -> bytes:
        labels = {}
        unit_pos = 0
        for item in items:
            if isinstance(item, tuple) and item[0] == "LABEL":
                labels[item[1]] = unit_pos
            elif isinstance(item, tuple) and item[0] in ("IF_EQZ", "IF_NEZ", "IF_LTZ", "IF_EQ", "IF_NE", "IF_GE"):
                unit_pos += 2
            elif isinstance(item, tuple) and item[0] == "GOTO":
                unit_pos += 1
            elif isinstance(item, (bytes, bytearray)):
                assert len(item) % 2 == 0
                unit_pos += len(item) // 2
            else:
                raise ValueError(f"Unknown assembly item: {item}")

        out_insns = bytearray()
        cur_unit = 0
        for item in items:
            if isinstance(item, tuple) and item[0] == "LABEL":
                continue
            elif isinstance(item, tuple) and item[0] in ("IF_EQZ", "IF_NEZ", "IF_LTZ"):
                op_map = {"IF_EQZ": 0x38, "IF_NEZ": 0x39, "IF_LTZ": 0x3A}
                _, reg, target = item
                rel_offset = labels[target] - cur_unit
                assert -32768 <= rel_offset <= 32767 and rel_offset != 0
                out_insns += struct.pack("<BBh", op_map[item[0]], reg & 0xFF, rel_offset)
                cur_unit += 2
            elif isinstance(item, tuple) and item[0] in ("IF_EQ", "IF_NE", "IF_GE"):
                op_map = {"IF_EQ": 0x32, "IF_NE": 0x33, "IF_GE": 0x35}
                _, rA, rB, target = item
                rel_offset = labels[target] - cur_unit
                assert -32768 <= rel_offset <= 32767 and rel_offset != 0
                out_insns += struct.pack("<BBh", op_map[item[0]], ((rB & 0xF) << 4) | (rA & 0xF), rel_offset)
                cur_unit += 2
            elif isinstance(item, tuple) and item[0] == "GOTO":
                _, target = item
                rel_offset = labels[target] - cur_unit
                assert -128 <= rel_offset <= 127 and rel_offset != 0
                out_insns += struct.pack("<Bb", 0x28, rel_offset)
                cur_unit += 1
            else:
                out_insns += item
                cur_unit += len(item) // 2

        insns_count = len(out_insns) // 2
        hdr = struct.pack("<HHHHII", registers_size, ins_size, outs_size, 0, 0, insns_count)
        body = hdr + bytes(out_insns)
        while len(body) % 4 != 0:
            body += b"\x00"
        return body

    # 1) MainActivity.<init>()V
    code_ma_init = assemble_code_item(
        1, 1, 1,
        [
            ins_invoke(0x70, 1, m_idx[("Landroid/app/Activity;", "<init>", ("V", ()))], [0]),
            ins_return_void(),
        ],
    )

    # 2) MainActivity.onActivityResult(IILandroid/content/Intent;)V — D1 (512 MB cap) & D3 ("wt" mode)
    code_ma_actres = assemble_code_item(
        11, 4, 4,
        [
            ins_invoke(0x6F, 4, m_idx[("Landroid/app/Activity;", "onActivityResult", ("V", ("I", "I", "Landroid/content/Intent;")))], [7, 8, 9, 10]),
            ("IF_EQZ", 10, "done"),
            ins_invoke(0x6E, 1, m_idx[("Landroid/content/Intent;", "getData", ("Landroid/net/Uri;", ()))], [10]),
            ins_move_result_obj(0),
            ("IF_EQZ", 0, "done"),
            ins_invoke(0x6E, 1, m_idx[("Landroid/app/Activity;", "getContentResolver", ("Landroid/content/ContentResolver;", ()))], [7]),
            ins_move_result_obj(1),

            # Check if requestCode == 1003 (Save Document with explicit "wt" truncate mode - D3)
            ins_const16(2, 1003),
            ("IF_NE", 8, 2, "check_read"),
            ins_iget_obj(2, 7, f_idx[("Lcom/storytold/officebreak/MainActivity;", "Ljava/lang/String;", "pendingSaveB64")]),
            ("IF_EQZ", 2, "done"),
            ins_const16(3, 8),
            ins_invoke(0x71, 2, m_idx[("Landroid/util/Base64;", "decode", ("[B", ("Ljava/lang/String;", "I")))], [2, 3]),
            ins_move_result_obj(2),
            ins_const_string(4, s_idx["wt"]),
            ins_invoke(0x6E, 3, m_idx[("Landroid/content/ContentResolver;", "openOutputStream", ("Ljava/io/OutputStream;", ("Landroid/net/Uri;", "Ljava/lang/String;")))], [1, 0, 4]),
            ins_move_result_obj(3),
            ("IF_EQZ", 3, "done"),
            ins_invoke(0x6E, 2, m_idx[("Ljava/io/OutputStream;", "write", ("V", ("[B",)))], [3, 2]),
            ins_invoke(0x6E, 1, m_idx[("Ljava/io/OutputStream;", "flush", ("V", ()))], [3]),
            ins_invoke(0x6E, 1, m_idx[("Ljava/io/OutputStream;", "close", ("V", ()))], [3]),
            ins_iget_obj(4, 7, f_idx[("Lcom/storytold/officebreak/MainActivity;", "Landroid/webkit/WebView;", "webView")]),
            ins_const_string(5, s_idx["window.onAndroidFileSaved('Saved')"]),
            ins_const4(6, 0),
            ins_invoke(0x6E, 3, m_idx[("Landroid/webkit/WebView;", "evaluateJavascript", ("V", ("Ljava/lang/String;", "Landroid/webkit/ValueCallback;")))], [4, 5, 6]),
            ins_return_void(),

            # Read stream for 1001 (Open Document) or 1002 (Insert Picture) — D1 raised to 512 MB (0x20000000)
            ("LABEL", "check_read"),
            ins_invoke(0x6E, 2, m_idx[("Landroid/content/ContentResolver;", "openInputStream", ("Ljava/io/InputStream;", ("Landroid/net/Uri;",)))], [1, 0]),
            ins_move_result_obj(2),
            ("IF_EQZ", 2, "done"),
            ins_new_instance(3, t_idx["Ljava/io/ByteArrayOutputStream;"]),
            ins_invoke(0x70, 1, m_idx[("Ljava/io/ByteArrayOutputStream;", "<init>", ("V", ()))], [3]),
            ins_const16(4, 8192),
            ins_new_array(4, 4, t_idx["[B"]),

            ("LABEL", "read_loop"),
            ins_invoke(0x6E, 2, m_idx[("Ljava/io/InputStream;", "read", ("I", ("[B",)))], [2, 4]),
            ins_move_result(5),
            ("IF_LTZ", 5, "read_done"),
            ins_const4(6, 0),
            ins_invoke(0x6E, 4, m_idx[("Ljava/io/ByteArrayOutputStream;", "write", ("V", ("[B", "I", "I")))], [3, 4, 6, 5]),
            ins_invoke(0x6E, 1, m_idx[("Ljava/io/ByteArrayOutputStream;", "size", ("I", ()))], [3]),
            ins_move_result(5),
            ins_const_high16(6, 0x2000),  # 512 MB ceiling (fixes D1 32 MB truncation)
            ("IF_GE", 5, 6, "read_done"),
            ("GOTO", "read_loop"),

            ("LABEL", "read_done"),
            ins_invoke(0x6E, 1, m_idx[("Ljava/io/InputStream;", "close", ("V", ()))], [2]),
            ins_invoke(0x6E, 1, m_idx[("Ljava/io/ByteArrayOutputStream;", "toByteArray", ("[B", ()))], [3]),
            ins_move_result_obj(2),
            ins_const4(3, 2),
            ins_invoke(0x71, 2, m_idx[("Landroid/util/Base64;", "encodeToString", ("Ljava/lang/String;", ("[B", "I")))], [2, 3]),
            ins_move_result_obj(2),

            ins_const16(3, 1002),
            ("IF_EQ", 8, 3, "is_image"),

            ins_invoke(0x6E, 1, m_idx[("Landroid/net/Uri;", "getLastPathSegment", ("Ljava/lang/String;", ()))], [0]),
            ins_move_result_obj(3),
            ("IF_NEZ", 3, "have_name"),
            ins_const_string(3, s_idx["Document.docx"]),
            ("LABEL", "have_name"),
            ins_invoke(0x71, 1, m_idx[("Landroid/net/Uri;", "encode", ("Ljava/lang/String;", ("Ljava/lang/String;",)))], [3]),
            ins_move_result_obj(3),
            ins_new_instance(4, t_idx["Ljava/lang/StringBuilder;"]),
            ins_const_string(5, s_idx["window.onAndroidFileOpened(\""]),
            ins_invoke(0x70, 2, m_idx[("Ljava/lang/StringBuilder;", "<init>", ("V", ("Ljava/lang/String;",)))], [4, 5]),
            ins_invoke(0x6E, 2, m_idx[("Ljava/lang/StringBuilder;", "append", ("Ljava/lang/StringBuilder;", ("Ljava/lang/String;",)))], [4, 3]),
            ins_const_string(5, s_idx["\",\""]),
            ins_invoke(0x6E, 2, m_idx[("Ljava/lang/StringBuilder;", "append", ("Ljava/lang/StringBuilder;", ("Ljava/lang/String;",)))], [4, 5]),
            ins_invoke(0x6E, 2, m_idx[("Ljava/lang/StringBuilder;", "append", ("Ljava/lang/StringBuilder;", ("Ljava/lang/String;",)))], [4, 2]),
            ins_const_string(5, s_idx["\")"]),
            ins_invoke(0x6E, 2, m_idx[("Ljava/lang/StringBuilder;", "append", ("Ljava/lang/StringBuilder;", ("Ljava/lang/String;",)))], [4, 5]),
            ins_invoke(0x6E, 1, m_idx[("Ljava/lang/StringBuilder;", "toString", ("Ljava/lang/String;", ()))], [4]),
            ins_move_result_obj(4),
            ins_iget_obj(5, 7, f_idx[("Lcom/storytold/officebreak/MainActivity;", "Landroid/webkit/WebView;", "webView")]),
            ins_const4(6, 0),
            ins_invoke(0x6E, 3, m_idx[("Landroid/webkit/WebView;", "evaluateJavascript", ("V", ("Ljava/lang/String;", "Landroid/webkit/ValueCallback;")))], [5, 4, 6]),
            ins_return_void(),

            ("LABEL", "is_image"),
            ins_invoke(0x6E, 2, m_idx[("Landroid/content/ContentResolver;", "getType", ("Ljava/lang/String;", ("Landroid/net/Uri;",)))], [1, 0]),
            ins_move_result_obj(3),
            ("IF_NEZ", 3, "have_mime"),
            ins_const_string(3, s_idx["image/png"]),
            ("LABEL", "have_mime"),
            ins_new_instance(4, t_idx["Ljava/lang/StringBuilder;"]),
            ins_const_string(5, s_idx["window.onAndroidImagePicked(\""]),
            ins_invoke(0x70, 2, m_idx[("Ljava/lang/StringBuilder;", "<init>", ("V", ("Ljava/lang/String;",)))], [4, 5]),
            ins_invoke(0x6E, 2, m_idx[("Ljava/lang/StringBuilder;", "append", ("Ljava/lang/StringBuilder;", ("Ljava/lang/String;",)))], [4, 3]),
            ins_const_string(5, s_idx["\",\""]),
            ins_invoke(0x6E, 2, m_idx[("Ljava/lang/StringBuilder;", "append", ("Ljava/lang/StringBuilder;", ("Ljava/lang/String;",)))], [4, 5]),
            ins_invoke(0x6E, 2, m_idx[("Ljava/lang/StringBuilder;", "append", ("Ljava/lang/StringBuilder;", ("Ljava/lang/String;",)))], [4, 2]),
            ins_const_string(5, s_idx["\")"]),
            ins_invoke(0x6E, 2, m_idx[("Ljava/lang/StringBuilder;", "append", ("Ljava/lang/StringBuilder;", ("Ljava/lang/String;",)))], [4, 5]),
            ins_invoke(0x6E, 1, m_idx[("Ljava/lang/StringBuilder;", "toString", ("Ljava/lang/String;", ()))], [4]),
            ins_move_result_obj(4),
            ins_iget_obj(5, 7, f_idx[("Lcom/storytold/officebreak/MainActivity;", "Landroid/webkit/WebView;", "webView")]),
            ins_const4(6, 0),
            ins_invoke(0x6E, 3, m_idx[("Landroid/webkit/WebView;", "evaluateJavascript", ("V", ("Ljava/lang/String;", "Landroid/webkit/ValueCallback;")))], [5, 4, 6]),
            ins_return_void(),

            ("LABEL", "done"),
            ins_return_void(),
        ],
    )

    # 3) MainActivity.onBackPressed()V
    code_ma_back = assemble_code_item(
        4, 1, 3,
        [
            ins_iget_obj(0, 3, f_idx[("Lcom/storytold/officebreak/MainActivity;", "Landroid/webkit/WebView;", "webView")]),
            ("IF_EQZ", 0, "fallback_bg"),
            ins_const_string(1, s_idx["if(window.wbOnAndroidBackPressed)window.wbOnAndroidBackPressed();"]),
            ins_const4(2, 0),
            ins_invoke(0x6E, 3, m_idx[("Landroid/webkit/WebView;", "evaluateJavascript", ("V", ("Ljava/lang/String;", "Landroid/webkit/ValueCallback;")))], [0, 1, 2]),
            ins_return_void(),
            ("LABEL", "fallback_bg"),
            ins_const4(0, 1),
            ins_invoke(0x6E, 2, m_idx[("Landroid/app/Activity;", "moveTaskToBack", ("Z", ("Z",)))], [3, 0]),
            ins_return_void(),
        ],
    )

    # 4) MainActivity.onCreate(Bundle)V — Hardened per N14
    code_ma_oncreate = assemble_code_item(
        7, 2, 2,
        [
            ins_invoke(0x6F, 2, m_idx[("Landroid/app/Activity;", "onCreate", ("V", ("Landroid/os/Bundle;",)))], [5, 6]),
            ins_const4(0, 1),
            ins_const4(4, 0),
            ins_invoke(0x6E, 2, m_idx[("Landroid/app/Activity;", "requestWindowFeature", ("Z", ("I",)))], [5, 0]),
            ins_new_instance(1, t_idx["Landroid/webkit/WebView;"]),
            ins_invoke(0x70, 2, m_idx[("Landroid/webkit/WebView;", "<init>", ("V", ("Landroid/content/Context;",)))], [1, 5]),
            ins_iput_obj(1, 5, f_idx[("Lcom/storytold/officebreak/MainActivity;", "Landroid/webkit/WebView;", "webView")]),
            ins_invoke(0x6E, 1, m_idx[("Landroid/webkit/WebView;", "getSettings", ("Landroid/webkit/WebSettings;", ()))], [1]),
            ins_move_result_obj(2),
            ins_invoke(0x6E, 2, m_idx[("Landroid/webkit/WebSettings;", "setJavaScriptEnabled", ("V", ("Z",)))], [2, 0]),
            ins_invoke(0x6E, 2, m_idx[("Landroid/webkit/WebSettings;", "setDomStorageEnabled", ("V", ("Z",)))], [2, 0]),
            ins_invoke(0x6E, 2, m_idx[("Landroid/webkit/WebSettings;", "setDatabaseEnabled", ("V", ("Z",)))], [2, 0]),
            ins_invoke(0x6E, 2, m_idx[("Landroid/webkit/WebSettings;", "setAllowFileAccess", ("V", ("Z",)))], [2, 0]),
            ins_invoke(0x6E, 2, m_idx[("Landroid/webkit/WebSettings;", "setAllowContentAccess", ("V", ("Z",)))], [2, 4]),
            ins_invoke(0x6E, 2, m_idx[("Landroid/webkit/WebSettings;", "setAllowFileAccessFromFileURLs", ("V", ("Z",)))], [2, 0]),
            ins_invoke(0x6E, 2, m_idx[("Landroid/webkit/WebSettings;", "setMixedContentMode", ("V", ("I",)))], [2, 0]),
            ins_invoke(0x6E, 2, m_idx[("Landroid/webkit/WebSettings;", "setSupportZoom", ("V", ("Z",)))], [2, 4]),
            ins_invoke(0x6E, 2, m_idx[("Landroid/webkit/WebSettings;", "setBuiltInZoomControls", ("V", ("Z",)))], [2, 4]),
            ins_invoke(0x6E, 2, m_idx[("Landroid/webkit/WebSettings;", "setLoadWithOverviewMode", ("V", ("Z",)))], [2, 0]),
            ins_invoke(0x6E, 2, m_idx[("Landroid/webkit/WebSettings;", "setUseWideViewPort", ("V", ("Z",)))], [2, 0]),
            ins_const4(3, -1),
            ins_invoke(0x6E, 2, m_idx[("Landroid/webkit/WebSettings;", "setCacheMode", ("V", ("I",)))], [2, 3]),
            ins_new_instance(3, t_idx["Lcom/storytold/officebreak/WebBridge;"]),
            ins_invoke(0x70, 2, m_idx[("Lcom/storytold/officebreak/WebBridge;", "<init>", ("V", ("Lcom/storytold/officebreak/MainActivity;",)))], [3, 5]),
            ins_invoke(0x6E, 2, m_idx[("Landroid/webkit/WebView;", "setWebViewClient", ("V", ("Landroid/webkit/WebViewClient;",)))], [1, 3]),
            ins_const_string(4, s_idx["file:///android_asset/public/index.html"]),
            ins_invoke(0x6E, 2, m_idx[("Landroid/webkit/WebView;", "loadUrl", ("V", ("Ljava/lang/String;",)))], [1, 4]),
            ins_invoke(0x6E, 2, m_idx[("Landroid/app/Activity;", "setContentView", ("V", ("Landroid/view/View;",)))], [5, 1]),
            ins_return_void(),
        ],
    )

    # 5) MainActivity.onNewIntent(Intent)V — Fixes D4 (singleTask second-file Open With)
    code_ma_newintent = assemble_code_item(
        4, 2, 4,
        [
            ins_invoke(0x6F, 2, m_idx[("Landroid/app/Activity;", "onNewIntent", ("V", ("Landroid/content/Intent;",)))], [2, 3]),
            ("IF_EQZ", 3, "ni_done"),
            ins_invoke(0x6E, 2, m_idx[("Landroid/app/Activity;", "setIntent", ("V", ("Landroid/content/Intent;",)))], [2, 3]),
            ins_const16(0, 1001),
            ins_const4(1, -1),
            ins_invoke(0x6E, 4, m_idx[("Lcom/storytold/officebreak/MainActivity;", "onActivityResult", ("V", ("I", "I", "Landroid/content/Intent;")))], [2, 0, 1, 3]),
            ins_const4(0, 0),
            ins_invoke(0x6E, 2, m_idx[("Landroid/content/Intent;", "setData", ("Landroid/content/Intent;", ("Landroid/net/Uri;",)))], [3, 0]),
            ("LABEL", "ni_done"),
            ins_return_void(),
        ],
    )

    # 6) WebBridge.<init>(MainActivity)V
    code_wb_init = assemble_code_item(
        2, 2, 1,
        [
            ins_invoke(0x70, 1, m_idx[("Landroid/webkit/WebViewClient;", "<init>", ("V", ()))], [0]),
            ins_iput_obj(1, 0, f_idx[("Lcom/storytold/officebreak/WebBridge;", "Lcom/storytold/officebreak/MainActivity;", "activity")]),
            ins_return_void(),
        ],
    )

    # 7) WebBridge.shouldOverrideUrlLoading(WebView v5, String v6)Z
    code_wb_override = assemble_code_item(
        7, 3, 4,
        [
            ins_const_string(0, s_idx["wordcraft://kbd-lock"]),
            ins_invoke(0x6E, 2, m_idx[("Ljava/lang/String;", "startsWith", ("Z", ("Ljava/lang/String;",)))], [6, 0]),
            ins_move_result(1),
            ("IF_EQZ", 1, "check_unlock"),
            ins_invoke(0x6E, 1, m_idx[("Landroid/webkit/WebView;", "clearFocus", ("V", ()))], [5]),
            ins_const4(0, 1),
            ins_return(0),

            ("LABEL", "check_unlock"),
            ins_const_string(0, s_idx["wordcraft://kbd-unlock"]),
            ins_invoke(0x6E, 2, m_idx[("Ljava/lang/String;", "startsWith", ("Z", ("Ljava/lang/String;",)))], [6, 0]),
            ins_move_result(1),
            ("IF_EQZ", 1, "check_minimize"),
            ins_invoke(0x6E, 1, m_idx[("Landroid/webkit/WebView;", "requestFocus", ("Z", ()))], [5]),
            ins_const4(0, 1),
            ins_return(0),

            ("LABEL", "check_minimize"),
            ins_const_string(0, s_idx["wordcraft://minimize-app"]),
            ins_invoke(0x6E, 2, m_idx[("Ljava/lang/String;", "startsWith", ("Z", ("Ljava/lang/String;",)))], [6, 0]),
            ins_move_result(1),
            ("IF_EQZ", 1, "check_open_doc"),
            ins_iget_obj(2, 4, f_idx[("Lcom/storytold/officebreak/WebBridge;", "Lcom/storytold/officebreak/MainActivity;", "activity")]),
            ins_const4(0, 1),
            ins_invoke(0x6E, 2, m_idx[("Landroid/app/Activity;", "moveTaskToBack", ("Z", ("Z",)))], [2, 0]),
            ins_const4(0, 1),
            ins_return(0),

            ("LABEL", "check_open_doc"),
            ins_const_string(0, s_idx["wordcraft://open-doc"]),
            ins_invoke(0x6E, 2, m_idx[("Ljava/lang/String;", "startsWith", ("Z", ("Ljava/lang/String;",)))], [6, 0]),
            ins_move_result(1),
            ("IF_EQZ", 1, "check_pick_image"),
            ins_iget_obj(2, 4, f_idx[("Lcom/storytold/officebreak/WebBridge;", "Lcom/storytold/officebreak/MainActivity;", "activity")]),
            ins_new_instance(3, t_idx["Landroid/content/Intent;"]),
            ins_const_string(0, s_idx["android.intent.action.OPEN_DOCUMENT"]),
            ins_invoke(0x70, 2, m_idx[("Landroid/content/Intent;", "<init>", ("V", ("Ljava/lang/String;",)))], [3, 0]),
            ins_const_string(0, s_idx["android.intent.category.OPENABLE"]),
            ins_invoke(0x6E, 2, m_idx[("Landroid/content/Intent;", "addCategory", ("Landroid/content/Intent;", ("Ljava/lang/String;",)))], [3, 0]),
            ins_const_string(0, s_idx["*/*"]),
            ins_invoke(0x6E, 2, m_idx[("Landroid/content/Intent;", "setType", ("Landroid/content/Intent;", ("Ljava/lang/String;",)))], [3, 0]),
            ins_const16(0, 1001),
            ins_invoke(0x6E, 3, m_idx[("Landroid/app/Activity;", "startActivityForResult", ("V", ("Landroid/content/Intent;", "I")))], [2, 3, 0]),
            ins_const4(0, 1),
            ins_return(0),

            ("LABEL", "check_pick_image"),
            ins_const_string(0, s_idx["wordcraft://pick-image"]),
            ins_invoke(0x6E, 2, m_idx[("Ljava/lang/String;", "startsWith", ("Z", ("Ljava/lang/String;",)))], [6, 0]),
            ins_move_result(1),
            ("IF_EQZ", 1, "check_save_mime"),
            ins_iget_obj(2, 4, f_idx[("Lcom/storytold/officebreak/WebBridge;", "Lcom/storytold/officebreak/MainActivity;", "activity")]),
            ins_new_instance(3, t_idx["Landroid/content/Intent;"]),
            ins_const_string(0, s_idx["android.intent.action.GET_CONTENT"]),
            ins_invoke(0x70, 2, m_idx[("Landroid/content/Intent;", "<init>", ("V", ("Ljava/lang/String;",)))], [3, 0]),
            ins_const_string(0, s_idx["android.intent.category.OPENABLE"]),
            ins_invoke(0x6E, 2, m_idx[("Landroid/content/Intent;", "addCategory", ("Landroid/content/Intent;", ("Ljava/lang/String;",)))], [3, 0]),
            ins_const_string(0, s_idx["image/*"]),
            ins_invoke(0x6E, 2, m_idx[("Landroid/content/Intent;", "setType", ("Landroid/content/Intent;", ("Ljava/lang/String;",)))], [3, 0]),
            ins_const16(0, 1002),
            ins_invoke(0x6E, 3, m_idx[("Landroid/app/Activity;", "startActivityForResult", ("V", ("Landroid/content/Intent;", "I")))], [2, 3, 0]),
            ins_const4(0, 1),
            ins_return(0),

            ("LABEL", "check_save_mime"),
            ins_const_string(0, s_idx["wordcraft://save-mime?"]),
            ins_invoke(0x6E, 2, m_idx[("Ljava/lang/String;", "startsWith", ("Z", ("Ljava/lang/String;",)))], [6, 0]),
            ins_move_result(1),
            ("IF_EQZ", 1, "check_save_data"),
            ins_iget_obj(2, 4, f_idx[("Lcom/storytold/officebreak/WebBridge;", "Lcom/storytold/officebreak/MainActivity;", "activity")]),
            ins_const16(0, 22),
            ins_invoke(0x6E, 2, m_idx[("Ljava/lang/String;", "substring", ("Ljava/lang/String;", ("I",)))], [6, 0]),
            ins_move_result_obj(3),
            ins_iput_obj(3, 2, f_idx[("Lcom/storytold/officebreak/MainActivity;", "Ljava/lang/String;", "pendingSaveMime")]),
            ins_const4(0, 1),
            ins_return(0),

            ("LABEL", "check_save_data"),
            ins_const_string(0, s_idx["wordcraft://save-data?"]),
            ins_invoke(0x6E, 2, m_idx[("Ljava/lang/String;", "startsWith", ("Z", ("Ljava/lang/String;",)))], [6, 0]),
            ins_move_result(1),
            ("IF_EQZ", 1, "check_save_doc"),
            ins_iget_obj(2, 4, f_idx[("Lcom/storytold/officebreak/WebBridge;", "Lcom/storytold/officebreak/MainActivity;", "activity")]),
            ins_const16(0, 22),
            ins_invoke(0x6E, 2, m_idx[("Ljava/lang/String;", "substring", ("Ljava/lang/String;", ("I",)))], [6, 0]),
            ins_move_result_obj(3),
            ins_iput_obj(3, 2, f_idx[("Lcom/storytold/officebreak/MainActivity;", "Ljava/lang/String;", "pendingSaveB64")]),
            ins_const4(0, 1),
            ins_return(0),

            ("LABEL", "check_save_doc"),
            ins_const_string(0, s_idx["wordcraft://save-doc?"]),
            ins_invoke(0x6E, 2, m_idx[("Ljava/lang/String;", "startsWith", ("Z", ("Ljava/lang/String;",)))], [6, 0]),
            ins_move_result(1),
            ("IF_EQZ", 1, "check_share"),
            ins_const16(0, 21),
            ("GOTO", "do_saf_export"),

            ("LABEL", "check_share"),
            ins_const_string(0, s_idx["wordcraft://share?"]),
            ins_invoke(0x6E, 2, m_idx[("Ljava/lang/String;", "startsWith", ("Z", ("Ljava/lang/String;",)))], [6, 0]),
            ins_move_result(1),
            ("IF_EQZ", 1, "check_print"),
            ins_const16(0, 18),

            ("LABEL", "do_saf_export"),
            ins_iget_obj(2, 4, f_idx[("Lcom/storytold/officebreak/WebBridge;", "Lcom/storytold/officebreak/MainActivity;", "activity")]),
            ins_invoke(0x6E, 2, m_idx[("Ljava/lang/String;", "substring", ("Ljava/lang/String;", ("I",)))], [6, 0]),
            ins_move_result_obj(1),
            ins_invoke(0x71, 1, m_idx[("Landroid/net/Uri;", "decode", ("Ljava/lang/String;", ("Ljava/lang/String;",)))], [1]),
            ins_move_result_obj(1),
            ins_new_instance(3, t_idx["Landroid/content/Intent;"]),
            ins_const_string(0, s_idx["android.intent.action.CREATE_DOCUMENT"]),
            ins_invoke(0x70, 2, m_idx[("Landroid/content/Intent;", "<init>", ("V", ("Ljava/lang/String;",)))], [3, 0]),
            ins_const_string(0, s_idx["android.intent.category.OPENABLE"]),
            ins_invoke(0x6E, 2, m_idx[("Landroid/content/Intent;", "addCategory", ("Landroid/content/Intent;", ("Ljava/lang/String;",)))], [3, 0]),
            ins_iget_obj(0, 2, f_idx[("Lcom/storytold/officebreak/MainActivity;", "Ljava/lang/String;", "pendingSaveMime")]),
            ("IF_NEZ", 0, "have_save_mime"),
            ins_const_string(0, s_idx["application/octet-stream"]),
            ("LABEL", "have_save_mime"),
            ins_invoke(0x6E, 2, m_idx[("Landroid/content/Intent;", "setType", ("Landroid/content/Intent;", ("Ljava/lang/String;",)))], [3, 0]),
            ins_const_string(0, s_idx["android.intent.extra.TITLE"]),
            ins_invoke(0x6E, 3, m_idx[("Landroid/content/Intent;", "putExtra", ("Landroid/content/Intent;", ("Ljava/lang/String;", "Ljava/lang/String;")))], [3, 0, 1]),
            ins_const16(0, 1003),
            ins_invoke(0x6E, 3, m_idx[("Landroid/app/Activity;", "startActivityForResult", ("V", ("Landroid/content/Intent;", "I")))], [2, 3, 0]),
            ins_const4(0, 1),
            ins_return(0),

            ("LABEL", "check_print"),
            ins_const_string(0, s_idx["wordcraft://print?"]),
            ins_invoke(0x6E, 2, m_idx[("Ljava/lang/String;", "startsWith", ("Z", ("Ljava/lang/String;",)))], [6, 0]),
            ins_move_result(1),
            ("IF_EQZ", 1, "check_intent"),
            ins_iget_obj(2, 4, f_idx[("Lcom/storytold/officebreak/WebBridge;", "Lcom/storytold/officebreak/MainActivity;", "activity")]),
            ins_const16(0, 18),
            ins_invoke(0x6E, 2, m_idx[("Ljava/lang/String;", "substring", ("Ljava/lang/String;", ("I",)))], [6, 0]),
            ins_move_result_obj(1),
            ins_invoke(0x71, 1, m_idx[("Landroid/net/Uri;", "decode", ("Ljava/lang/String;", ("Ljava/lang/String;",)))], [1]),
            ins_move_result_obj(1),
            ins_const_string(0, s_idx["print"]),
            ins_invoke(0x6E, 2, m_idx[("Landroid/app/Activity;", "getSystemService", ("Ljava/lang/Object;", ("Ljava/lang/String;",)))], [2, 0]),
            ins_move_result_obj(0),
            ins_check_cast(0, t_idx["Landroid/print/PrintManager;"]),
            ins_invoke(0x6E, 2, m_idx[("Landroid/webkit/WebView;", "createPrintDocumentAdapter", ("Landroid/print/PrintDocumentAdapter;", ("Ljava/lang/String;",)))], [5, 1]),
            ins_move_result_obj(3),
            ins_const4(2, 0),
            ins_invoke(0x6E, 4, m_idx[("Landroid/print/PrintManager;", "print", ("Landroid/print/PrintJob;", ("Ljava/lang/String;", "Landroid/print/PrintDocumentAdapter;", "Landroid/print/PrintAttributes;")))], [0, 1, 3, 2]),
            ins_const4(0, 1),
            ins_return(0),

            ("LABEL", "check_intent"),
            ins_const_string(0, s_idx["wordcraft://check-intent"]),
            ins_invoke(0x6E, 2, m_idx[("Ljava/lang/String;", "startsWith", ("Z", ("Ljava/lang/String;",)))], [6, 0]),
            ins_move_result(1),
            ("IF_EQZ", 1, "return_false"),
            ins_iget_obj(2, 4, f_idx[("Lcom/storytold/officebreak/WebBridge;", "Lcom/storytold/officebreak/MainActivity;", "activity")]),
            ins_invoke(0x6E, 1, m_idx[("Landroid/app/Activity;", "getIntent", ("Landroid/content/Intent;", ()))], [2]),
            ins_move_result_obj(3),
            ("IF_EQZ", 3, "intent_done"),
            ins_const16(0, 1001),
            ins_const4(1, -1),
            ins_invoke(0x6E, 4, m_idx[("Lcom/storytold/officebreak/MainActivity;", "onActivityResult", ("V", ("I", "I", "Landroid/content/Intent;")))], [2, 0, 1, 3]),
            ins_const4(0, 0),
            ins_invoke(0x6E, 2, m_idx[("Landroid/content/Intent;", "setData", ("Landroid/content/Intent;", ("Landroid/net/Uri;",)))], [3, 0]),
            ("LABEL", "intent_done"),
            ins_const4(0, 1),
            ins_return(0),

            ("LABEL", "return_false"),
            ins_const4(0, 0),
            ins_return(0),
        ],
    )

    header_size = 0x70
    string_ids_off = header_size
    type_ids_off = string_ids_off + 4 * len(strings)
    proto_ids_off = type_ids_off + 4 * len(type_descs)
    field_ids_off = proto_ids_off + 12 * len(protos)
    method_ids_off = field_ids_off + 8 * len(fields)
    class_defs_off = method_ids_off + 8 * len(methods)
    data_off = class_defs_off + 32 * 2

    data_buf = bytearray()

    def align4() -> None:
        while (data_off + len(data_buf)) % 4 != 0:
            data_buf.append(0)

    proto_param_offs = {}
    unique_param_lists = []
    for _, _, params in protos:
        if params and params not in proto_param_offs:
            unique_param_lists.append(params)
            proto_param_offs[params] = 0

    align4()
    type_list_off_start = data_off + len(data_buf)
    for params in unique_param_lists:
        align4()
        proto_param_offs[params] = data_off + len(data_buf)
        data_buf += struct.pack("<I", len(params))
        for p in params:
            data_buf += struct.pack("<H", t_idx[p])

    align4()
    code_off_start = data_off + len(data_buf)
    code_offs = {}
    for key, blob in [
        ("ma_init", code_ma_init),
        ("ma_actres", code_ma_actres),
        ("ma_back", code_ma_back),
        ("ma_oncreate", code_ma_oncreate),
        ("ma_newintent", code_ma_newintent),
        ("wb_init", code_wb_init),
        ("wb_override", code_wb_override),
    ]:
        align4()
        code_offs[key] = data_off + len(data_buf)
        data_buf += blob

    string_data_off_start = data_off + len(data_buf)
    string_data_offs = []
    for s in strings:
        string_data_offs.append(data_off + len(data_buf))
        data_buf += encode_mutf8(s)

    class_data_off_start = data_off + len(data_buf)

    ma_fields = sorted([
        f_idx[("Lcom/storytold/officebreak/MainActivity;", "Ljava/lang/String;", "pendingSaveB64")],
        f_idx[("Lcom/storytold/officebreak/MainActivity;", "Ljava/lang/String;", "pendingSaveMime")],
        f_idx[("Lcom/storytold/officebreak/MainActivity;", "Landroid/webkit/WebView;", "webView")],
    ])
    ma_init_idx = m_idx[("Lcom/storytold/officebreak/MainActivity;", "<init>", ("V", ()))]
    ma_actres_idx = m_idx[("Lcom/storytold/officebreak/MainActivity;", "onActivityResult", ("V", ("I", "I", "Landroid/content/Intent;")))]
    ma_back_idx = m_idx[("Lcom/storytold/officebreak/MainActivity;", "onBackPressed", ("V", ()))]
    ma_oncreate_idx = m_idx[("Lcom/storytold/officebreak/MainActivity;", "onCreate", ("V", ("Landroid/os/Bundle;",)))]
    ma_newintent_idx = m_idx[("Lcom/storytold/officebreak/MainActivity;", "onNewIntent", ("V", ("Landroid/content/Intent;",)))]
    v_methods_ma = sorted([
        (ma_actres_idx, code_offs["ma_actres"]),
        (ma_back_idx, code_offs["ma_back"]),
        (ma_oncreate_idx, code_offs["ma_oncreate"]),
        (ma_newintent_idx, code_offs["ma_newintent"]),
    ])

    ma_class_data_off = data_off + len(data_buf)
    data_buf += (
        uleb128(0)
        + uleb128(3)
        + uleb128(1)
        + uleb128(4)  # 4 virtual methods on MainActivity (onActivityResult, onBackPressed, onCreate, onNewIntent)
        + uleb128(ma_fields[0])
        + uleb128(0x0001)
        + uleb128(ma_fields[1] - ma_fields[0])
        + uleb128(0x0001)
        + uleb128(ma_fields[2] - ma_fields[1])
        + uleb128(0x0001)
        + uleb128(ma_init_idx)
        + uleb128(0x10001)
        + uleb128(code_offs["ma_init"])
        + uleb128(v_methods_ma[0][0])
        + uleb128(0x0001)
        + uleb128(v_methods_ma[0][1])
        + uleb128(v_methods_ma[1][0] - v_methods_ma[0][0])
        + uleb128(0x0001)
        + uleb128(v_methods_ma[1][1])
        + uleb128(v_methods_ma[2][0] - v_methods_ma[1][0])
        + uleb128(0x0001)
        + uleb128(v_methods_ma[2][1])
        + uleb128(v_methods_ma[3][0] - v_methods_ma[2][0])
        + uleb128(0x0001)
        + uleb128(v_methods_ma[3][1])
    )

    wb_field_idx = f_idx[("Lcom/storytold/officebreak/WebBridge;", "Lcom/storytold/officebreak/MainActivity;", "activity")]
    wb_init_idx = m_idx[("Lcom/storytold/officebreak/WebBridge;", "<init>", ("V", ("Lcom/storytold/officebreak/MainActivity;",)))]
    wb_ov_idx = m_idx[("Lcom/storytold/officebreak/WebBridge;", "shouldOverrideUrlLoading", ("Z", ("Landroid/webkit/WebView;", "Ljava/lang/String;")))]

    wb_class_data_off = data_off + len(data_buf)
    data_buf += (
        uleb128(0)
        + uleb128(1)
        + uleb128(1)
        + uleb128(1)
        + uleb128(wb_field_idx)
        + uleb128(0x0001)
        + uleb128(wb_init_idx)
        + uleb128(0x10001)
        + uleb128(code_offs["wb_init"])
        + uleb128(wb_ov_idx)
        + uleb128(0x0001)
        + uleb128(code_offs["wb_override"])
    )

    align4()
    map_off = data_off + len(data_buf)
    map_entries = [
        (0x0000, 1, 0),
        (0x0001, len(strings), string_ids_off),
        (0x0002, len(type_descs), type_ids_off),
        (0x0003, len(protos), proto_ids_off),
        (0x0004, len(fields), field_ids_off),
        (0x0005, len(methods), method_ids_off),
        (0x0006, 2, class_defs_off),
    ]
    if unique_param_lists:
        map_entries.append((0x1001, len(unique_param_lists), type_list_off_start))
    map_entries.extend([
        (0x2001, 7, code_off_start),
        (0x2002, len(strings), string_data_off_start),
        (0x2000, 2, class_data_off_start),
        (0x1000, 1, map_off),
    ])

    data_buf += struct.pack("<I", len(map_entries))
    for m_type, m_size, m_off in map_entries:
        data_buf += struct.pack("<HHII", m_type, 0, m_size, m_off)

    file_size = data_off + len(data_buf)
    data_size = len(data_buf)

    string_ids_blob = b"".join(struct.pack("<I", o) for o in string_data_offs)
    type_ids_blob = b"".join(struct.pack("<I", s_idx[d]) for d in type_descs)
    proto_ids_blob = b"".join(
        struct.pack("<III", s_idx[sh], t_idx[ret], proto_param_offs.get(params, 0))
        for sh, ret, params in protos
    )
    field_ids_blob = b"".join(
        struct.pack("<HHI", t_idx[c], t_idx[t], s_idx[n]) for c, t, n in fields
    )
    method_ids_blob = b"".join(
        struct.pack("<HHI", t_idx[c], p_idx[sig], s_idx[n]) for c, n, sig in methods
    )

    class_defs_blob = struct.pack(
        "<IIIIIIII",
        t_idx["Lcom/storytold/officebreak/MainActivity;"],
        0x0001,
        t_idx["Landroid/app/Activity;"],
        0,
        s_idx["MainActivity.java"],
        0,
        ma_class_data_off,
        0,
    ) + struct.pack(
        "<IIIIIIII",
        t_idx["Lcom/storytold/officebreak/WebBridge;"],
        0x0001,
        t_idx["Landroid/webkit/WebViewClient;"],
        0,
        s_idx["MainActivity.java"],
        0,
        wb_class_data_off,
        0,
    )

    body_after_hdr = (
        string_ids_blob
        + type_ids_blob
        + proto_ids_blob
        + field_ids_blob
        + method_ids_blob
        + class_defs_blob
        + bytes(data_buf)
    )

    hdr_prefix = b"dex\n039\x00"
    hdr_tail = struct.pack(
        "<IIIIIIIIIIIIIIIIIIII",
        file_size,
        0x70,
        0x12345678,
        0,
        0,
        map_off,
        len(strings),
        string_ids_off,
        len(type_descs),
        type_ids_off,
        len(protos),
        proto_ids_off,
        len(fields),
        field_ids_off,
        len(methods),
        method_ids_off,
        2,
        class_defs_off,
        data_size,
        data_off,
    )

    sha1_digest = hashlib.sha1(hdr_tail + body_after_hdr).digest()
    adler = zlib.adler32(sha1_digest + hdr_tail + body_after_hdr) & 0xFFFFFFFF
    dex = hdr_prefix + struct.pack("<I", adler) + sha1_digest + hdr_tail + body_after_hdr
    assert len(dex) == file_size
    return dex


EXPECTED_CERT_SHA256 = "ec0ae2212f71f3d6af0220f2ff45bd49f490f2d715e4118324cdb3dbc1336fb0"


def generate_signing_key_and_cert():
    candidate_dirs = [
        Path("/working_dir/c_d5225aa418a25b21/.signing-molten"),
        Path("/working_dir/c_d5225aa418a25b21/artifacts/file_generation/ttl=63d/intermediate/signing"),
        Path("/tmp"),
    ]
    for d in candidate_dirs:
        key_cache = d / "zenithal_v3_4096_key.pem"
        cert_cache = d / "zenithal_v3_4096_cert.pem"
        if key_cache.exists() and cert_cache.exists():
            priv_key = serialization.load_pem_private_key(key_cache.read_bytes(), password=None)
            cert = x509.load_pem_x509_certificate(cert_cache.read_bytes())
            cert_der = cert.public_bytes(serialization.Encoding.DER)
            actual_sha256 = hashlib.sha256(cert_der).hexdigest()
            if actual_sha256 != EXPECTED_CERT_SHA256:
                raise RuntimeError(
                    f"CRITICAL: Signing certificate SHA-256 ({actual_sha256}) does not match pinned "
                    f"release identity ({EXPECTED_CERT_SHA256}). Refusing to build incompatible update!"
                )
            return priv_key, cert
    raise RuntimeError("Signing key missing! Do not silently generate a new signing key (Rule 4 / T0.2).")


def build_zipaligned_unsigned_apk(all_entries: list[tuple[str, bytes, bool]]) -> tuple[bytes, int, int]:
    local_buf = bytearray()
    central_buf = bytearray()
    num_entries = len(all_entries)

    for name, raw_data, compress in all_entries:
        name_bytes = name.encode("utf-8")
        crc = zlib.crc32(raw_data) & 0xFFFFFFFF
        uncomp_size = len(raw_data)
        if compress:
            comp_obj = zlib.compressobj(level=6, method=zlib.DEFLATED, wbits=-15)
            comp_data = comp_obj.compress(raw_data) + comp_obj.flush()
            method = 8
        else:
            comp_data = raw_data
            method = 0
        comp_size = len(comp_data)

        local_header_off = len(local_buf)
        data_start_without_extra = local_header_off + 30 + len(name_bytes)
        if not compress:
            pad = (4 - (data_start_without_extra % 4)) % 4
            extra = (struct.pack("<HH", 0xD935, pad) + (b"\x00" * pad)) if pad > 0 else b""
        else:
            extra = b""

        lhdr = struct.pack(
            "<IHHHHHIIIHH",
            0x04034B50, 0, 0, method, 0x0821, 0x0221,
            crc, comp_size, uncomp_size, len(name_bytes), len(extra),
        )
        local_buf += lhdr + name_bytes + extra + comp_data

        chdr = struct.pack(
            "<IHHHHHHIIIHHHHHII",
            0x02014B50, 0x0300, 0, 0, method, 0x0821, 0x0221,
            crc, comp_size, uncomp_size, len(name_bytes),
            0, 0, 0, 0, 0, local_header_off,
        )
        central_buf += chdr + name_bytes

    cd_offset = len(local_buf)
    cd_size = len(central_buf)
    eocd_offset = cd_offset + cd_size
    eocd = struct.pack("<IHHHHIIH", 0x06054B50, 0, 0, num_entries, num_entries, cd_size, cd_offset, 0)
    return bytes(local_buf) + bytes(central_buf) + eocd, cd_offset, eocd_offset


def lp_bytes(b: bytes) -> bytes:
    return struct.pack("<I", len(b)) + b


def compute_apk_merkle_digest(section1: bytes, section3: bytes, section4: bytes, hash_cls) -> bytes:
    chunk_size = 1024 * 1024
    chunk_digests = []
    for sec in (section1, section3, section4):
        for off in range(0, len(sec), chunk_size):
            chunk = sec[off : off + chunk_size]
            h = hash_cls()
            h.update(b"\xa5")
            h.update(struct.pack("<I", len(chunk)))
            h.update(chunk)
            chunk_digests.append(h.digest())
    top = hash_cls()
    top.update(b"\x5a")
    top.update(struct.pack("<I", len(chunk_digests)))
    for d in chunk_digests:
        top.update(d)
    return top.digest()


def sign_apk_v2_and_v3(zip_bytes: bytes, cd_offset: int, eocd_offset: int, priv_key, cert) -> bytes:
    section1 = zip_bytes[:cd_offset]
    section3 = zip_bytes[cd_offset:eocd_offset]
    section4 = bytearray(zip_bytes[eocd_offset:])
    struct.pack_into("<I", section4, 16, cd_offset)

    top_sha512 = compute_apk_merkle_digest(section1, section3, bytes(section4), hashlib.sha512)

    algo_id = 0x0104
    digest_entry = lp_bytes(struct.pack("<I", algo_id) + lp_bytes(top_sha512))
    digests_seq = lp_bytes(digest_entry)

    cert_der = cert.public_bytes(serialization.Encoding.DER)
    certs_seq = lp_bytes(lp_bytes(cert_der))
    additional_attrs = struct.pack("<I", 0)

    pub_key_der = priv_key.public_key().public_bytes(
        encoding=serialization.Encoding.DER,
        format=serialization.PublicFormat.SubjectPublicKeyInfo,
    )

    # 1) APK Signature Scheme v2 Block (0x7109871A)
    v2_signed_data = digests_seq + certs_seq + additional_attrs
    v2_sig_bytes = priv_key.sign(v2_signed_data, padding.PKCS1v15(), hashes.SHA512())
    v2_sig_entry = lp_bytes(struct.pack("<I", algo_id) + lp_bytes(v2_sig_bytes))
    v2_sigs_seq = lp_bytes(v2_sig_entry)
    v2_signer = lp_bytes(v2_signed_data) + v2_sigs_seq + lp_bytes(pub_key_der)
    v2_value = lp_bytes(lp_bytes(v2_signer))
    v2_pair_body = struct.pack("<I", 0x7109871A) + v2_value
    v2_pair = struct.pack("<Q", len(v2_pair_body)) + v2_pair_body

    # 2) APK Signature Scheme v3 Block (0xF05368C0)
    sdk_range = struct.pack("<II", 28, 0x7FFFFFFF)
    v3_signed_data = digests_seq + certs_seq + sdk_range + additional_attrs
    v3_sig_bytes = priv_key.sign(v3_signed_data, padding.PKCS1v15(), hashes.SHA512())
    v3_sig_entry = lp_bytes(struct.pack("<I", algo_id) + lp_bytes(v3_sig_bytes))
    v3_sigs_seq = lp_bytes(v3_sig_entry)
    v3_signer = lp_bytes(v3_signed_data) + sdk_range + v3_sigs_seq + lp_bytes(pub_key_der)
    v3_value = lp_bytes(lp_bytes(v3_signer))
    v3_pair_body = struct.pack("<I", 0xF05368C0) + v3_value
    v3_pair = struct.pack("<Q", len(v3_pair_body)) + v3_pair_body

    pairs = v2_pair + v3_pair

    rem = (cd_offset + len(pairs) + 32) % 4096
    if rem != 0:
        pad_needed = (4096 - rem) % 4096
        if pad_needed < 12:
            pad_needed += 4096
        pad_val_len = pad_needed - 12
        pad_body = struct.pack("<I", 0x42726577) + (b"\x00" * pad_val_len)
        pairs += struct.pack("<Q", len(pad_body)) + pad_body

    size_field = len(pairs) + 24
    apk_sig_block = (
        struct.pack("<Q", size_field)
        + pairs
        + struct.pack("<Q", size_field)
        + b"APK Sig Block 42"
    )

    new_cd_offset = cd_offset + len(apk_sig_block)
    new_eocd = bytearray(zip_bytes[eocd_offset:])
    struct.pack_into("<I", new_eocd, 16, new_cd_offset)
    return section1 + apk_sig_block + section3 + bytes(new_eocd)


def build_debug_apk(project_root: Path, out_apk_path: Path) -> None:
    axml = build_axml_manifest()
    arsc = build_resources_arsc()
    dex = build_classes_dex()

    ico_candidates = [
        project_root / "officebreak-icon.png",
        project_root / "docbreak-icon.png",
        project_root / "wordcraft-fa59e09a3f921e03.ico",
    ]
    ico_path = next((p for p in ico_candidates if p.exists()), project_root / "docbreak-icon.png")
    icon_img = Image.open(ico_path).convert("RGBA")
    icon_buf = tempfile.SpooledTemporaryFile()
    icon_img.resize((192, 192), Image.Resampling.LANCZOS).save(icon_buf, format="PNG")
    icon_buf.seek(0)
    icon_png = icon_buf.read()

    app_metadata = b"appMetadataVersion=1.1\nandroidGradlePluginVersion=8.9.1\n"
    payload_entries = [
        ("META-INF/com/android/build/gradle/app-metadata.properties", app_metadata, True),
        ("classes.dex", dex, False),
        ("AndroidManifest.xml", axml, True),
        ("res/drawable/ic_launcher.png", icon_png, False),
        ("resources.arsc", arsc, False),
    ]

    SUITE_ASSET_FILES = [
        "index.html",
        "migrate.html",
        "android-bridge.js",
        "office-break-shared.js",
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
        src_p = project_root / asset_file
        if src_p.exists():
            data = src_p.read_bytes()
            payload_entries.append((f"assets/public/{asset_file}", data, True))

    fonts_dir = project_root / "fonts"
    ALL_FONT_FILES = [
        "Arial-Regular.ttf", "Arial-Bold.ttf", "Arial-Italic.ttf", "Arial-BoldItalic.ttf",
        "Helvetica-Regular.otf", "Helvetica-Bold.otf",
        "TimesNewRoman-Regular.ttf", "TimesNewRoman-Bold.ttf", "TimesNewRoman-Italic.ttf",
        "CourierNew-Regular.ttf", "CourierNew-Bold.ttf",
        "Georgia-Regular.otf", "Georgia-Bold.otf", "Georgia-Italic.otf",
        "Verdana-Regular.ttf", "Verdana-Bold.ttf",
        "Tahoma-Regular.ttf", "Tahoma-Bold.ttf",
        "TrebuchetMS-Regular.otf", "TrebuchetMS-Bold.otf",
        "Garamond-Regular.otf", "Garamond-Bold.otf", "Garamond-Italic.otf",
        "PalatinoLinotype-Regular.otf", "PalatinoLinotype-Bold.otf",
        "BookmanOldStyle-Regular.otf", "BookmanOldStyle-Bold.otf",
        "Impact-Regular.otf",
        "SegoeUI-Regular.otf", "SegoeUI-Bold.otf",
        "Consolas-Regular.ttf", "Consolas-Bold.ttf",
        "Inter-Regular.otf", "Inter-Bold.otf",
        "Roboto-Regular.ttf", "Roboto-Bold.ttf",
        "Caladea-Regular.ttf", "Caladea-Bold.ttf", "Caladea-Italic.ttf",
        "Carlito-Regular.ttf", "Carlito-Bold.ttf", "Carlito-Italic.ttf",
        "LiberationSans-Regular.ttf", "LiberationSans-Bold.ttf",
        "LiberationSerif-Regular.ttf", "LiberationSerif-Bold.ttf",
        "LiberationMono-Regular.ttf",
        "C059-Roman.otf", "C059-Bold.otf",
        "P052-Roman.otf", "P052-Bold.otf",
        "URWGothic-Book.otf", "URWGothic-Demi.otf",
        "URWBookman-Light.otf", "URWBookman-Demi.otf",
        "Z003-MediumItalic.otf",
        "OfficeBreak-Popular.ttc",
    ]
    for fname in ALL_FONT_FILES:
        font_file = fonts_dir / fname
        if font_file.exists():
            fdata = font_file.read_bytes()
            payload_entries.append((f"assets/public/fonts/{fname}", fdata, True))

    priv_key, cert = generate_signing_key_and_cert()
    unsigned_zip, cd_off, eocd_off = build_zipaligned_unsigned_apk(payload_entries)
    signed_apk = sign_apk_v2_and_v3(unsigned_zip, cd_off, eocd_off, priv_key, cert)

    out_apk_path.parent.mkdir(parents=True, exist_ok=True)
    out_apk_path.write_bytes(signed_apk)


if __name__ == "__main__":
    root = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else Path.cwd()
    out = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else (root / "OfficeBreak-v2_5_4_NEWKEY_DO_NOT_INSTALL_OVER_OLD.apk")
    build_debug_apk(root, out)
