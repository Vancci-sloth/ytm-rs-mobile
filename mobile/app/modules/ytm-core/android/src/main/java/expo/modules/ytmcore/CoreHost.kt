package expo.modules.ytmcore

import android.app.Application
import android.content.ComponentCallbacks2
import android.content.ComponentName
import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import java.io.File
import android.os.Build
import android.os.Environment
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.util.Log
import androidx.media3.session.MediaController
import androidx.media3.session.SessionToken
import com.google.common.util.concurrent.ListenableFuture
import uniffi.ytm_mobile.Event
import uniffi.ytm_mobile.Listener
import uniffi.ytm_mobile.MediaState
import kotlin.concurrent.thread

/**
 * The Rust core for the whole process: started once, by the app or by the playback
 * service (whichever comes first), and its events passed on to whoever listens: the
 * JavaScript side, while there is one, and the media session.
 */
object CoreHost {
  private const val TAG = "ytm-core"
  private val main = Handler(Looper.getMainLooper())
  private var started = false
  private var networkWatcherRegistered = false
  private var lastNetworkHandle: Long = -1L
  private var lastCellular: Boolean? = null
  private var lastMetered: Boolean? = null
  private var controller: ListenableFuture<MediaController>? = null
  private var appContext: Context? = null

  /** The JavaScript side's listener (YtmCoreModule), while the app's React instance lives. */
  @Volatile var js: ((Map<String, Any?>) -> Unit)? = null

  /** What the system's media controls show, as last told; the session follows it. */
  var media: MediaState? = null
    private set
  /** When `media` came (`SystemClock.elapsedRealtime`): its position counts on from then while playing. */
  var mediaAt = 0L
    private set
  private val mediaListeners = mutableListOf<(MediaState) -> Unit>()

  /** Told that the player said something, on whichever thread it did. */
  interface PlayerWatcher {
    fun onPlayer()
  }

  private val playerWatchers = java.util.concurrent.CopyOnWriteArraySet<PlayerWatcher>()

  fun watch(w: PlayerWatcher) {
    playerWatchers.add(w)
  }

  fun unwatch(w: PlayerWatcher) {
    playerWatchers.remove(w)
  }

