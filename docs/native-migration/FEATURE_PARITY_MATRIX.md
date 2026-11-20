# Office Break — Feature Parity Matrix (`ZEN-AUDIT-001`)

| Feature | Current Location | Current Layer | Dependencies | Target Native Destination | Migration Phase | Test Requirement |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **Home Hub & Sidebar Navigation** | `index.html`, `molten-motion.js` | Web (HTML/CSS/JS) | IndexedDB, Molten CSS | `feature/home` (Jetpack Compose) | Phase 1 | UI/navigation & state tests |
| **Template Gallery (18 templates)** | `index.html` | Web | Bundled template generators | `feature/home` + `core/files` | Phase 1 | Template creation round-trip |
| **Document Feed (Search, Sort, Tags, Favorites)** | `index.html`, `office-break-shared.js` | Web | IndexedDB (`ob_projects`) | `feature/documents` + `core/database` (Room) | Phase 1–2 | Room migration & query tests |
| **Delete Confirmation Modal (`DELETE FILE?`)** | `index.html` | Web | `obRequestDeleteProject` | `feature/documents` (Compose Dialog) | Phase 1 | Modal cancel/back/confirm tests |
| **Rename & Duplicate Collision Check** | `index.html`, `office-break-shared.js` | Web | IndexedDB | `feature/documents` + `core/files` | Phase 1–2 | Collision & rename unit tests |
| **Multi-Tab Registry & Drag-Reorder** | `index.html` (`__obOpenTabs`) | Web | Iframes + `postMessage` | `feature/home` ViewModel + Compose TabRow | Phase 1 & 4 | Multi-doc state & reorder tests |
| **Settings (AutoSave, Reduce Glass, Per-App Light/Dark)** | `index.html` | Web | `localStorage` | `feature/settings` + `core/datastore` | Phase 1–2 | Preference migration tests |
| **SAF Open / Import (`.docx`, `.doc`, `.odt`, `.rtf`, `.md`, `.txt`, `.xlsx`, `.xls`, `.csv`, `.tsv`, `.ods`, `.pptx`, `.ppt`, `.odp`)** | `MainActivity.java`, `ObNative.java`, `ChunkSessionManager.java`, `android-bridge.js` | Hybrid (Java + JS) | Android SAF, `ContentResolver` | `core/files` (Kotlin `FileService`, zero JS) | Phase 2 | Large-file (40 MB+) SHA-256 test |
| **SAF Save & Persisted URI Write-back** | `MainActivity.java`, `ChunkSessionManager.java`, `android-bridge.js` | Hybrid | Android SAF | `core/files` (atomic stream write) | Phase 2 | Atomic save & failure cleanup |
| **Native Share Sheet (`FileProvider`)** | `MainActivity.java`, `ObNative.java` | Native Java | `androidx.core.content.FileProvider` | `core/platform` | Phase 2 | Share URI grant verification |
| **Persisted Recent Files (25-entry LRU)** | `RecentFilesManager.java`, `ObNative.java` | Native Java | `filesDir` JSON | `core/database` (Room) | Phase 2 | LRU eviction & missing-URI test |
| **Android App Shortcuts (`shortcuts.xml`)** | `MainActivity.java`, `res/xml/shortcuts.xml` | Native Java | `Intent` extras | `app/` Navigation deep links | Phase 1–2 | Shortcut launch tests |
| **Android Back Navigation (`OnBackPressedCallback`)** | `MainActivity.java`, `index.html` | Hybrid | `androidx.activity` | Native Compose `BackHandler` | Phase 1 | Modal/editor back-stack test |
| **Clipboard, Dictation & TTS Read-Aloud** | `MainActivity.java`, `ObNative.java`, `TtsSentenceSplitter.java` | Native Java | Android `ClipboardManager`, `SpeechRecognizer`, `TextToSpeech` | `core/platform` | Phase 2 | TTS splitter & intent tests |
| **Doc Break Editor (Word)** | `docbreak-engine.html` + `wordcraft-web` WASM | WebGL2 WASM | `wordcraft-web` 0.18.1 | `editor/wordcraft` (Native Rust + JNI/Compose) | Phase 3–4 | DOCX round-trip corpus |
| **Eclipse Break Editor (Excel)** | `gridcraft-engine.html` + `gridcraft-web` WASM | WebGL2 WASM | `gridcraft-web` 0.19.1 | `editor/gridcraft` (Native Rust + JNI/Compose) | Phase 4 | XLSX formula/chart corpus |
| **Slide Break Editor (PowerPoint)** | `deckcraft-engine.html` + `deckcraft-web` WASM | WebGL2 WASM | `deckcraft-web` 0.18.1 | `editor/deckcraft` (Native Rust + JNI/Compose) | Phase 4 | PPTX slide/theme corpus |
| **Molten Silica Material & Motion (`MS-MOTION-001`)** | `index.html`, `molten-motion.js` | Web (CSS/JS) | `backdrop-filter`, spring physics | `core/design` (Compose `RenderEffect` / AGSL) | Phase 1 & 5 | Reduced-motion & 60 FPS checks |
