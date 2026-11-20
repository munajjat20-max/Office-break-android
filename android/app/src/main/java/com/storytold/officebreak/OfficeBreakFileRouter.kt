package com.storytold.officebreak

/**
 * Pure Kotlin file extension & MIME router shared by OfficeBreakActivity and unit tests.
 */
object OfficeBreakFileRouter {
    const val APP_DOC_BREAK = 0
    const val APP_ECLIPSE_BREAK = 1
    const val APP_SLIDE_BREAK = 2

    fun routeAppHint(filename: String, mime: String = ""): Int {
        val lower = filename.lowercase()
        return when {
            lower.endsWith(".xlsx") || lower.endsWith(".xls") || lower.endsWith(".csv") ||
                lower.endsWith(".tsv") || lower.endsWith(".ods") -> APP_ECLIPSE_BREAK
            lower.endsWith(".pptx") || lower.endsWith(".ppt") || lower.endsWith(".odp") -> APP_SLIDE_BREAK
            lower.endsWith(".docx") || lower.endsWith(".doc") || lower.endsWith(".odt") ||
                lower.endsWith(".rtf") || lower.endsWith(".md") || lower.endsWith(".txt") -> APP_DOC_BREAK
            mime.contains("spreadsheet") || mime.contains("excel") || mime == "text/csv" -> APP_ECLIPSE_BREAK
            mime.contains("presentation") || mime.contains("powerpoint") -> APP_SLIDE_BREAK
            else -> APP_DOC_BREAK
        }
    }

    fun mimeForFilename(filename: String): String {
        val lower = filename.lowercase()
        return when {
            lower.endsWith(".docx") -> "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
            lower.endsWith(".xlsx") -> "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
            lower.endsWith(".pptx") -> "application/vnd.openxmlformats-officedocument.presentationml.presentation"
            lower.endsWith(".pdf") -> "application/pdf"
            lower.endsWith(".csv") -> "text/csv"
            lower.endsWith(".md") -> "text/markdown"
            lower.endsWith(".txt") -> "text/plain"
            lower.endsWith(".png") -> "image/png"
            lower.endsWith(".jpg") || lower.endsWith(".jpeg") -> "image/jpeg"
            else -> "application/octet-stream"
        }
    }
}
