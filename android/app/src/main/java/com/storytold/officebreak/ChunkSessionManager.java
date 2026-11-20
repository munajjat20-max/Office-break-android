package com.storytold.officebreak;

import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.Arrays;
import java.util.Map;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;

/**
 * Manages N5 chunked file-read tokens and N6/N7 atomic temp-file write sessions.
 */
public class ChunkSessionManager {
    public static final int MAX_READ_CHUNK_BYTES = 512 * 1024;   // 512 KB
    public static final int MAX_WRITE_CHUNK_BYTES = 256 * 1024;  // 256 KB
    public static final long MAX_FILE_SIZE_BYTES = 512L * 1024L * 1024L; // 512 MB

    public static final class ReadTokenEntry {
        public final String token;
        public final String displayName;
        public final long size;
        public final String mime;
        public final boolean writable;
        public final String uriString;
        private final byte[] inMemoryBytes;
        private final File backingFile;

        public ReadTokenEntry(String token, String displayName, long size, String mime,
                              boolean writable, String uriString, byte[] inMemoryBytes, File backingFile) {
            this.token = token;
            this.displayName = displayName;
            this.size = size;
            this.mime = mime;
            this.writable = writable;
            this.uriString = uriString;
            this.inMemoryBytes = inMemoryBytes;
            this.backingFile = backingFile;
        }
    }

    public static final class SaveSession {
        public final String saveId;
        public final String docId;
        public final String suggestedName;
        public final String mime;
        public final String mode;
        public final File tempFile;
        private FileOutputStream stream;
        public long bytesWritten = 0L;
        public boolean closed = false;

        public SaveSession(String saveId, String docId, String suggestedName, String mime, String mode, File tempFile) throws IOException {
            this.saveId = saveId;
            this.docId = docId;
            this.suggestedName = suggestedName;
            this.mime = mime;
            this.mode = mode;
            this.tempFile = tempFile;
            this.stream = new FileOutputStream(tempFile, false);
        }

        public synchronized void write(byte[] chunk) throws IOException {
            if (closed || stream == null) {
                throw new IOException("Save session already closed");
            }
            if (chunk.length > MAX_WRITE_CHUNK_BYTES) {
                throw new IOException("Chunk exceeds 256 KB limit: " + chunk.length);
            }
            stream.write(chunk);
            bytesWritten += chunk.length;
        }

        public synchronized void finishWrite() throws IOException {
            if (!closed && stream != null) {
                stream.flush();
                stream.close();
                stream = null;
                closed = true;
            }
        }

        public synchronized void abortAndClean() {
            try {
                if (stream != null) {
                    stream.close();
                    stream = null;
                }
            } catch (IOException ignored) {
                // Safe to ignore close failure during abort cleanup
            }
            closed = true;
            if (tempFile != null && tempFile.exists()) {
                //noinspection ResultOfMethodCallIgnored
                tempFile.delete();
            }
        }
    }

    private final File cacheDir;
    private final Map<String, ReadTokenEntry> readTokens = new ConcurrentHashMap<>();
    private final Map<String, SaveSession> saveSessions = new ConcurrentHashMap<>();

    public ChunkSessionManager(File cacheDir) {
        this.cacheDir = cacheDir;
        if (!cacheDir.exists()) {
            //noinspection ResultOfMethodCallIgnored
            cacheDir.mkdirs();
        }
    }

    public String registerReadBytes(String displayName, String mime, boolean writable, String uriString, byte[] data) {
        if (data.length > MAX_FILE_SIZE_BYTES) {
            throw new IllegalArgumentException("File exceeds 512 MB limit");
        }
        String token = "tok_" + UUID.randomUUID().toString().replace("-", "");
        ReadTokenEntry entry = new ReadTokenEntry(token, displayName, data.length, mime, writable, uriString, data, null);
        readTokens.put(token, entry);
        return token;
    }

    public String registerReadFile(String displayName, String mime, boolean writable, String uriString, File file) {
        long sz = file.length();
        if (sz > MAX_FILE_SIZE_BYTES) {
            throw new IllegalArgumentException("File exceeds 512 MB limit (" + sz + " bytes)");
        }
        String token = "tok_" + UUID.randomUUID().toString().replace("-", "");
        ReadTokenEntry entry = new ReadTokenEntry(token, displayName, sz, mime, writable, uriString, null, file);
        readTokens.put(token, entry);
        return token;
    }

