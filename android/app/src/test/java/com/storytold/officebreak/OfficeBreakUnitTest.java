package com.storytold.officebreak;

import org.junit.After;
import org.junit.Before;
import org.junit.Test;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.IOException;
import java.util.Arrays;
import java.util.List;
import java.util.Random;
import static org.junit.Assert.*;

/**
 * Section 8.1 Automated Java Unit Tests (JUnit 4, no device required):
 * - Chunk writer assembles identical bytes for sizes 0, 1, 256 KB - 1, 256 KB, 256 KB + 1, 5 MB
 * - readChunk offsets at boundaries
 * - Token registry rejects unknown/expired tokens
 * - TTS sentence splitter never exceeds max length and never drops text
 * - Save session cleans temp files on failure
 */
public class OfficeBreakUnitTest {
    private File tempDir;
    private ChunkSessionManager manager;

    @Before
    public void setUp() {
        tempDir = new File(System.getProperty("java.io.tmpdir"), "ob_junit_" + System.nanoTime());
        assertTrue(tempDir.mkdirs());
        manager = new ChunkSessionManager(tempDir);
    }

    @After
    public void tearDown() {
        if (tempDir != null && tempDir.exists()) {
            File[] files = tempDir.listFiles();
            if (files != null) {
                for (File f : files) {
                    //noinspection ResultOfMethodCallIgnored
                    f.delete();
                }
            }
            //noinspection ResultOfMethodCallIgnored
            tempDir.delete();
        }
    }

    @Test
    public void testChunkWriterRoundTripSizes() throws IOException {
        int[] testSizes = new int[] {
            0,
            1,
            (256 * 1024) - 1,
            256 * 1024,
            (256 * 1024) + 1,
            5 * 1024 * 1024
        };
        Random rng = new Random(42L);

        for (int size : testSizes) {
            byte[] expected = new byte[size];
            rng.nextBytes(expected);

            String saveId = manager.beginSave("doc_1", "test.docx", "application/octet-stream", "saveas");
            int off = 0;
            while (off < size) {
                int len = Math.min(ChunkSessionManager.MAX_WRITE_CHUNK_BYTES, size - off);
                byte[] slice = Arrays.copyOfRange(expected, off, off + len);
                manager.writeChunk(saveId, slice);
                off += len;
            }
            ByteArrayOutputStream out = new ByteArrayOutputStream(size);
            manager.copyTempToStreamAndClean(saveId, out);
            assertArrayEquals("Mismatch for size " + size, expected, out.toByteArray());
        }
    }

    @Test
    public void testReadChunkBoundaryOffsetsAndTokenExpiry() throws IOException {
        int total = (512 * 1024) + 137;
        byte[] payload = new byte[total];
        new Random(99L).nextBytes(payload);

        String token = manager.registerReadBytes("sample.xlsx", "application/octet-stream", true, "content://test/1", payload);
        byte[] c1 = manager.readChunkBytes(token, 0, 512 * 1024);
        assertEquals(512 * 1024, c1.length);
        assertArrayEquals(Arrays.copyOfRange(payload, 0, 512 * 1024), c1);

        byte[] c2 = manager.readChunkBytes(token, 512 * 1024, 512 * 1024);
        assertEquals(137, c2.length);
        assertArrayEquals(Arrays.copyOfRange(payload, 512 * 1024, total), c2);

        byte[] c3 = manager.readChunkBytes(token, total, 1024);
        assertEquals(0, c3.length);

        manager.releaseReadToken(token);
        try {
            manager.readChunkBytes(token, 0, 64);
            fail("Expected IllegalArgumentException for released token");
        } catch (IllegalArgumentException expected) {
            assertTrue(expected.getMessage().contains("Unknown or expired token"));
        }

        try {
            manager.readChunkBytes("tok_nonexistent_12345", 0, 64);
            fail("Expected IllegalArgumentException for unknown token");
        } catch (IllegalArgumentException expected) {
            assertTrue(expected.getMessage().contains("Unknown or expired token"));
        }
    }

    @Test
    public void testSaveSessionCleansTempFileOnFailure() throws IOException {
        String saveId = manager.beginSave("doc_fail", "fail.pptx", "application/octet-stream", "saveas");
        ChunkSessionManager.SaveSession session = manager.getSaveSession(saveId);
        assertNotNull(session);
        File tempFile = session.tempFile;
        assertTrue(tempFile.exists());

        // Writing a chunk > 256 KB must fail and automatically delete the temp file
        byte[] oversized = new byte[ChunkSessionManager.MAX_WRITE_CHUNK_BYTES + 1];
        try {
            manager.writeChunk(saveId, oversized);
            fail("Expected IOException for oversized write chunk");
        } catch (IOException expected) {
            assertFalse("Temp file must be deleted on failure", tempFile.exists());
            assertNull("Session must be removed on failure", manager.getSaveSession(saveId));
        }
    }

