package dev.aihub.android.core

const val MAX_ACCOUNTS = 20

data class Account(
    val id: String,
    val name: String,
    val provider: String,
    val hue: Int
)

enum class MemoryPolicy(val unloadAfterMs: Long?) {
    KEEP_HIDDEN(null),
    AFTER_5_MIN(5 * 60_000L),
    AFTER_15_MIN(15 * 60_000L),
    IMMEDIATELY(0L)
}

data class AppState(
    val accounts: List<Account> = emptyList(),
    val activeId: String? = null,
    val memoryPolicy: MemoryPolicy = MemoryPolicy.KEEP_HIDDEN
)

enum class PageState { IDLE, LOADING, SLOW, LOADED, ERROR }

data class InstanceStatus(
    val state: PageState,
    val host: String? = null,
    val detail: String? = null
)

data class StartupState(
    val state: AppState,
    val degraded: Boolean,
    val notice: String?
)

data class Snapshot(
    val revision: Long,
    val degraded: Boolean,
    val notice: String?,
    val accounts: List<Account>,
    val activeId: String?,
    val memoryPolicy: MemoryPolicy,
    val statuses: Map<String, InstanceStatus>,
    val openIds: Set<String>,
    val pendingDeletions: Int,
    val isolationSupported: Boolean
)

class CommandException(message: String) : Exception(message)