    public ReadTokenEntry getReadTokenEntry(String token) {
        return token == null ? null : readTokens.get(token);
    }

    public void releaseReadToken(String token) {
        if (token != null) {
            readTokens.remove(token);
        }
    }

    public byte[] readChunkBytes(String token, long offset, int length) throws IOException {
        if (token == null) {
            throw new IllegalArgumentException("Null token");
        }
        ReadTokenEntry entry = readTokens.get(token);
        if (entry == null) {
            throw new IllegalArgumentException("Unknown or expired token: " + token);
        }
        if (offset < 0 || length < 0) {
            throw new IllegalArgumentException("Negative offset or length");
        }
        int cappedLen = Math.min(length, MAX_READ_CHUNK_BYTES);
        if (entry.inMemoryBytes != null) {
            if (offset >= entry.inMemoryBytes.length || cappedLen == 0) {
                return new byte[0];
            }
            int end = (int) Math.min((long) entry.inMemoryBytes.length, offset + cappedLen);
            return Arrays.copyOfRange(entry.inMemoryBytes, (int) offset, end);
        }
        if (entry.backingFile != null) {
            if (offset >= entry.backingFile.length() || cappedLen == 0) {
                return new byte[0];
            }
            int toRead = (int) Math.min((long) cappedLen, entry.backingFile.length() - offset);
            byte[] buf = new byte[toRead];
            try (FileInputStream fis = new FileInputStream(entry.backingFile)) {
                long skipped = 0;
                while (skipped < offset) {
                    long s = fis.skip(offset - skipped);
                    if (s <= 0) break;
                    skipped += s;
                }
                int readTotal = 0;
                while (readTotal < toRead) {
                    int r = fis.read(buf, readTotal, toRead - readTotal);
                    if (r < 0) break;
                    readTotal += r;
                }
                return readTotal == toRead ? buf : Arrays.copyOf(buf, readTotal);
            }
        }
        return new byte[0];
    }

    public String beginSave(String docId, String suggestedName, String mime, String mode) throws IOException {
        String saveId = "save_" + UUID.randomUUID().toString().replace("-", "");
        File tempFile = new File(cacheDir, saveId + ".tmp");
        SaveSession session = new SaveSession(saveId, docId, suggestedName, mime, mode, tempFile);
        saveSessions.put(saveId, session);
        return saveId;
    }

    public void writeChunk(String saveId, byte[] chunk) throws IOException {
        SaveSession session = saveId == null ? null : saveSessions.get(saveId);
        if (session == null) {
            throw new IllegalArgumentException("Unknown saveId: " + saveId);
        }
        try {
            session.write(chunk);
        } catch (IOException e) {
            session.abortAndClean();
            saveSessions.remove(saveId);
            throw e;
        }
    }

    public File finalizeSaveToTempFile(String saveId) throws IOException {
        SaveSession session = saveId == null ? null : saveSessions.get(saveId);
        if (session == null) {
            throw new IllegalArgumentException("Unknown saveId: " + saveId);
        }
        try {
            session.finishWrite();
            return session.tempFile;
        } catch (IOException e) {
            session.abortAndClean();
            saveSessions.remove(saveId);
            throw e;
        }
    }

    public void copyTempToStreamAndClean(String saveId, OutputStream destStream) throws IOException {
        SaveSession session = saveId == null ? null : saveSessions.get(saveId);
        if (session == null) {
            throw new IllegalArgumentException("Unknown saveId: " + saveId);
        }
        try {
            session.finishWrite();
            byte[] buf = new byte[65536];
            try (InputStream is = new FileInputStream(session.tempFile);
                 OutputStream os = destStream) {
                int n;
                while ((n = is.read(buf)) >= 0) {
                    os.write(buf, 0, n);
                }
                os.flush();
            }
        } finally {
            session.abortAndClean();
            saveSessions.remove(saveId);
        }
    }

    public SaveSession getSaveSession(String saveId) {
        return saveId == null ? null : saveSessions.get(saveId);
    }

    public void abortSave(String saveId) {
        SaveSession s = saveId == null ? null : saveSessions.remove(saveId);
        if (s != null) {
            s.abortAndClean();
        }
    }
}
