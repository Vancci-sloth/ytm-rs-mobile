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
}

/**
 * The Rust core (mobile/rust), for JavaScript. Requests go in as JSON; everything the
 * core says comes back through the `onCoreEvent` event (see CoreHost).
 */
class YtmCoreModule : Module() {
  override fun definition() = ModuleDefinition {
    Name("YtmCore")

    Events("onCoreEvent")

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

    // The phone's accent, read again: it changes with the wallpaper.
    Function("readSystemAccent") {
      appContext.reactContext?.let { CoreHost.readSystemAccent(it) }
    }
  }
}
