package expo.modules.ytmcore

import expo.modules.kotlin.modules.Module
import expo.modules.kotlin.modules.ModuleDefinition
import uniffi.ytm_mobile.Event
import uniffi.ytm_mobile.Listener

/**
 * The Rust core (mobile/rust), for JavaScript. Requests go in as JSON; everything the
 * core says comes back through the `onCoreEvent` event.
 */
/** The core's own JNI entry points (mobile/rust/src/android_context.rs). */
object CoreNative {
  init {
    System.loadLibrary("ytm_mobile")
  }

  /** Hands the app's Context to the core, for Android's Java APIs (the audio output). */
  @JvmStatic
  external fun initAndroidContext(context: android.content.Context)
}

class YtmCoreModule : Module() {
  private val listener = object : Listener {
    override fun onEvent(event: Event) {
      val body: Map<String, Any?> = when (event) {
        is Event.OpenUrl -> mapOf("kind" to "openUrl", "url" to event.url)
        is Event.TurnstileNeeded -> mapOf("kind" to "turnstileNeeded")
        is Event.Response -> mapOf("kind" to "response", "json" to event.json)
        is Event.Audio -> mapOf("kind" to "audio", "json" to event.json)
        is Event.Player -> mapOf("kind" to "player", "json" to event.json)
      }
      sendEvent("onCoreEvent", body)
    }
  }

  override fun definition() = ModuleDefinition {
    Name("YtmCore")

    Events("onCoreEvent")

    Function("start") { language: String ->
      val context = appContext.reactContext ?: throw IllegalStateException("no React context")
      CoreNative.initAndroidContext(context.applicationContext)
      uniffi.ytm_mobile.start(context.filesDir.absolutePath, language, listener)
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
  }
}
