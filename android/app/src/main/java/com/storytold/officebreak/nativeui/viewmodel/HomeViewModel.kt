package com.storytold.officebreak.nativeui.viewmodel

import android.app.Application
import android.net.Uri
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.storytold.officebreak.nativeui.data.NativeDocumentRepository
import com.storytold.officebreak.nativeui.data.NativePreferencesRepository
import com.storytold.officebreak.nativeui.model.AppModule
import com.storytold.officebreak.nativeui.model.AppSettingsState
import com.storytold.officebreak.nativeui.model.AppThemeMode
import com.storytold.officebreak.nativeui.model.DocumentRecord
import com.storytold.officebreak.nativeui.model.DocumentSort
import com.storytold.officebreak.nativeui.model.NavSection
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.stateIn

data class HomeUiState(
    val section: NavSection = NavSection.ALL,
    val activeTag: String? = null,
    val searchQuery: String = "",
    val sort: DocumentSort = DocumentSort.TIME_DESC,
    val documents: List<DocumentRecord> = emptyList(),
    val pendingDelete: DocumentRecord? = null,
    val settings: AppSettingsState = AppSettingsState()
)

class HomeViewModel(application: Application) : AndroidViewModel(application) {
    private val docRepo = NativeDocumentRepository(application)
    private val prefsRepo = NativePreferencesRepository(application)

    private val _section = MutableStateFlow(NavSection.ALL)
    private val _tag = MutableStateFlow<String?>(null)
    private val _search = MutableStateFlow("")
    private val _sort = MutableStateFlow(DocumentSort.TIME_DESC)
    private val _pendingDelete = MutableStateFlow<DocumentRecord?>(null)

    val uiState: StateFlow<HomeUiState> = combine(
        _section, _tag, _search, _sort, docRepo.documents, _pendingDelete, prefsRepo.state
    ) { arr ->
        @Suppress("UNCHECKED_CAST")
        val sec = arr[0] as NavSection
        val tag = arr[1] as String?
        val q = arr[2] as String
        val sort = arr[3] as DocumentSort
        @Suppress("UNCHECKED_CAST")
        val allDocs = arr[4] as List<DocumentRecord>
        val pendingDel = arr[5] as DocumentRecord?
        val settings = arr[6] as AppSettingsState

        val filtered = allDocs.filter { doc ->
            val matchSec = when (sec) {
                NavSection.ALL, NavSection.RECENT -> true
                NavSection.FAVORITES -> doc.pinned
                NavSection.DOC_BREAK -> doc.module == AppModule.DOC_BREAK
                NavSection.ECLIPSE_BREAK -> doc.module == AppModule.ECLIPSE_BREAK
                NavSection.SLIDE_BREAK -> doc.module == AppModule.SLIDE_BREAK
            }
            val matchTag = tag == null || doc.tag.equals(tag, ignoreCase = true)
            val matchQuery = q.isBlank() ||
                doc.name.contains(q, ignoreCase = true) ||
                doc.tag.contains(q, ignoreCase = true)
            matchSec && matchTag && matchQuery
        }.let { list ->
            when (sort) {
                DocumentSort.TIME_DESC -> list.sortedWith(compareByDescending<DocumentRecord> { it.pinned }.thenByDescending { it.updatedAtMs })
                DocumentSort.TIME_ASC -> list.sortedWith(compareByDescending<DocumentRecord> { it.pinned }.thenBy { it.updatedAtMs })
                DocumentSort.NAME_ASC -> list.sortedWith(compareByDescending<DocumentRecord> { it.pinned }.thenBy { it.name.lowercase() })
                DocumentSort.NAME_DESC -> list.sortedWith(compareByDescending<DocumentRecord> { it.pinned }.thenByDescending { it.name.lowercase() })
            }
        }

        HomeUiState(
            section = sec,
            activeTag = tag,
            searchQuery = q,
            sort = sort,
            documents = filtered,
            pendingDelete = pendingDel,
            settings = settings
        )
    }.stateIn(viewModelScope, SharingStarted.WhileSubscribed(5000), HomeUiState())

    fun selectSection(section: NavSection) {
        _tag.value = null
        _section.value = section
    }

    fun selectTag(tag: String) {
        _tag.value = tag
    }

    fun setSearchQuery(query: String) {
        _search.value = query
    }

    fun cycleSort() {
        val values = DocumentSort.values()
        _sort.value = values[(_sort.value.ordinal + 1) % values.size]
    }

    fun importFromSafUri(uri: Uri): DocumentRecord = docRepo.importFromSafUri(uri)

    fun createNew(module: AppModule, title: String = "Document"): DocumentRecord =
        docRepo.createDocument(title, module)

    fun renameDocument(id: String, newName: String): Result<DocumentRecord> =
        docRepo.renameDocument(id, newName)

    fun togglePinned(id: String) = docRepo.togglePinned(id)
    fun setTag(id: String, tag: String) = docRepo.setTag(id, tag)
    fun requestDelete(doc: DocumentRecord) { _pendingDelete.value = doc }
    fun cancelDelete() { _pendingDelete.value = null }
    fun confirmDelete() {
        _pendingDelete.value?.let { docRepo.deleteDocument(it.id) }
        _pendingDelete.value = null
    }

    fun setAutoSave(enabled: Boolean) = prefsRepo.setAutoSave(enabled)
    fun setReduceGlassEffects(enabled: Boolean) = prefsRepo.setReduceGlassEffects(enabled)
    fun setAppTheme(module: AppModule, mode: AppThemeMode) = prefsRepo.setAppTheme(module, mode)
}
