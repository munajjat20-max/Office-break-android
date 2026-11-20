package com.storytold.officebreak.nativeui.data

import android.content.Context
import android.content.SharedPreferences
import com.storytold.officebreak.nativeui.model.AppModule
import com.storytold.officebreak.nativeui.model.AppSettingsState
import com.storytold.officebreak.nativeui.model.AppThemeMode
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/**
 * Structured native settings repository (Phase 1 ZEN-NATIVE-FOUNDATION-001).
 * Preserves key compatibility with existing WebView localStorage preferences.
 */
class NativePreferencesRepository(context: Context) {
    private val prefs: SharedPreferences =
        context.applicationContext.getSharedPreferences("officebreak_native_prefs", Context.MODE_PRIVATE)

    private val _state = MutableStateFlow(loadState())
    val state: StateFlow<AppSettingsState> = _state.asStateFlow()

    private fun loadState(): AppSettingsState = AppSettingsState(
        autoSave = prefs.getBoolean(KEY_AUTOSAVE, true),
        reduceGlassEffects = prefs.getBoolean(KEY_REDUCE_GLASS, false),
        docTheme = AppThemeMode.fromPref(prefs.getString(KEY_THEME_DOC, "dark")),
        slideTheme = AppThemeMode.fromPref(prefs.getString(KEY_THEME_SLIDE, "dark")),
        eclipseTheme = AppThemeMode.fromPref(prefs.getString(KEY_THEME_ECLIPSE, "dark"))
    )

    fun setAutoSave(enabled: Boolean) {
        prefs.edit().putBoolean(KEY_AUTOSAVE, enabled).apply()
        _state.value = _state.value.copy(autoSave = enabled)
    }

    fun setReduceGlassEffects(enabled: Boolean) {
        prefs.edit().putBoolean(KEY_REDUCE_GLASS, enabled).apply()
        _state.value = _state.value.copy(reduceGlassEffects = enabled)
    }

    fun setAppTheme(module: AppModule, mode: AppThemeMode) {
        val key = when (module) {
            AppModule.DOC_BREAK -> KEY_THEME_DOC
            AppModule.SLIDE_BREAK -> KEY_THEME_SLIDE
            AppModule.ECLIPSE_BREAK -> KEY_THEME_ECLIPSE
        }
        prefs.edit().putString(key, mode.prefValue).apply()
        _state.value = when (module) {
            AppModule.DOC_BREAK -> _state.value.copy(docTheme = mode)
            AppModule.SLIDE_BREAK -> _state.value.copy(slideTheme = mode)
            AppModule.ECLIPSE_BREAK -> _state.value.copy(eclipseTheme = mode)
        }
    }

    companion object {
        private const val KEY_AUTOSAVE = "officebreak.autosave"
        private const val KEY_REDUCE_GLASS = "officebreak.reduceGlassEffects"
        private const val KEY_THEME_DOC = "officebreak.theme.doc"
        private const val KEY_THEME_SLIDE = "officebreak.theme.slide"
        private const val KEY_THEME_ECLIPSE = "officebreak.theme.eclipse"
    }
}