  private val listener = object : Listener {
    override fun onEvent(event: Event) {
      if (event is Event.Media) {
        main.post {
          // The queue comes only when it changed: it's the one last told.
          val state = if (event.state.queue == null) event.state.copy(queue = media?.queue) else event.state
          media = state
          mediaAt = SystemClock.elapsedRealtime()
          mediaListeners.toList().forEach { it(state) }
        }
        return
      }
      // A sign-in page: the app's own WebView, over whatever shows.
      if (event is Event.SignIn) {
        val context = appContext ?: return
        main.post { SignInActivity.open(context, event.title, event.start, event.home) }
        return
      }
      val body: Map<String, Any?> = when (event) {
        is Event.OpenUrl -> mapOf("kind" to "openUrl", "url" to event.url)
        is Event.TurnstileNeeded -> mapOf("kind" to "turnstileNeeded")
        is Event.Response -> mapOf("kind" to "response", "json" to event.json)
        is Event.Audio -> mapOf("kind" to "audio", "json" to event.json)
        is Event.Player -> mapOf("kind" to "player", "json" to event.json)
        is Event.Content -> mapOf("kind" to "content", "revision" to event.revision.toLong())
        is Event.Media, is Event.SignIn -> return
      }
      if (event is Event.Player) playerWatchers.forEach { it.onPlayer() }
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
    appContext = app
    if (!started) {
      CoreNative.initAndroidContext(app)
      registerNetworkWatcher(app)
      started = true
    }
    // Safe to repeat: the core starts once and takes the listener again.
    // Downloads go to the phone's Music folder, where other players find them. Before
    // Android 11 an app can't write there by path, so they go to the app's own.
    val music = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
      Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_MUSIC)
    } else {
      app.getExternalFilesDir(Environment.DIRECTORY_MUSIC) ?: File(app.filesDir, "Music")
    }
    uniffi.ytm_mobile.start(app.filesDir.absolutePath, music.absolutePath, language, listener)
    readSystemAccent(app)
    // A controller keeps the playback service (and its session) up while the app runs;
    // the service keeps itself in the foreground while music plays.
    if (controller == null) {
      val token = SessionToken(app, ComponentName(app, PlaybackService::class.java))
      main.post { controller = MediaController.Builder(app, token).buildAsync() }
    }
  }

  /**
   * Watches Android's active network so Wi-Fi <-> 4G/3G handovers immediately flush dead
   * sockets in Rust and inform stream adaptation about cellular / metered links.
   */
  private fun registerNetworkWatcher(app: Context) {
    if (networkWatcherRegistered) return
    networkWatcherRegistered = true
    try {
      val cm = app.getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager ?: return
      fun report(network: Network?, caps: NetworkCapabilities?, force: Boolean) {
        val handle = network?.networkHandle ?: -1L
        val cellular = caps?.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR) == true
        val metered = caps?.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED) != true
        val downKbps = caps?.linkDownstreamBandwidthKbps?.coerceAtLeast(0) ?: 0
        if (!force && handle == lastNetworkHandle && cellular == lastCellular && metered == lastMetered) {
          return
        }
        lastNetworkHandle = handle
        lastCellular = cellular
        lastMetered = metered
        CoreNative.onNetworkChanged(metered, cellular, downKbps)
      }
      val active = cm.activeNetwork
      if (active != null) {
        report(active, cm.getNetworkCapabilities(active), force = true)
      }
      cm.registerDefaultNetworkCallback(object : ConnectivityManager.NetworkCallback() {
        override fun onAvailable(network: Network) {
          report(network, cm.getNetworkCapabilities(network), force = network.networkHandle != lastNetworkHandle)
        }

        override fun onCapabilitiesChanged(network: Network, caps: NetworkCapabilities) {
          report(network, caps, force = false)
        }

        override fun onLost(network: Network) {
          if (network.networkHandle == lastNetworkHandle) {
            lastNetworkHandle = -1L
            CoreNative.onNetworkChanged(lastMetered ?: true, lastCellular ?: false, 0)
          }
        }
      })
    } catch (e: Exception) {
      Log.w(TAG, "network watcher unavailable: $e")
    }
  }

  /**
   * The phone's accent, for Accent colour › System and themes whose accent is the
   * system's: Material You's, in the shades the desktop takes from Windows' palette (a
   * light one for dark pages, a deep one for light). None before Android 12.
   */
  fun readSystemAccent(context: Context) {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S) {
      uniffi.ytm_mobile.setSystemAccent(null, null)
      return
    }
    val hex = { id: Int -> String.format("#%06x", context.getColor(id) and 0xffffff) }
    uniffi.ytm_mobile.setSystemAccent(hex(android.R.color.system_accent1_200), hex(android.R.color.system_accent1_600))
  }

  /** The app left the screen, or came back to it. */
  fun away(away: Boolean) {
    main.removeCallbacks(tidy)
    if (away) main.postDelayed(tidy, 10_000)
  }

  /**
   * Has the app let go of what it no longer uses, soon after it's left and now and then
   * while it's away. Android asks this of the apps nobody uses, and one with a song on
   * isn't: JavaScript, with nothing to do, would keep the pages it's done with for hours.
   */
  private val tidy = object : Runnable {
    override fun run() {
      (appContext as? Application)?.onTrimMemory(ComponentCallbacks2.TRIM_MEMORY_RUNNING_CRITICAL)
      // Once JavaScript is through with its own.
      main.postDelayed({ thread(name = "tidy") { CoreNative.giveBack() } }, 2_000)
      main.postDelayed(this, 600_000)
    }
  }

  fun onMedia(l: (MediaState) -> Unit) {
    mediaListeners.add(l)
  }

  fun offMedia(l: (MediaState) -> Unit) {
    mediaListeners.remove(l)
  }
}
