package com.storytold.officebreak;

import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Iterator;
import java.util.List;

/**
 * B2: Manages per-document recent files with persisted SAF content:// URIs,
 * automatic deduplication by URI/docId, and LRU eviction above MAX_RECENT_FILES.
 */
public class RecentFilesManager {
    public static final int MAX_RECENT_FILES = 25;

    public static final class RecentEntry {
        public final String docId;
        public final String uriString;
        public final String displayName;
        public final String mime;
        public final long size;
        public final boolean writable;
        public final long lastOpenedMs;

        public RecentEntry(String docId, String uriString, String displayName,
                           String mime, long size, boolean writable, long lastOpenedMs) {
            this.docId = docId != null ? docId : "";
            this.uriString = uriString != null ? uriString : "";
            this.displayName = displayName != null ? displayName : "Document.docx";
            this.mime = mime != null ? mime : "application/octet-stream";
            this.size = size;
            this.writable = writable;
            this.lastOpenedMs = lastOpenedMs;
        }

        public String toJsonObjectString() {
            return "{"
                + "\"docId\":\"" + escapeJson(docId) + "\","
                + "\"uri\":\"" + escapeJson(uriString) + "\","
                + "\"name\":\"" + escapeJson(displayName) + "\","
                + "\"mime\":\"" + escapeJson(mime) + "\","
                + "\"size\":" + size + ","
                + "\"writable\":" + writable + ","
                + "\"lastOpenedMs\":" + lastOpenedMs
                + "}";
        }
    }

    private final File storageFile;
    private final List<RecentEntry> entries = new ArrayList<RecentEntry>();

    public RecentFilesManager(File filesDir) {
        this.storageFile = new File(filesDir, "recent_saf_uris_v1.tsv");
        loadFromDisk();
    }

    private static String escapeJson(String s) {
        if (s == null) return "";
        return s.replace("\\", "\\\\")
                .replace("\"", "\\\"")
                .replace("\n", "\\n")
                .replace("\r", "\\r");
    }

    private static String sanitizeField(String s) {
        if (s == null) return "";
        return s.replace("\t", " ").replace("\n", " ").replace("\r", " ");
    }

    public synchronized void recordRecent(String docId, String uriString, String displayName,
                                          String mime, long size, boolean writable, long timestampMs) {
        if (uriString == null || uriString.trim().isEmpty()) {
            throw new IllegalArgumentException("URI string cannot be empty");
        }
        Iterator<RecentEntry> it = entries.iterator();
        while (it.hasNext()) {
            RecentEntry e = it.next();
            if (e.uriString.equals(uriString) ||
                (docId != null && !docId.isEmpty() && docId.equals(e.docId))) {
                it.remove();
            }
        }
        entries.add(0, new RecentEntry(docId, uriString, displayName, mime, size, writable, timestampMs));
        while (entries.size() > MAX_RECENT_FILES) {
            entries.remove(entries.size() - 1);
        }
        saveToDisk();
    }

    public synchronized boolean removeByUri(String uriString) {
        if (uriString == null) return false;
        boolean removed = false;
        Iterator<RecentEntry> it = entries.iterator();
        while (it.hasNext()) {
            RecentEntry e = it.next();
            if (uriString.equals(e.uriString)) {
                it.remove();
                removed = true;
            }
        }
        if (removed) {
            saveToDisk();
        }
        return removed;
    }

    public synchronized RecentEntry findByDocIdOrUri(String key) {
        if (key == null || key.isEmpty()) return null;
        for (RecentEntry e : entries) {
            if (key.equals(e.docId) || key.equals(e.uriString)) {
                return e;
            }
        }
        return null;
    }

    public synchronized List<RecentEntry> getEntries() {
        return Collections.unmodifiableList(new ArrayList<RecentEntry>(entries));
    }

    public synchronized String toJsonArrayString() {
        StringBuilder sb = new StringBuilder("[");
        for (int i = 0; i < entries.size(); i++) {
            if (i > 0) sb.append(",");
            sb.append(entries.get(i).toJsonObjectString());
        }
        sb.append("]");
        return sb.toString();
    }

    private synchronized void saveToDisk() {
        StringBuilder sb = new StringBuilder();
        for (RecentEntry e : entries) {
            sb.append(sanitizeField(e.docId)).append('\t')
              .append(sanitizeField(e.uriString)).append('\t')
              .append(sanitizeField(e.displayName)).append('\t')
              .append(sanitizeField(e.mime)).append('\t')
              .append(e.size).append('\t')
              .append(e.writable ? "1" : "0").append('\t')
              .append(e.lastOpenedMs).append('\n');
        }
        try (FileOutputStream fos = new FileOutputStream(storageFile, false)) {
            fos.write(sb.toString().getBytes(StandardCharsets.UTF_8));
            fos.flush();
        } catch (IOException ignored) {
            // Safe: in-memory list remains intact if disk write fails in restricted test sandbox
        }
    }

    private synchronized void loadFromDisk() {
        entries.clear();
        if (!storageFile.exists() || !storageFile.isFile()) return;
        try (FileInputStream fis = new FileInputStream(storageFile)) {
            byte[] raw = new byte[(int) storageFile.length()];
            int read = fis.read(raw);
            if (read <= 0) return;
            String content = new String(raw, 0, read, StandardCharsets.UTF_8);
            String[] lines = content.split("\n");
            for (String line : lines) {
                if (line.trim().isEmpty()) continue;
                String[] parts = line.split("\t", -1);
                if (parts.length >= 7) {
                    entries.add(new RecentEntry(
                        parts[0],
                        parts[1],
                        parts[2],
                        parts[3],
                        Long.parseLong(parts[4]),
                        "1".equals(parts[5]),
                        Long.parseLong(parts[6])
                    ));
                }
            }
        } catch (Exception ignored) {
            // Safe: corrupted cache file is ignored and overwritten on next recordRecent
        }
    }
}
