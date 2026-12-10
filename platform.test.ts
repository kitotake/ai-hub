package dev.aihub.mobile

import android.app.Activity
import android.graphics.Color
import android.graphics.Typeface
import android.os.Bundle
import android.view.View
import android.view.ViewGroup
import android.widget.Button
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import dev.aihub.mobile.spike.ProfileSpike

/**
 * Milestone M0: a throw-away screen, built in code so it needs no resource files. See ProfileSpike and
 * mobile/android/README.md for the checklist to run on a real phone.
 */
class MainActivity : Activity() {
    private lateinit var spike: ProfileSpike
    private lateinit var logView: TextView
    private lateinit var logScroll: ScrollView

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        val webContainer = FrameLayout(this)
        logView =
            TextView(this).apply {
                textSize = 11f
                typeface = Typeface.MONOSPACE
                setTextIsSelectable(true)
            }
        logScroll = ScrollView(this).apply { addView(logView) }
        spike = ProfileSpike(this, webContainer, ::log)

        val root =
            LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL
                setBackgroundColor(Color.WHITE)
                addView(
                    row(
                        button("Show A") { spike.show(ProfileSpike.PROFILE_A) },
                        button("Show B") { spike.show(ProfileSpike.PROFILE_B) },
                        button("Google sign-in") { spike.loadInShown("https://accounts.google.com/") },
                    ),
                )
                addView(
                    row(
                        button("Set cookie") { spike.setCookieInShown() },
                        button("Cookie page") { spike.loadInShown(ProfileSpike.COOKIES_URL) },
                    ),
                )
                addView(
                    row(
                        button("Native cookies") { log(spike.describeCookies()) },
                        button("Profiles") { log(spike.describeProfiles()) },
                        button("Delete B") { log(spike.delete(ProfileSpike.PROFILE_B)) },
                    ),
                )
                addView(webContainer, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 3f))
                addView(logScroll, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
            }
        setContentView(root)

        // targetSdk 35+ draws edge to edge: keep the controls out of the system bars.
        ViewCompat.setOnApplyWindowInsetsListener(root) { view, insets ->
            val bars =
                insets.getInsets(
                    WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout(),
                )
            view.setPadding(bars.left, bars.top, bars.right, bars.bottom)
            insets
        }

        log(spike.describeEnvironment())
        log(spike.describeProfiles())
    }

    private fun button(label: String, onClick: () -> Unit): Button =
        Button(this).apply {
            text = label
            isAllCaps = false
            setOnClickListener { onClick() }
        }

    private fun row(vararg views: View): LinearLayout =
        LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            views.forEach { addView(it, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)) }
        }

    private fun log(text: String) {
        logView.append(text + "\n\n")
        logScroll.post { logScroll.fullScroll(View.FOCUS_DOWN) }
    }
}
