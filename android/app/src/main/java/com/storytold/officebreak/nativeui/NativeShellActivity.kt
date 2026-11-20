package com.storytold.officebreak.nativeui

import android.net.Uri
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.lifecycle.ViewModelProvider
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import com.storytold.officebreak.nativeui.model.AppModule
import com.storytold.officebreak.nativeui.model.AppThemeMode
import com.storytold.officebreak.nativeui.model.DocumentRecord
import com.storytold.officebreak.nativeui.theme.OfficeBreakMoltenTheme
import com.storytold.officebreak.nativeui.ui.HomeScreen
import com.storytold.officebreak.nativeui.ui.LegacyEditorScreen
import com.storytold.officebreak.nativeui.ui.NativeDocEditorScreen
import com.storytold.officebreak.nativeui.ui.SettingsScreen
import com.storytold.officebreak.nativeui.viewmodel.HomeViewModel

class NativeShellActivity : ComponentActivity() {
    private lateinit var homeVm: HomeViewModel

    private val openDocLauncher = registerForActivityResult(ActivityResultContracts.OpenDocument()) { uri: Uri? ->
        if (uri != null) {
            homeVm.importFromSafUri(uri)
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        homeVm = ViewModelProvider(this)[HomeViewModel::class.java]

        setContent {
            OfficeBreakMoltenTheme {
                val navController = rememberNavController()
                val uiState by homeVm.uiState.collectAsState()

                NavHost(navController = navController, startDestination = "home") {
                    composable("home") {
                        HomeScreen(
                            state = uiState,
                            onSelectSection = homeVm::selectSection,
                            onSelectTag = homeVm::selectTag,
                            onSearchChange = homeVm::setSearchQuery,
                            onCycleSort = homeVm::cycleSort,
                            onImportClick = { openDocLauncher.launch(arrayOf("*/*")) },
                            onCreateDocument = { mod, title ->
                                val created = homeVm.createNew(mod, title)
                                if (mod == AppModule.DOC_BREAK) {
                                    navController.navigate("native_doc/${created.id}")
                                } else {
                                    navController.navigate("editor/${mod.name}")
                                }
                            },
                            onOpenDocument = { doc ->
                                if (doc.module == AppModule.DOC_BREAK) {
                                    navController.navigate("native_doc/${doc.id}")
                                } else {
                                    navController.navigate("editor/${doc.module.name}")
                                }
                            },
                            onTogglePin = homeVm::togglePinned,
                            onRequestDelete = homeVm::requestDelete,
                            onCancelDelete = homeVm::cancelDelete,
                            onConfirmDelete = homeVm::confirmDelete,
                            onOpenSettings = { navController.navigate("settings") }
                        )
                    }
                    composable("settings") {
                        SettingsScreen(
                            settings = uiState.settings,
                            onBack = { navController.popBackStack() },
                            onAutoSaveChange = homeVm::setAutoSave,
                            onReduceGlassChange = homeVm::setReduceGlassEffects,
                            onAppThemeChange = homeVm::setAppTheme
                        )
                    }
                    composable("native_doc/{docId}") { backStackEntry ->
                        val docId = backStackEntry.arguments?.getString("docId") ?: ""
                        val doc = uiState.documents.firstOrNull { it.id == docId }
                            ?: DocumentRecord(id = docId.ifBlank { "temp" }, name = "Document.docx", module = AppModule.DOC_BREAK)
                        NativeDocEditorScreen(
                            document = doc,
                            darkTheme = uiState.settings.docTheme == AppThemeMode.DARK,
                            onBack = { navController.popBackStack() },
                            onOpenWebViewFallback = {
                                navController.navigate("editor/${AppModule.DOC_BREAK.name}")
                            }
                        )
                    }
                    composable("editor/{module}") { backStackEntry ->
                        val modName = backStackEntry.arguments?.getString("module")
                        val mod = AppModule.values().firstOrNull { it.name == modName } ?: AppModule.DOC_BREAK
                        LegacyEditorScreen(
                            module = mod,
                            onExitEditor = { navController.popBackStack() }
                        )
                    }
                }
            }
        }
    }
}
