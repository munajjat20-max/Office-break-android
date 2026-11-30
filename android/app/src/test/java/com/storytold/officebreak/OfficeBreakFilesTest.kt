package com.storytold.officebreak

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.DataOutputStream
import java.io.File
import java.io.IOException

class OfficeBreakFilesTest {

    @get:Rule
    val folder = TemporaryFolder()

    private val mib = 1024L * 1024L

    @Test
    fun inputLimitFollowsFreeMemory() {
        assertEquals(16 * mib, OfficeBreakFiles.inputLimit(0))
        assertEquals(100 * mib, OfficeBreakFiles.inputLimit(600 * mib))
        assertEquals(256 * mib, OfficeBreakFiles.inputLimit(8192 * mib))
    }

    @Test
    fun copyStopsAtTheLimit() {
        val data = ByteArray(200_000) { it.toByte() }
        val out = ByteArrayOutputStream()
        assertEquals(200_000L, OfficeBreakFiles.copyLimited(ByteArrayInputStream(data), out, 200_000))
        assertArrayEquals(data, out.toByteArray())
        assertThrows(FileTooLargeException::class.java) {
            OfficeBreakFiles.copyLimited(ByteArrayInputStream(data), ByteArrayOutputStream(), 199_999)
        }
    }

    @Test
    fun folderLabelPrefersThePathOnDeviceStorage() {
        assertEquals("Documents/Office Break", OfficeBreakFiles.folderLabel("primary:Documents/Office Break", "Office Break"))
        assertEquals("Work", OfficeBreakFiles.folderLabel("1A2B-3C4D:Work", "Work"))
        assertEquals("your folder", OfficeBreakFiles.folderLabel("1A2B-3C4D:", null))
    }

    @Test
    fun pdfIsRecognisedByNameOrContent() {
        assertTrue(OfficeBreakFiles.isPdf("a.PDF", ByteArray(0)))
        assertTrue(OfficeBreakFiles.isPdf("renamed.docx", "%PDF-".toByteArray()))
        assertFalse(OfficeBreakFiles.isPdf("a.docx", "PK".toByteArray()))
    }

    @Test
    fun shareNamesKeepOtherLanguages() {
        assertEquals("Laporan Akhir – 报告.docx", OfficeBreakFiles.shareName("Laporan Akhir – 报告.docx"))
        assertEquals("a_b_c.docx", OfficeBreakFiles.shareName("a/b:c.docx"))
        assertEquals("hidden", OfficeBreakFiles.shareName("..hidden"))
        assertEquals("Document", OfficeBreakFiles.shareName("   "))
        val long = OfficeBreakFiles.shareName("报".repeat(200) + ".pptx")
        assertTrue(long.endsWith(".pptx"))
        assertTrue(long.toByteArray(Charsets.UTF_8).size <= 150)
    }

    @Test
    fun importedFontsNeverReplaceBundledFonts() {
        val bundled = setOf("Inter-Regular.otf")
        assertEquals("user_Inter-Regular.otf", OfficeBreakFiles.fontFileName("Inter-Regular.otf", bundled))
        assertEquals("user_inter-regular.OTF", OfficeBreakFiles.fontFileName("inter-regular.OTF", bundled))
        assertEquals("My_Font.ttf", OfficeBreakFiles.fontFileName("My Font.ttf", bundled))
        assertEquals("download.ttf", OfficeBreakFiles.fontFileName("download", bundled))
        assertEquals("CustomFont.ttf", OfficeBreakFiles.fontFileName("...", bundled))
    }

    private fun fontBytes(tags: List<String>, tableLength: Int = 4): ByteArray {
        val out = ByteArrayOutputStream()
        val data = DataOutputStream(out)
        data.writeInt(0x00010000)
        data.writeShort(tags.size)
        repeat(3) { data.writeShort(0) }
        val tableOffset = 12 + tags.size * 16
        for (tag in tags) {
            data.writeBytes(tag)
            data.writeInt(0)
            data.writeInt(tableOffset)
            data.writeInt(tableLength)
        }
        data.writeInt(0)
        return out.toByteArray()
    }

    @Test
    fun fontCheckRejectsBrokenFiles() {
        val tags = listOf("cmap", "head", "hhea", "hmtx", "maxp")
        assertTrue(OfficeBreakFiles.looksLikeFont(fontBytes(tags)))
        assertFalse(OfficeBreakFiles.looksLikeFont(fontBytes(tags.drop(1))))
        assertFalse(OfficeBreakFiles.looksLikeFont(fontBytes(tags, tableLength = 5000)))
        assertFalse(OfficeBreakFiles.looksLikeFont(byteArrayOf(0, 1, 0, 0)))
        assertFalse(OfficeBreakFiles.looksLikeFont(fontBytes(tags).copyOf(40)))
        assertFalse(OfficeBreakFiles.looksLikeFont("not a font at all".toByteArray()))
    }

    @Test
    fun failedWriteKeepsTheOldFile() {
        val target = folder.newFile("keep.txt").apply { writeText("old") }
        assertThrows(IOException::class.java) {
            OfficeBreakFiles.writeAtomically(target) { throw IOException("disk full") }
        }
        assertEquals("old", target.readText())
        assertFalse(File(target.parentFile, "keep.txt.part").exists())
        OfficeBreakFiles.writeAtomically(target) { it.write("new".toByteArray()) }
        assertEquals("new", target.readText())
    }

    @Test
    fun pendingSavesSurviveANewStoreInOrder() {
        val directory = File(folder.root, "pending")
        var now = 1000L
        val first = PendingSaveStore(directory) { now }
        val a = first.add("A.docx", byteArrayOf(1))
        now = 2000L
        val b = first.add("B 报告.docx", byteArrayOf(2, 3))

        val reopened = PendingSaveStore(directory)
        assertEquals(listOf(a, b), reopened.tokens())
        assertEquals("B 报告.docx", reopened.name(b))
        assertArrayEquals(byteArrayOf(2, 3), reopened.dataFile(b)!!.readBytes())

        reopened.remove(a)
        assertNull(reopened.dataFile(a))
        assertEquals(listOf(b), reopened.tokens())
        reopened.clear()
        assertTrue(reopened.tokens().isEmpty())
    }
}
