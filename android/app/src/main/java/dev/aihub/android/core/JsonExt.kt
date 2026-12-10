package dev.aihub.android.core

import org.json.JSONObject

/** `null` si la clé est absente ou vaut JSON null (optString renverrait la chaîne "null" sur Android). */
fun JSONObject.stringOrNull(key: String): String? = if (isNull(key)) null else getString(key)
