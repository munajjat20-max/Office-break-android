package com.storytold.officebreak

import org.junit.Assert.assertEquals
import org.junit.Test

/**
 * Automated JUnit 4 tests for Office Break v3.0.0 native file routing & MIME mapping.
 */
class OfficeBreakNativeUnitTest {

    @Test
    fun testExtensionRouting() {
        assertEquals(OfficeBreakFileRouter.APP_DOC_BREAK, OfficeBreakFileRouter.routeAppHint("Report.docx"))
        assertEquals(OfficeBreakFileRouter.APP_DOC_BREAK, OfficeBreakFileRouter.routeAppHint("Notes.md"))
        assertEquals(OfficeBreakFileRouter.APP_DOC_BREAK, OfficeBreakFileRouter.routeAppHint("Letter.odt"))

        assertEquals(OfficeBreakFileRouter.APP_ECLIPSE_BREAK, OfficeBreakFileRouter.routeAppHint("Budget.xlsx"))
        assertEquals(OfficeBreakFileRouter.APP_ECLIPSE_BREAK, OfficeBreakFileRouter.routeAppHint("Data.csv"))
        assertEquals(OfficeBreakFileRouter.APP_ECLIPSE_BREAK, OfficeBreakFileRouter.routeAppHint("Sheet.ods"))

        assertEquals(OfficeBreakFileRouter.APP_SLIDE_BREAK, OfficeBreakFileRouter.routeAppHint("Keynote.pptx"))
        assertEquals(OfficeBreakFileRouter.APP_SLIDE_BREAK, OfficeBreakFileRouter.routeAppHint("Deck.odp"))
    }

    @Test
    fun testMimeFallbackRouting() {
        assertEquals(
            OfficeBreakFileRouter.APP_ECLIPSE_BREAK,
            OfficeBreakFileRouter.routeAppHint("untitled", "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet")
        )
        assertEquals(
            OfficeBreakFileRouter.APP_SLIDE_BREAK,
            OfficeBreakFileRouter.routeAppHint("untitled", "application/vnd.openxmlformats-officedocument.presentationml.presentation")
        )
    }

    @Test
    fun testSaveMimeMapping() {
        assertEquals(
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            OfficeBreakFileRouter.mimeForFilename("Spec.docx")
        )
        assertEquals(
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            OfficeBreakFileRouter.mimeForFilename("Model.xlsx")
        )
        assertEquals(
            "application/vnd.openxmlformats-officedocument.presentationml.presentation",
            OfficeBreakFileRouter.mimeForFilename("Pitch.pptx")
        )
        assertEquals("application/pdf", OfficeBreakFileRouter.mimeForFilename("Export.pdf"))
    }
}
