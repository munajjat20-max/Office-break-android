package com.storytold.officebreak;

import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.util.Base64;
import android.webkit.JavascriptInterface;
import java.io.IOException;

/**
 * Native bridge exposed to Office Break's own pages as window.ObNative (v2.6.6).
 */
public class ObNative {
    private static final int MAX_CLIPBOARD_CHARS = 1024 * 1024;
    final MainActivity activity;
    private final ChunkSessionManager sessions;
    private final MigrationManager migration;
    private final RecentFilesManager recentFiles;

    public ObNative(MainActivity activity, ChunkSessionManager sessions, MigrationManager migration, RecentFilesManager recentFiles) {
        this.activity = activity;
        this.sessions = sessions;
        this.migration = migration;
        this.recentFiles = recentFiles;
    }

    @JavascriptInterface
    public void setBackIntercept(final boolean enabled) {
        activity.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                activity.setBackInterceptEnabled(enabled);
            }
        });
    }

    @JavascriptInterface
    public String readChunk(String token, int offset, int length) {
        try {
            int safeLen = Math.min(Math.max(0, length), ChunkSessionManager.MAX_READ_CHUNK_BYTES);
            byte[] slice = activity.readTokenSlice(token, offset, safeLen);
            if (slice == null || slice.length == 0) {
                return "";
            }
            return Base64.encodeToString(slice, Base64.NO_WRAP);
        } catch (Exception e) {
            activity.notifyJsError("Failed to read file chunk: " + e.getMessage());
            return "";
        }
    }

    @JavascriptInterface
    public void releaseReadToken(String token) {
        sessions.releaseReadToken(token);
    }

    @JavascriptInterface
    public String beginSave(String docId, String suggestedName, String mime, String mode) {
        try {
            return sessions.beginSave(
                docId != null ? docId : "",
                suggestedName != null ? suggestedName : "Document.docx",
                mime != null ? mime : "application/octet-stream",
                mode != null ? mode : "saveas"
            );
        } catch (IOException e) {
            activity.notifyJsError("Failed to start save session: " + e.getMessage());
            return "";
        }
    }

    @JavascriptInterface
    public boolean writeChunk(String saveId, String base64Chunk) {
        try {
            byte[] raw = Base64.decode(base64Chunk != null ? base64Chunk : "", Base64.DEFAULT);
            sessions.writeChunk(saveId, raw);
            return true;
        } catch (Exception e) {
            sessions.abortSave(saveId);
            activity.notifyJsError("Failed to write save chunk: " + e.getMessage());
            return false;
        }
    }

    @JavascriptInterface
    public void endSave(final String saveId) {
        activity.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                activity.completeChunkedSave(saveId);
            }
        });
    }

    @JavascriptInterface
    public void shareFile(final String name, final String mime, final String saveId) {
        activity.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                activity.completeChunkedShare(name, mime, saveId);
            }
        });
    }

    @JavascriptInterface
    public boolean clipboardSet(String text) {
        try {
            if (text == null) text = "";
            if (text.length() > MAX_CLIPBOARD_CHARS) {
                text = text.substring(0, MAX_CLIPBOARD_CHARS);
            }
            ClipboardManager cm = (ClipboardManager) activity.getSystemService(Context.CLIPBOARD_SERVICE);
            if (cm != null) {
                cm.setPrimaryClip(ClipData.newPlainText("Office Break", text));
                return true;
            }
        } catch (Exception e) {
            activity.notifyJsError("Clipboard copy failed: " + e.getMessage());
        }
        return false;
    }

    @JavascriptInterface
    public String clipboardGet() {
        try {
            ClipboardManager cm = (ClipboardManager) activity.getSystemService(Context.CLIPBOARD_SERVICE);
            if (cm != null && cm.hasPrimaryClip()) {
                ClipData clip = cm.getPrimaryClip();
                if (clip != null && clip.getItemCount() > 0) {
                    CharSequence cs = clip.getItemAt(0).coerceToText(activity);
                    if (cs != null) {
                        String s = cs.toString();
                        return s.length() > MAX_CLIPBOARD_CHARS ? s.substring(0, MAX_CLIPBOARD_CHARS) : s;
                    }
                }
            }
        } catch (Exception e) {
            activity.notifyJsError("Clipboard read failed: " + e.getMessage());
        }
        return "";
    }

    @JavascriptInterface
    public void startDictation() {
        activity.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                activity.launchSpeechRecognizer();
            }
        });
    }

    @JavascriptInterface
    public void ttsSpeak(final String text) {
        activity.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                activity.speakAloud(text);
            }
        });
    }

    @JavascriptInterface
    public void ttsStop() {
        activity.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                activity.stopSpeakingAloud();
            }
        });
    }

    @JavascriptInterface
    public void showToast(final String message) {
        activity.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                activity.notifyJsToast(message);
            }
        });
    }

    // O3 / O7: Origin Migration Bridge API
    @JavascriptInterface
    public boolean isMigrationDone() {
        return migration.isMigrationDone();
    }

    @JavascriptInterface
    public boolean beginMigrationItem(String itemKey) {
        try {
            migration.beginItem(itemKey);
            return true;
        } catch (Exception e) {
            activity.notifyJsError("Migration beginItem failed: " + e.getMessage());
            return false;
        }
    }

    @JavascriptInterface
    public boolean writeMigrationChunk(String itemKey, String base64Chunk) {
        try {
            byte[] raw = Base64.decode(base64Chunk != null ? base64Chunk : "", Base64.DEFAULT);
            migration.writeItemChunk(itemKey, raw);
            return true;
        } catch (Exception e) {
            activity.notifyJsError("Migration writeChunk failed: " + e.getMessage());
            return false;
        }
    }

    @JavascriptInterface
    public boolean endMigrationItem(String itemKey) {
        try {
            migration.endItem(itemKey);
            return true;
        } catch (Exception e) {
            activity.notifyJsError("Migration endItem failed: " + e.getMessage());
            return false;
        }
    }

    @JavascriptInterface
    public boolean saveMigrationSettings(String settingsJson) {
        try {
            migration.saveSettingsJson(settingsJson);
            return true;
        } catch (Exception e) {
            activity.notifyJsError("Migration saveSettings failed: " + e.getMessage());
            return false;
        }
    }

    @JavascriptInterface
    public void completeMigrationExport(final String manifestJson) {
        try {
            migration.completeExport(manifestJson);
            activity.runOnUiThread(new Runnable() {
                @Override
                public void run() {
                    activity.onLegacyMigrationExportFinished();
                }
            });
        } catch (Exception e) {
            activity.notifyJsError("Migration completeExport failed: " + e.getMessage());
        }
    }

    @JavascriptInterface
    public void cleanupMigratedFiles() {
        migration.cleanupMigratedFiles();
    }

    @JavascriptInterface
    public void reportMigrationError(final String errorMsg) {
        activity.notifyJsError("Origin migration error: " + errorMsg);
    }

    // B2: Persisted SAF Recent Files API
    @JavascriptInterface
    public String getRecentFilesJson() {
        return recentFiles != null ? recentFiles.toJsonArrayString() : "[]";
    }

    @JavascriptInterface
    public boolean removeRecentUri(String uriString) {
        return recentFiles != null && recentFiles.removeByUri(uriString);
    }

    @JavascriptInterface
    public void openNativeShell() {
        activity.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                try {
                    Class<?> cls = Class.forName("com.storytold.officebreak.nativeui.NativeShellActivity");
                    android.content.Intent intent = new android.content.Intent(activity, cls);
                    activity.startActivity(intent);
                } catch (Exception e) {
                    activity.notifyJsError("Native Compose shell unavailable in this build: " + e.getMessage());
                }
            }
        });
    }

    @JavascriptInterface
    public void openDocument() {
        activity.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                activity.launchOpenDocumentPicker();
            }
        });
    }

    @JavascriptInterface
    public void openPersistedRecentUri(final String uriString) {
        activity.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                activity.reopenPersistedUri(uriString);
            }
        });
    }
}
