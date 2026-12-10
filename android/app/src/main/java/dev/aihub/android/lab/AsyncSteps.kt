package dev.aihub.android.lab

/** Enchaîne des étapes asynchrones : chaque étape reçoit `next` et doit l'appeler quand elle a fini. */
class AsyncSteps {
    private val steps = ArrayList<(() -> Unit) -> Unit>()

    fun step(action: (next: () -> Unit) -> Unit): AsyncSteps {
        steps.add(action)
        return this
    }

    fun go(done: () -> Unit) {
        runFrom(0, done)
    }

    private fun runFrom(index: Int, done: () -> Unit) {
        if (index >= steps.size) {
            done()
            return
        }
        val action = steps[index]
        action { runFrom(index + 1, done) }
    }
}
