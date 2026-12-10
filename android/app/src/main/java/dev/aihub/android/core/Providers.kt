package dev.aihub.android.core

data class Provider(
    val id: String,
    val name: String,
    val homeUrl: String,
    val domains: List<String>
)

sealed class NavCheck {
    data class Ok(val url: String) : NavCheck()
    data class Refused(val reason: String) : NavCheck()
}

/**
 * Les 11 fournisseurs d'AI Hub. Identifiants, URL d'accueil et domaines autorisés sont écrits d'après le README
 * du projet d'origine, PAS copiés de src/providers.ts / providers.rs : à réconcilier dès que ces fichiers sont disponibles.
 */
object Providers {
    const val DEFAULT_ID = "claude"

    val all: List<Provider> = listOf(
        Provider("claude", "Claude", "https://claude.ai/", listOf("claude.ai", "claude.com", "anthropic.com")),
        Provider("chatgpt", "ChatGPT", "https://chatgpt.com/", listOf("chatgpt.com", "openai.com")),
        Provider("gemini", "Gemini", "https://gemini.google.com/app", listOf("gemini.google.com")),
        Provider("perplexity", "Perplexity", "https://www.perplexity.ai/", listOf("perplexity.ai")),
        Provider(
            "copilot", "Copilot", "https://copilot.microsoft.com/",
            listOf("copilot.microsoft.com", "microsoft.com", "live.com", "microsoftonline.com")
        ),
        Provider("grok", "Grok", "https://grok.com/", listOf("grok.com", "x.ai", "x.com")),
        Provider("deepseek", "DeepSeek", "https://chat.deepseek.com/", listOf("deepseek.com")),
        Provider("lechat", "Le Chat", "https://chat.mistral.ai/chat", listOf("mistral.ai")),
        Provider("metaai", "Meta AI", "https://www.meta.ai/", listOf("meta.ai", "meta.com", "facebook.com")),
        Provider("poe", "Poe", "https://poe.com/", listOf("poe.com")),
        Provider("huggingchat", "HuggingChat", "https://huggingface.co/chat/", listOf("huggingface.co", "hf.co"))
    )

    fun byId(id: String): Provider? = all.firstOrNull { it.id == id }

    fun byIdOrDefault(id: String): Provider = byId(id) ?: all.first { it.id == DEFAULT_ID }

    /** Vrai si `host` est `domain` ou un sous-domaine de `domain` (frontière sur le point : `evilclaude.ai` ne correspond pas). */
    fun hostMatches(host: String, domain: String): Boolean {
        val h = host.lowercase().trimEnd('.')
        val d = domain.lowercase()
        return h == d || h.endsWith(".$d")
    }

    /** Valide un lien collé par l'utilisateur : https uniquement, sans identifiants, sur un domaine du fournisseur. */
    fun checkNavigable(provider: Provider, rawUrl: String): NavCheck {
        val parts = UrlParser.parse(rawUrl) ?: return NavCheck.Refused("Lien illisible.")
        if (parts.scheme != "https") return NavCheck.Refused("Seuls les liens https sont acceptés.")
        if (parts.hasUserInfo) return NavCheck.Refused("Lien refusé : il contient des identifiants.")
        val host = parts.host ?: return NavCheck.Refused("Lien sans nom d'hôte.")
        if (provider.domains.none { hostMatches(host, it) }) {
            return NavCheck.Refused("Ce lien n'appartient pas aux domaines de ${provider.name}.")
        }
        return NavCheck.Ok(rawUrl.trim())
    }
}
