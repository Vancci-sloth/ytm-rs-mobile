package expo.modules.ytmcore

import android.content.ComponentName
import android.content.Context
import android.os.Handler
import android.os.Looper
import android.util.Log
import androidx.media3.session.MediaController
import androidx.media3.session.SessionToken
import com.google.common.util.concurrent.ListenableFuture
import uniffi.ytm_mobile.Event
import uniffi.ytm_mobile.Listener
import uniffi.ytm_mobile.MediaState

/**
 * The Rust core for the whole process: started once, by the app or by the playback
 * service (whichever comes first), and its events passed on to whoever listens: the
 * JavaScript side, while there is one, and the media session.
 */
object CoreHost {
  private const val TAG = "ytm-core"
  private val main = Handler(Looper.getMainLooper())
  private var started = false
  private var controller: ListenableFuture<MediaController>? = null

  /** The JavaScript side's listener (YtmCoreModule), while the app's React instance lives. */
  @Volatile var js: ((Map<String, Any?>) -> Unit)? = null

  /** What the system's media controls show, as last told; the session follows it. */
  var media: MediaState? = null
    private set
  private val mediaListeners = mutableListOf<(MediaState) -> Unit>()

  private val listener = object : Listener {
    override fun onEvent(event: Event) {
      if (event is Event.Media) {
        main.post {
          media = event.state
          mediaListeners.toList().forEach { it(event.state) }
        }
        return
      }
      val body: Map<String, Any?> = when (event) {
        is Event.OpenUrl -> mapOf("kind" to "openUrl", "url" to event.url)
        is Event.TurnstileNeeded -> mapOf("kind" to "turnstileNeeded")
        is Event.Response -> mapOf("kind" to "response", "json" to event.json)
        is Event.Audio -> mapOf("kind" to "audio", "json" to event.json)
        is Event.Player -> mapOf("kind" to "player", "json" to event.json)
        is Event.Media -> return
      }
      // The React instance may be going away (the activity closed while music plays on).
      try {
        js?.invoke(body)
      } catch (e: Exception) {
        Log.w(TAG, "event for JavaScript dropped: $e")
      }
    }
  }

  /** Starts the core once. `language` is an interface language (`es-ES`) or '' for the system's. */
  @Synchronized
  fun start(context: Context, language: String = "") {
    val app = context.applicationContext
    if (!started) {
      CoreNative.initAndroidContext(app)
      started = true
    }
    // Safe to repeat: the core starts once and takes the listener again.
    uniffi.ytm_mobile.start(app.filesDir.absolutePath, language, listener)
    // A controller keeps the playback service (and its session) up while the app runs;
    // the service keeps itself in the foreground while music plays.
    if (controller == null) {
      val token = SessionToken(app, ComponentName(app, PlaybackService::class.java))
      main.post { controller = MediaController.Builder(app, token).buildAsync() }
    }
  }

  fun onMedia(l: (MediaState) -> Unit) {
    mediaListeners.add(l)
  }

  fun offMedia(l: (MediaState) -> Unit) {
    mediaListeners.remove(l)
  }
}