    @Test
    public void testTtsSentenceSplitterPreservesAllTextAndRespectsMaxLength() {
        String sample = "First sentence ends here. Second sentence is a bit longer! "
            + "Third question? Fourth clause; fifth clause, and an unbroken_word_"
            + "01234567890123456789012345678901234567890123456789. Final sentence.";
        int[] limits = new int[] { 20, 45, 100, 3900 };

        for (int maxLen : limits) {
            List<String> parts = TtsSentenceSplitter.splitText(sample, maxLen);
            StringBuilder reconstructed = new StringBuilder();
            for (String p : parts) {
                assertTrue("Chunk length " + p.length() + " exceeded " + maxLen, p.length() <= maxLen);
                reconstructed.append(p);
            }
            assertEquals("Text was dropped or altered at maxLen=" + maxLen, sample, reconstructed.toString());
        }
    }

    @Test
    public void testOriginMigrationSeededFixtureAndRefuseTwice() throws IOException {
        File filesDir = new File(tempDir, "app_files");
        MigrationManager mig = new MigrationManager(filesDir);
        assertFalse(mig.isMigrationDone());

        // Seeded fixture: 2 settings + 1 binary project (600 KB across 3 chunks)
        mig.saveSettingsJson("{\"officebreak.autosave\":\"true\",\"officebreak.dpi\":\"100\"}");
        byte[] projectBytes = new byte[600 * 1024];
        new Random(77L).nextBytes(projectBytes);

        mig.beginItem("proj_seeded_1");
        int off = 0;
        while (off < projectBytes.length) {
            int len = Math.min(MigrationManager.MAX_MIGRATION_CHUNK, projectBytes.length - off);
            mig.writeItemChunk("proj_seeded_1", Arrays.copyOfRange(projectBytes, off, off + len));
            off += len;
        }
        mig.endItem("proj_seeded_1");
        mig.completeExport("{\"hasSettings\":true,\"items\":[{\"itemKey\":\"proj_seeded_1\",\"byteLength\":614400}]}");

        assertTrue(mig.isMigrationDone());
        assertTrue(mig.hasPendingImport());
        assertArrayEquals(projectBytes, mig.readMigrationFile("proj_seeded_1.bin"));

        // O7: Must refuse to run migration a second time!
        try {
            mig.beginItem("proj_second_attempt");
            fail("Expected IllegalStateException when running migration a second time (O7)");
        } catch (IllegalStateException expected) {
            assertTrue(expected.getMessage().contains("already completed"));
        }

        // Cleanup removes payload & manifest files while preserving migration_done marker
        mig.cleanupMigratedFiles();
        assertTrue(mig.isMigrationDone());
        assertFalse(mig.hasPendingImport());
        assertNull(mig.readMigrationFile("proj_seeded_1.bin"));
    }

    @Test
    public void testRecentFilesManagerDeduplicationAndEviction() {
        File filesDir = new File(tempDir, "recent_test");
        assertTrue(filesDir.mkdirs());
        RecentFilesManager rfm = new RecentFilesManager(filesDir);

        for (int i = 1; i <= 30; i++) {
            rfm.recordRecent("doc_" + i, "content://saf/doc_" + i, "File" + i + ".docx",
                "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
                1024L * i, true, 1000L + i);
        }
        assertEquals("Must cap at MAX_RECENT_FILES (25)", 25, rfm.getEntries().size());
        assertEquals("Most recent must be first", "doc_30", rfm.getEntries().get(0).docId);
        assertNull("Oldest evicted entry doc_1 must be gone", rfm.findByDocIdOrUri("doc_1"));

        // Re-opening doc_10 must deduplicate and move it to index 0
        rfm.recordRecent("doc_10", "content://saf/doc_10", "File10_Updated.docx",
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            9999L, true, 5000L);
        assertEquals(25, rfm.getEntries().size());
        assertEquals("doc_10", rfm.getEntries().get(0).docId);
        assertEquals("File10_Updated.docx", rfm.getEntries().get(0).displayName);

        // Reload from disk and verify persistence
        RecentFilesManager reloaded = new RecentFilesManager(filesDir);
        assertEquals(25, reloaded.getEntries().size());
        assertEquals("doc_10", reloaded.getEntries().get(0).docId);
        assertTrue(reloaded.removeByUri("content://saf/doc_10"));
        assertEquals(24, reloaded.getEntries().size());
    }
}
