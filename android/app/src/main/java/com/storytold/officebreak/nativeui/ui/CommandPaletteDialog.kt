package com.storytold.officebreak.nativeui.ui

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.storytold.officebreak.nativeui.rust.NativeCommandItem
import com.storytold.officebreak.nativeui.theme.MoltenTokens
import org.json.JSONObject

@Composable
fun CommandPaletteDialog(
    title: String,
    accentColor: Color,
    commands: List<NativeCommandItem>,
    onDismiss: () -> Unit,
    onRunCommand: (id: String, params: JSONObject, label: String) -> Unit
) {
    var query by remember { mutableStateOf("") }
    var paramsText by remember { mutableStateOf("{}") }

    val filtered = remember(query, commands) {
        val q = query.trim()
        val list = if (q.isEmpty()) commands else commands.filter {
            it.id.contains(q, ignoreCase = true) ||
                it.label.contains(q, ignoreCase = true) ||
                it.params.contains(q, ignoreCase = true)
        }
        list.take(60)
    }

    AlertDialog(
        onDismissRequest = onDismiss,
        title = {
            Text(
                text = "$title (${commands.size} commands)",
                fontSize = 16.sp,
                fontWeight = FontWeight.Bold
            )
        },
        text = {
            Column(
                modifier = Modifier.fillMaxWidth().heightIn(max = 420.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                OutlinedTextField(
                    value = query,
                    onValueChange = { query = it },
                    placeholder = { Text("Search command (table, bold, sort, pdf...)", fontSize = 12.sp) },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth()
                )
                OutlinedTextField(
                    value = paramsText,
                    onValueChange = { paramsText = it },
                    label = { Text("Optional JSON params", fontSize = 11.sp) },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth()
                )
                LazyColumn(
                    modifier = Modifier.weight(1f).fillMaxWidth(),
                    verticalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    items(filtered, key = { it.id }) { cmd ->
                        Surface(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable {
                                    val json = try {
                                        JSONObject(paramsText.ifBlank { "{}" })
                                    } catch (_: Exception) {
                                        JSONObject()
                                    }
                                    onRunCommand(cmd.id, json, cmd.label.ifBlank { cmd.id })
                                    onDismiss()
                                },
                            shape = RoundedCornerShape(8.dp),
                            color = MoltenTokens.Surface,
                            border = BorderStroke(1.dp, MoltenTokens.Border)
                        ) {
                            Column(modifier = Modifier.padding(horizontal = 10.dp, vertical = 8.dp)) {
                                Text(
                                    text = cmd.label.ifBlank { cmd.id },
                                    color = MoltenTokens.TextPrimary,
                                    fontWeight = FontWeight.SemiBold,
                                    fontSize = 13.sp,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis
                                )
                                Text(
                                    text = cmd.id,
                                    color = accentColor,
                                    fontSize = 11.sp,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis
                                )
                                if (cmd.params.isNotBlank()) {
                                    Text(
                                        text = cmd.params,
                                        color = MoltenTokens.TextMuted,
                                        fontSize = 10.5.sp,
                                        maxLines = 2,
                                        overflow = TextOverflow.Ellipsis
                                    )
                                }
                            }
                        }
                    }
                }
            }
        },
        confirmButton = {
            TextButton(onClick = onDismiss) { Text("Close") }
        }
    )
}
