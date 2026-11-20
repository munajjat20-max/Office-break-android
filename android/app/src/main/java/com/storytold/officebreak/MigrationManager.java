package com.storytold.officebreak;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;

/**
 * O3 / O7: Manages one-time origin migration from file:// IndexedDB/localStorage
 * into filesDir/migration/ and serves migrated files to https://appassets.androidplatform.net
 * via /__ob__/migrate/<name>. Strictly refuses to run migration twice once migration_done exists.
 */
public class MigrationManager {
    public static final String MIGRATION_DONE_MARKER = "migration_done";
    public static final String MANIFEST_FILE = "manifest.json";
    public static final String SETTINGS_FILE = "settings.json";
    public static final int MAX_MIGRATION_CHUNK = 256 * 1024;

    private final File migrationDir;
    private final Map<String, FileOutputStream> openStreams = new ConcurrentHashMap<>();

    public MigrationManager(File filesDir) {
        this.migrationDir = new File(filesDir, "migration");
        if (!this.migrationDir.exists()) {
            //noinspection ResultOfMethodCallIgnored
            this.migrationDir.mkdirs();
        }
    }

    public File getMigrationDir() {
        return migrationDir;
    }

    public synchronized boolean isMigrationDone() {
        return new File(migrationDir, MIGRATION_DONE_MARKER).exists();
    }

    public synchronized boolean hasPendingImport() {
        return isMigrationDone() && new File(migrationDir, MANIFEST_FILE).exists();
    }

    public synchronized void assertMigrationNotDone() {
        if (isMigrationDone()) {
            throw new IllegalStateException("Origin migration has already completed (O7 guard)");
        }
    }

    public static String sanitizeFileName(String key) {
        if (key == null || key.isEmpty()) {
            throw new IllegalArgumentException("Empty migration item key");
        }
        return key.replaceAll("[^a-zA-Z0-9._-]", "_");
    }

    public synchronized void beginItem(String itemKey) throws IOException {
        assertMigrationNotDone();
        String safe = sanitizeFileName(itemKey);
        File out = new File(migrationDir, safe + ".bin");
        FileOutputStream fos = new FileOutputStream(out, false);
        openStreams.put(safe, fos);
    }

    public synchronized void writeItemChunk(String itemKey, byte[] chunk) throws IOException {
        assertMigrationNotDone();
        if (chunk.length > MAX_MIGRATION_CHUNK) {
            throw new IOException("Migration chunk exceeds 256 KB limit: " + chunk.length);
        }
        String safe = sanitizeFileName(itemKey);
        FileOutputStream fos = openStreams.get(safe);
        if (fos == null) {
            throw new IOException("No open migration item for key: " + itemKey);
        }
        fos.write(chunk);
    }

    public synchronized void endItem(String itemKey) throws IOException {
        String safe = sanitizeFileName(itemKey);
        FileOutputStream fos = openStreams.remove(safe);
        if (fos != null) {
            fos.flush();
            fos.close();
        }
    }

    public synchronized void saveSettingsJson(String settingsJson) throws IOException {
        assertMigrationNotDone();
        File f = new File(migrationDir, SETTINGS_FILE);
        try (FileOutputStream fos = new FileOutputStream(f, false)) {
            fos.write((settingsJson != null ? settingsJson : "{}").getBytes(StandardCharsets.UTF_8));
            fos.flush();
        }
    }

    public synchronized void completeExport(String manifestJson) throws IOException {
        assertMigrationNotDone();
        for (FileOutputStream fos : openStreams.values()) {
            try { fos.close(); } catch (IOException ignored) {}
        }
        openStreams.clear();

        String body = (manifestJson != null && !manifestJson.trim().isEmpty()) ? manifestJson.trim() : "[]";
        if (!"[]".equals(body)) {
            File mf = new File(migrationDir, MANIFEST_FILE);
            try (FileOutputStream fos = new FileOutputStream(mf, false)) {
                fos.write(body.getBytes(StandardCharsets.UTF_8));
                fos.flush();
            }
        }
        File doneMarker = new File(migrationDir, MIGRATION_DONE_MARKER);
        try (FileOutputStream fos = new FileOutputStream(doneMarker, false)) {
            fos.write("done\n".getBytes(StandardCharsets.UTF_8));
            fos.flush();
        }
    }

    public synchronized byte[] readMigrationFile(String name) throws IOException {
        String safe = sanitizeFileName(name);
        File f = new File(migrationDir, safe);
        if (!f.exists() || !f.isFile()) {
            return null;
        }
        ByteArrayOutputStream baos = new ByteArrayOutputStream((int) f.length());
        byte[] buf = new byte[16384];
        try (FileInputStream fis = new FileInputStream(f)) {
            int n;
            while ((n = fis.read(buf)) >= 0) {
                baos.write(buf, 0, n);
            }
        }
        return baos.toByteArray();
    }

    /**
     * Deletes all migrated payload/manifest/settings files after import into the new https:// origin
     * while preserving migration_done so migration never runs a second time (O3 / O7).
     */
    public synchronized void cleanupMigratedFiles() {
        File[] files = migrationDir.listFiles();
        if (files == null) return;
        for (File f : files) {
            if (!MIGRATION_DONE_MARKER.equals(f.getName())) {
                //noinspection ResultOfMethodCallIgnored
                f.delete();
            }
        }
    }
}
