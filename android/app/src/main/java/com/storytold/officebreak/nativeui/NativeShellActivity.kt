package com.storytold.officebreak.nativeui

import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import com.storytold.officebreak.nativeui.model.AppModule
import com.storytold.officebreak.nativeui.theme.OfficeBreakMoltenTheme
import com.storytold.officebreak.nativeui.ui.HomeScreen
import com.storytold.officebreak.nativeui.ui.LegacyEditorScreen
import com.storytold.officebreak.nativeui.ui.SettingsScreen
import com.storytold.officebreak.nativeui.viewmodel.HomeViewModel

/**
 * Phase 1 (ZEN-NATIVE-FOUNDATION-001) Jetpack Compose Shell Activity.
 * Coexists alongside MainActivity.java so existing Java/WebView production workflows remain unbroken
 * while the native Compose shell is validated in Gradle CI and Phase 2 services are wired.
 */
class NativeShellActivity : ComponentActivity() {
    private val openDocLauncher = registerForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) {
            try {
                contentResolver.takePersistableUriPermission(
                    uri,
                    Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION
                )
            } catch (_: SecurityException) {}
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent {
            OfficeBreakMoltenTheme {
                val navController = rememberNavController()
                val vm: HomeViewModel = viewModel()
                val uiState by vm.uiState.collectAsState()

                NavHost(navController = navController, startDestination = "home") {
                    composable("home") {
                        HomeScreen(
                            state = uiState,
                            onSelectSection = vm::selectSection,
                            onSelectTag = vm::selectTag,
                            onSearchChange = vm::setSearchQuery,
                            onCycleSort = vm::cycleSort,
                            onImportClick = { openDocLauncher.launch(arrayOf("*/*")) },
                            onCreateDocument = { mod, title ->
                                vm.createNew(mod, title)
                                navController.navigate("editor/${mod.name}")
                            },
                            onOpenDocument = { doc ->
                                navController.navigate("editor/${doc.module.name}")
                            },
                            onTogglePin = vm::togglePinned,
                            onRequestDelete = vm::requestDelete,
                            onCancelDelete = vm::cancelDelete,
                            onConfirmDelete = vm::confirmDelete,
                            onOpenSettings = { navController.navigate("settings") }
                        )
                    }
                    composable("settings") {
                        SettingsScreen(
                            settings = uiState.settings,
                            onBack = { navController.popBackStack() },
                            onAutoSaveChange = vm::setAutoSave,
                            onReduceGlassChange = vm::setReduceGlassEffects,
                            onAppThemeChange = vm::setAppTheme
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
