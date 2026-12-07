package expo.modules.ytmcore

import android.annotation.SuppressLint
import android.app.Activity
import android.content.Context
import android.content.Intent
import android.graphics.Color
import android.os.Bundle
import android.util.TypedValue
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.webkit.CookieManager
import android.webkit.WebChromeClient
import android.webkit.WebStorage
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.FrameLayout
import android.widget.ImageButton
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.TextView
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat

/**
 * The Google or Spotify sign-in (mobile/rust/src/android/login.rs), as the desktop's
 * sign-in window: the service's own page in a WebView, under a bar with its title and a
 * close button. Each page that loads is told to the core with the cookies the browser
 * would send to the site; the core says when that's a signed-in session, and the page
 * closes. The WebView's cookies are cleared as it opens and once signed in, so a sign-in
 * starts fresh and none stays behind, as the desktop deletes its window's profile.
 */
class SignInActivity : Activity() {
  companion object {
    private const val TITLE = "title"
    private const val START = "start"
    private const val HOME = "home"

    fun open(context: Context, title: String, start: String, home: String) {
      val intent = Intent(context, SignInActivity::class.java)
        .putExtra(TITLE, title)
        .putExtra(START, start)
        .putExtra(HOME, home)
      if (context !is Activity) intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
      context.startActivity(intent)
    }

    private fun forgetCookies(then: () -> Unit = {}) {
      WebStorage.getInstance().deleteAllData()
      CookieManager.getInstance().removeAllCookies { then() }
    }
  }

  private var web: WebView? = null
  /** The core has its answer (signed in): closing says nothing more. */
  private var over = false

  @SuppressLint("SetJavaScriptEnabled")
  override fun onCreate(savedInstanceState: Bundle?) {
    super.onCreate(savedInstanceState)
    val title = intent.getStringExtra(TITLE) ?: ""
    val start = intent.getStringExtra(START)
    val home = intent.getStringExtra(HOME)
    if (start == null || home == null) {
      uniffi.ytm_mobile.signInClosed(null)
      over = true
      finish()
      return
    }
    val dp = { v: Float -> TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_DIP, v, resources.displayMetrics).toInt() }

    val bar = LinearLayout(this).apply {
      orientation = LinearLayout.HORIZONTAL
      gravity = Gravity.CENTER_VERTICAL
      setBackgroundColor(Color.rgb(0x20, 0x20, 0x20))
    }
    val close = ImageButton(this).apply {
      setImageResource(android.R.drawable.ic_menu_close_clear_cancel)
      setBackgroundColor(Color.TRANSPARENT)
      contentDescription = uniffi.ytm_mobile.tr("ui-close")
      setOnClickListener { finish() }
    }
    bar.addView(close, LinearLayout.LayoutParams(dp(56f), dp(56f)))
    bar.addView(TextView(this).apply {
      text = title
      setTextColor(Color.WHITE)
      setTextSize(TypedValue.COMPLEX_UNIT_SP, 18f)
      maxLines = 1
    }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))

    val progress = ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal).apply {
      max = 100
      isIndeterminate = false
    }
    val web = WebView(this).also { web = it }
    web.settings.javaScriptEnabled = true
    web.settings.domStorageEnabled = true
    CookieManager.getInstance().setAcceptCookie(true)
    CookieManager.getInstance().setAcceptThirdPartyCookies(web, true)
    web.webChromeClient = object : WebChromeClient() {
      override fun onProgressChanged(view: WebView, newProgress: Int) {
        progress.progress = newProgress
        progress.visibility = if (newProgress < 100) View.VISIBLE else View.INVISIBLE
      }
    }
    web.webViewClient = object : WebViewClient() {
      override fun onPageFinished(view: WebView, url: String) {
        if (over) return
        val cookies = CookieManager.getInstance().getCookie(home) ?: ""
        if (uniffi.ytm_mobile.signInPage(url, cookies)) {
          over = true
          forgetCookies()
          finish()
        }
      }
    }

    val page = FrameLayout(this)
    page.addView(web, FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
    page.addView(progress, FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(3f)).apply { topMargin = -dp(1f) })
    val root = LinearLayout(this).apply {
      orientation = LinearLayout.VERTICAL
      setBackgroundColor(Color.rgb(0x20, 0x20, 0x20))
      addView(bar, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(56f)))
      addView(page, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
    }
    // Drawn edge to edge: the bars of the system and the keyboard keep their room.
    ViewCompat.setOnApplyWindowInsetsListener(root) { v, insets ->
      val bars = insets.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout() or WindowInsetsCompat.Type.ime())
      v.setPadding(bars.left, bars.top, bars.right, bars.bottom)
      WindowInsetsCompat.CONSUMED
    }
    setContentView(root)
    forgetCookies { web.loadUrl(start) }
  }

  @Deprecated("Back within the page first, as a browser's does")
  override fun onBackPressed() {
    val web = web
    if (web != null && web.canGoBack()) web.goBack() else finish()
  }

  override fun onDestroy() {
    if (!over) {
      over = true
      uniffi.ytm_mobile.signInClosed(null)
    }
    web?.destroy()
    web = null
    super.onDestroy()
  }
}
