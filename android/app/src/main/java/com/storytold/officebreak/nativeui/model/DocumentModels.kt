package com.storytold.officebreak.nativeui.model

enum class AppModule(val label: String, val badge: String, val defaultExtension: String, val engineAsset: String) {
    DOC_BREAK("Doc Break", "W", ".docx", "docbreak-engine.html"),
    ECLIPSE_BREAK("Eclipse Break", "X", ".xlsx", "gridcraft-engine.html"),
    SLIDE_BREAK("Slide Break", "P", ".pptx", "deckcraft-engine.html")
}

enum class AppThemeMode(val prefValue: String, val label: String) {
    LIGHT("light", "Light"),
    DARK("dark", "Dark");

    companion object {
        fun fromPref(value: String?): AppThemeMode =
            if (value == "light") LIGHT else DARK
    }
}

enum class DocumentSort(val label: String) {
    TIME_DESC("Time ↓"),
    TIME_ASC("Time ↑"),
    NAME_ASC("Name ↑"),
    NAME_DESC("Name ↓")
}

enum class NavSection(val label: String) {
    ALL("My documents"),
    RECENT("Recent documents"),
    FAVORITES("Favorites (Pinned)"),
    DOC_BREAK("Doc Break (Word)"),
    ECLIPSE_BREAK("Eclipse Break (Excel)"),
    SLIDE_BREAK("Slide Break (PowerPoint)")
}

data class DocumentRecord(
    val id: String,
    val name: String,
    val module: AppModule,
    val uri: String? = null,
    val sizeBytes: Long = 0L,
    val updatedAtMs: Long = System.currentTimeMillis(),
    val tag: String = "General",
    val pinned: Boolean = false
)

data class TemplateItem(
    val id: String,
    val title: String,
    val subtitle: String,
    val module: AppModule,
    val isBlank: Boolean = false
)

data class AppSettingsState(
    val autoSave: Boolean = true,
    val reduceGlassEffects: Boolean = false,
    val docTheme: AppThemeMode = AppThemeMode.DARK,
    val slideTheme: AppThemeMode = AppThemeMode.DARK,
    val eclipseTheme: AppThemeMode = AppThemeMode.DARK
)

object DefaultTemplates {
    val all: List<TemplateItem> = listOf(
        TemplateItem("doc-blank", "Blank Document", "Clean empty Word document", AppModule.DOC_BREAK, true),
        TemplateItem("doc-handbook", "Studio Handbook", "Team operating guide & checklist", AppModule.DOC_BREAK),
        TemplateItem("doc-letter", "Business Letter", "Formal business correspondence", AppModule.DOC_BREAK),
        TemplateItem("doc-resume", "Modern Resume", "Modern curriculum vitae layout", AppModule.DOC_BREAK),
        TemplateItem("doc-report", "Executive Report", "Executive spec & analysis report", AppModule.DOC_BREAK),
        TemplateItem("sheet-blank", "Blank Workbook", "Empty calculation grid", AppModule.ECLIPSE_BREAK, true),
        TemplateItem("sheet-budget", "Household Budget", "Monthly expenses & live totals", AppModule.ECLIPSE_BREAK),
        TemplateItem("sheet-sales", "Quarterly Sales", "Regional Q1-Q4 revenue tracker", AppModule.ECLIPSE_BREAK),
        TemplateItem("slide-blank", "Blank Presentation", "Clean empty slide deck", AppModule.SLIDE_BREAK, true),
        TemplateItem("slide-keynote", "Product Keynote", "Launch pitch & roadmap slides", AppModule.SLIDE_BREAK)
    )

    val tags: List<String> = listOf("General", "Personal", "Work", "Life", "Study", "Projects", "Urgent")
}
