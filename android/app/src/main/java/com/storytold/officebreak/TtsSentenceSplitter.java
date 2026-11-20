package com.storytold.officebreak;

import java.util.ArrayList;
import java.util.List;

/**
 * Splits long text on sentence, clause, or word boundaries so every chunk is strictly
 * within TextToSpeech.getMaxSpeechInputLength() while never dropping any text.
 */
public final class TtsSentenceSplitter {
    private TtsSentenceSplitter() {}

    public static List<String> splitText(String input, int maxChunkLen) {
        List<String> result = new ArrayList<>();
        if (input == null || input.isEmpty()) {
            return result;
        }
        int limit = Math.max(1, maxChunkLen);
        int n = input.length();
        int pos = 0;

        while (pos < n) {
            int remaining = n - pos;
            if (remaining <= limit) {
                result.add(input.substring(pos));
                break;
            }
            int end = pos + limit;
            int splitAt = -1;

            // 1. Prefer sentence-ending punctuation (. ! ? newline) followed by space or end
            for (int i = end - 1; i > pos; i--) {
                char c = input.charAt(i - 1);
                if (c == '.' || c == '!' || c == '?' || c == '\n') {
                    splitAt = i;
                    break;
                }
            }
            // 2. Fallback to clause punctuation (; : ,) or whitespace
            if (splitAt <= pos) {
                for (int i = end - 1; i > pos; i--) {
                    char c = input.charAt(i);
                    if (Character.isWhitespace(c) || c == ';' || c == ':' || c == ',') {
                        splitAt = i + 1;
                        break;
                    }
                }
            }
            // 3. Hard boundary split if a single unbroken token exceeds limit
            if (splitAt <= pos) {
                splitAt = end;
            }
            result.add(input.substring(pos, splitAt));
            pos = splitAt;
        }
        return result;
    }
}
