package expo.modules.ytmcore

import android.util.Base64
import expo.modules.kotlin.modules.Module
import expo.modules.kotlin.modules.ModuleDefinition

/** The core's own JNI entry points (mobile/rust/src/android_context.rs). */
object CoreNative {
  init {
    System.loadLibrary("ytm_mobile")
  }

  /** Hands the app's Context to the core, for Android's Java APIs (the audio output). */
  @JvmStatic
  external fun initAndroidContext(context: android.content.Context)

  /** Draws on `surface` (mobile/rust/src/stage.rs): a handle for the calls below, or 0. */
  @JvmStatic
  external fun stageAttach(surface: android.view.Surface, kind: Int, width: Int, height: Int, density: Float, light: Boolean): Long

  @JvmStatic
  external fun stageResize(handle: Long, width: Int, height: Int)

  @JvmStatic
  external fun stageSetLight(handle: Long, light: Boolean)

  @JvmStatic
  external fun stageSetShown(handle: Long, shown: Boolean)

  @JvmStatic
  external fun stageTouch(handle: Long, action: Int, pointer: Int, first: Boolean, x: Float, y: Float)

  /** Stops drawing; back once nothing draws on the surface any more. */
  @JvmStatic
  external fun stageDetach(handle: Long)
}

/**
 * The Rust core (mobile/rust), for JavaScript. Requests go in as JSON; everything the
 * core says comes back through the `onCoreEvent` event (see CoreHost).
 */
class YtmCoreModule : Module() {
  override fun definition() = ModuleDefinition {
    Name("YtmCore")

    Events("onCoreEvent")

    // What the core draws itself: the background (StageView).
    View(StageView::class) {
      Prop("kind") { view: StageView, kind: String ->
        view.kind = when (kind) {
          "nowPlaying" -> 1
          "lyrics" -> 2
          else -> 0
        }
      }
      Prop("light") { view: StageView, light: Boolean ->
        view.light = light
      }
    }

    OnCreate {
      CoreHost.js = { body -> sendEvent("onCoreEvent", body) }
    }

    OnDestroy {
      CoreHost.js = null
    }

    Function("start") { language: String ->
      val context = appContext.reactContext ?: throw IllegalStateException("no React context")
      CoreHost.start(context, language)
    }

    Function("request") { json: String ->
      uniffi.ytm_mobile.request(json)
    }

    Function("player") { json: String ->
      uniffi.ytm_mobile.player(json)
    }

    Function("savePlayer") {
      uniffi.ytm_mobile.savePlayer()
    }

    Function("audio") { json: String ->
      uniffi.ytm_mobile.audio(json)
    }

    Function("tr") { id: String ->
      uniffi.ytm_mobile.tr(id)
    }

    Function("turnstileToken") { token: String?, error: String? ->
      uniffi.ytm_mobile.turnstileToken(token, error)
    }

    Function("look") {
      uniffi.ytm_mobile.look()
    }

    Function("setLook") { json: String ->
      uniffi.ytm_mobile.setLook(json)
    }

    Function("themeList") {
      uniffi.ytm_mobile.themeList()
    }

    Function("themeCover") { id: String ->
      uniffi.ytm_mobile.themeCover(id)?.let { "data:image/jpeg;base64," + Base64.encodeToString(it, Base64.NO_WRAP) }
    }

    Function("shell") {
      uniffi.ytm_mobile.shell()
    }

    Function("shellCommand") { json: String ->
      uniffi.ytm_mobile.shellCommand(json)
    }

    Function("content") { page: String ->
      uniffi.ytm_mobile.content(page)
    }

    Function("contentAct") { json: String ->
      uniffi.ytm_mobile.contentAct(json)
    }

    Function("account") {
      uniffi.ytm_mobile.account()
    }

    Function("dialog") { query: String ->
      uniffi.ytm_mobile.dialog(query)
    }

    Function("menu") { json: String ->
      uniffi.ytm_mobile.menu(json)
    }

    // Copy link: the desktop puts it on the clipboard, and so does the phone.
    Function("copy") { text: String ->
      val context = appContext.reactContext ?: return@Function
      val clipboard = context.getSystemService(android.content.Context.CLIPBOARD_SERVICE) as android.content.ClipboardManager
      clipboard.setPrimaryClip(android.content.ClipData.newPlainText("link", text))
    }

    Function("position") {
      uniffi.ytm_mobile.position()
    }

    Function("coverImage") { thumbs: String, px: Int ->
      uniffi.ytm_mobile.coverImage(thumbs, px.toUInt())
    }

    // What the status bar, the navigation bar and a cutout cover of the window, in dp:
    // the app draws edge to edge and keeps its controls clear of them.
    Function("insets") {
      val activity = appContext.currentActivity
      val view = activity?.window?.decorView
      val insets = view?.let { androidx.core.view.ViewCompat.getRootWindowInsets(it) }
      val bars = insets?.getInsets(
        androidx.core.view.WindowInsetsCompat.Type.systemBars() or androidx.core.view.WindowInsetsCompat.Type.displayCutout()
      )
      val density = activity?.resources?.displayMetrics?.density ?: 1f
      mapOf(
        "top" to (bars?.top ?: 0) / density,
        "bottom" to (bars?.bottom ?: 0) / density,
        "left" to (bars?.left ?: 0) / density,
        "right" to (bars?.right ?: 0) / density,
      )
    }

    // The phone's accent, read again: it changes with the wallpaper.
    Function("readSystemAccent") {
      appContext.reactContext?.let { CoreHost.readSystemAccent(it) }
    }
  }
}
