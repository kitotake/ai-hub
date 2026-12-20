package dev.aihub.android.core.companion

import org.json.JSONArray
import org.json.JSONObject

/** Le JSON lu ne respecte pas le contrat : champ inconnu ou absent, mauvais type, valeur hors vocabulaire. */
class CompanionDecodeException(message: String) : Exception(message)

/**
 * Lecture stricte, identique à `serde(deny_unknown_fields)` côté Rust.
 *
 * Aucun `getString` / `getBoolean` : `org.json` d'Android convertit en silence un nombre en texte ou
 * « "true" » en booléen, alors que la version JVM des tests refuse. On teste donc le type soi-même, pour que
 * les deux environnements se comportent pareil.
 */
internal object Strict {
    fun obj(value: Any?, where: String): JSONObject =
        value as? JSONObject ?: throw CompanionDecodeException("$where : objet attendu")

    fun array(value: Any?, where: String): JSONArray =
        value as? JSONArray ?: throw CompanionDecodeException("$where : liste attendue")

    fun text(value: Any?, where: String): String =
        value as? String ?: throw CompanionDecodeException("$where : texte attendu")

    fun bool(value: Any?, where: String): Boolean =
        value as? Boolean ?: throw CompanionDecodeException("$where : booléen attendu")

    /** Refuse les clés inconnues et les clés obligatoires absentes. */
    fun keys(json: JSONObject, required: Set<String>, optional: Set<String>, where: String) {
        val present = HashSet<String>()
        val iterator = json.keys()
        while (iterator.hasNext()) present.add(iterator.next())
        val unknown = present - required - optional
        if (unknown.isNotEmpty()) throw CompanionDecodeException("$where : champ inconnu ${unknown.sorted()}")
        val missing = required - present
        if (missing.isNotEmpty()) throw CompanionDecodeException("$where : champ absent ${missing.sorted()}")
    }

    /** Texte, ou `null` si la clé est absente ou vaut `null`. */
    fun nullableText(json: JSONObject, key: String, where: String): String? {
        val value = json.opt(key)
        return if (value == null || value == JSONObject.NULL) null else text(value, "$where.$key")
    }

    fun texts(array: JSONArray, where: String): List<String> =
        (0 until array.length()).map { index -> text(array.opt(index), "$where[$index]") }

    fun <E> named(value: String, parse: (String) -> E?, where: String): E =
        parse(value) ?: throw CompanionDecodeException("$where : valeur inconnue « $value »")
}
