package com.storytold.officebreak.nativeui.services

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.speech.RecognizerIntent
import android.speech.tts.TextToSpeech
import androidx.core.content.FileProvider
import com.storytold.officebreak.TtsSentenceSplitter
import java.io.File
import java.util.Locale

class NativePlatformServices(private val context: Context) {
    private var tts: TextToSpeech? = null

    fun copyText(text: String) {
        val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager ?: return
        val capped = if (text.length > 1024 * 1024) text.substring(0, 1024 * 1024) else text
        cm.setPrimaryClip(ClipData.newPlainText("Office Break", capped))
    }

    fun pasteText(): String {
        val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager ?: return ""
        val clip = cm.primaryClip ?: return ""
        if (clip.itemCount == 0) return ""
        return clip.getItemAt(0).coerceToText(context)?.toString().orEmpty()
    }

    fun shareBytes(fileName: String, mimeType: String, bytes: ByteArray) {
        val shareDir = File(context.cacheDir, "share").apply { mkdirs() }
        val safeName = fileName.replace(Regex("[/\\\\:*?\"<>|]"), "_")
        val outFile = File(shareDir, safeName)
        outFile.writeBytes(bytes)
        val uri = FileProvider.getUriForFile(context, "${context.packageName}.fileprovider", outFile)
        val intent = Intent(Intent.ACTION_SEND).apply {
            type = mimeType
            putExtra(Intent.EXTRA_STREAM, uri)
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }
        val chooser = Intent.createChooser(intent, "Share $fileName").apply {
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        context.startActivity(chooser)
    }

    fun buildDictationIntent(): Intent = Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH).apply {
        putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
        putExtra(RecognizerIntent.EXTRA_PROMPT, "Speak to dictate into Office Break")
    }

    fun speakText(text: String) {
        val chunks = TtsSentenceSplitter.splitText(text, 3500)
        if (chunks.isEmpty()) return
        val engine = tts
        if (engine != null) {
            enqueueChunks(engine, chunks)
            return
        }
        tts = TextToSpeech(context.applicationContext) { status ->
            if (status == TextToSpeech.SUCCESS) {
                tts?.language = Locale.getDefault()
                tts?.let { enqueueChunks(it, chunks) }
            }
        }
    }

    private fun enqueueChunks(engine: TextToSpeech, chunks: List<String>) {
        chunks.forEachIndexed { idx, chunk ->
            val mode = if (idx == 0) TextToSpeech.QUEUE_FLUSH else TextToSpeech.QUEUE_ADD
            engine.speak(chunk, mode, null, "ob_tts_$idx")
        }
    }

    fun stopSpeaking() {
        tts?.stop()
    }

    fun shutdown() {
        tts?.stop()
        tts?.shutdown()
        tts = null
    }
}
