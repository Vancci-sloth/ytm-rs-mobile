package expo.modules.ytmcore

import android.util.Base64
import expo.modules.kotlin.functions.Queues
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

  /** Notifies the core on Wi-Fi / cellular handovers so dead sockets reset immediately. */
  @JvmStatic
  external fun onNetworkChanged(metered: Boolean, cellular: Boolean, downKbps: Int)

  /** Gives back to the phone the memory already freed that the allocator keeps at hand. */
  @JvmStatic
  external fun giveBack()

  /** Draws on `surface` (mobile/rust/src/stage.rs): a handle for the calls below, or 0. */
  @JvmStatic
  external fun stageAttach(surface: android.view.Surface, kind: Int, width: Int, height: Int, density: Float, light: Boolean): Long

  @JvmStatic
  external fun stageResize(handle: Long, width: Int, height: Int)

  /** Whether its first frame is on the surface. */
  @JvmStatic
  external fun stageDrawn(handle: Long): Boolean

  @JvmStatic
  external fun stageSetLight(handle: Long, light: Boolean)

  /** Now playing's background is one colour fading into another, instead of the theme's. */
  @JvmStatic
  external fun stageSetTint(handle: Long, top: Int, bottom: Int)

  @JvmStatic
  external fun stageSetShown(handle: Long, shown: Boolean)

  @JvmStatic
  external fun stageTouch(handle: Long, action: Int, pointer: Int, first: Boolean, x: Float, y: Float)

  /** Where the song is, its milliseconds in the high half, and how long it is, in the low. */
  @JvmStatic
  external fun songPlace(): Long

  /** Stops drawing; back once nothing draws on the surface any more. */
  @JvmStatic
  external fun stageDetach(handle: Long)
}

/** `saveTextDocument`'s request to Android's save dialog (the document picker's is 4137). */
private const val SAVE_DOCUMENT_CODE = 7311

/**
 * The Rust core (mobile/rust), for JavaScript. Requests go in as JSON; everything the
 * core says comes back through the `onCoreEvent` event (see CoreHost).
 */
class YtmCoreModule : Module() {
  /** The window whose insets are watched, and what they were last said to be. */
  private var watched: android.view.View? = null
  private var lastInsets: Map<String, Float>? = null

  /** A save Android's dialog is open for (`saveTextDocument`): the text and who waits. */
  private var pendingSave: Pair<String, expo.modules.kotlin.Promise>? = null

  private fun insetsOf(view: android.view.View?): Map<String, Float> {
    val insets = view?.let { androidx.core.view.ViewCompat.getRootWindowInsets(it) }
    val bars = insets?.getInsets(
      androidx.core.view.WindowInsetsCompat.Type.systemBars() or androidx.core.view.WindowInsetsCompat.Type.displayCutout()
    )
    val density = view?.resources?.displayMetrics?.density ?: 1f
    return mapOf(
      "top" to (bars?.top ?: 0) / density,
      "bottom" to (bars?.bottom ?: 0) / density,
      "left" to (bars?.left ?: 0) / density,
      "right" to (bars?.right ?: 0) / density,
    )
  }

  override fun definition() = ModuleDefinition {
    Name("YtmCore")

    Events("onCoreEvent", "onInsets")

    // What the core draws itself: the background (StageView).
    View(StageView::class) {
      Prop("kind") { view: StageView, kind: String ->
        view.kind = when (kind) {
          "nowPlaying" -> 1
          "lyrics" -> 2
          "video" -> 3
          "coverClip" -> 4
          "videoFull" -> 5
          "npOver" -> 6
          else -> 0
        }
      }
      Prop("light") { view: StageView, light: Boolean ->
        view.light = light
      }
      Prop("tint") { view: StageView, tint: IntArray? ->
        view.tint = tint
      }
      Prop("inWindow") { view: StageView, inWindow: Boolean ->
        view.inWindow = inWindow
      }
      OnViewDidUpdateProps { view: StageView ->
        view.show()
      }
    }

    View(SongLineView::class) {
      Name("SongLine")
      Prop("color") { view: SongLineView, color: Int -> view.color = color }
      Prop("follows") { view: SongLineView, follows: Boolean -> view.follows = follows }
      Prop("part") { view: SongLineView, part: Float -> view.part = part }
    }

    View(SongTimeView::class) {
      Name("SongTime")
      Prop("color") { view: SongTimeView, color: Int -> view.color = color }
      Prop("follows") { view: SongTimeView, follows: Boolean -> view.follows = follows }
      Prop("atEnd") { view: SongTimeView, atEnd: Boolean -> view.atEnd = atEnd }
      Prop("left") { view: SongTimeView, left: Boolean -> view.left = left }
      Prop("held") { view: SongTimeView, held: Float -> view.held = held }
      Prop("family") { view: SongTimeView, family: String? -> view.family = family }
      Prop("weight") { view: SongTimeView, weight: Int -> view.weight = weight }
      Prop("size") { view: SongTimeView, size: Float -> view.size = size }
      OnViewDidUpdateProps { view: SongTimeView -> view.dress() }
    }

    View(SoundBarsView::class) {
      Name("SoundBars")
      Prop("color") { view: SoundBarsView, color: Int -> view.color = color }
      Prop("playing") { view: SoundBarsView, playing: Boolean -> view.playing = playing }
    }

    OnCreate {
      CoreHost.js = { body -> sendEvent("onCoreEvent", body) }
    }

    OnDestroy {
      CoreHost.js = null
    }

    OnActivityEntersBackground {
      CoreHost.away(true)
    }

    OnActivityEntersForeground {
      CoreHost.away(false)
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

    // Now playing's Related panel.
    Function("related") {
      uniffi.ytm_mobile.related()
    }

    Function("relatedRetry") {
      uniffi.ytm_mobile.relatedRetry()
    }

    Function("playingFrom") {
      uniffi.ytm_mobile.playingFrom()
    }

    Function("suggest") { text: String ->
      uniffi.ytm_mobile.suggest(text)
    }

    Function("suggestions") { text: String ->
      uniffi.ytm_mobile.suggestions(text)
    }

    // Recognize song: its button and card, and what it hears for the card's meter.
    Function("recognize") { json: String ->
      uniffi.ytm_mobile.recognize(json)
    }

    Function("recognizeBars") {
      uniffi.ytm_mobile.recognizeBars()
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

    Function("shapePng") { kind: String, px: Int, density: Double ->
      uniffi.ytm_mobile.shapePng(kind, px.toUInt(), density.toFloat())?.let { "data:image/png;base64," + Base64.encodeToString(it, Base64.NO_WRAP) }
    }

    Function("playOn") { opened: Boolean ->
      uniffi.ytm_mobile.playOn(opened)
    }

    Function("comments") {
      uniffi.ytm_mobile.comments()
    }

    Function("commentsAct") { json: String ->
      uniffi.ytm_mobile.commentsAct(json)
    }

    Function("lyricsView") {
      uniffi.ytm_mobile.lyricsView()
    }

    Function("lyricsAct") { json: String ->
      uniffi.ytm_mobile.lyricsAct(json)
    }

    Function("transfer") {
      uniffi.ytm_mobile.transfer()
    }

    Function("transferAct") { json: String ->
      uniffi.ytm_mobile.transferAct(json)
    }

    Function("transferCard") {
      uniffi.ytm_mobile.transferCard()
    }

    Function("transferPick") {
      uniffi.ytm_mobile.transferPick()
    }

    Function("transferUsePick") { json: String ->
      uniffi.ytm_mobile.transferUsePick(json)
      null
    }

    Function("setNpBottom") { points: Double ->
      uniffi.ytm_mobile.setNpBottom(points.toFloat())
    }

    Function("ratings") { rows: List<String> ->
      uniffi.ytm_mobile.ratings(rows)
    }

    // A sideways shelf of `count` items `step` points apart goes one a swipe and slows
    // into place (`ShelfSnap`); a step of 0 lets it coast again.
    AsyncFunction("snapScroll") { view: android.view.View, step: Double, count: Int ->
      ShelfSnap.set(view, step, count)
    }.runOnQueue(Queues.MAIN)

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

    // Settings › App icon: the launcher's icon, one of the aliases plugins/withAppIcons.js
    // adds (`id`), the others switched off.
    Function("setAppIcon") { id: String, ids: List<String> ->
      val context = appContext.reactContext ?: return@Function null
      val pm = context.packageManager
      for (other in ids) {
        val state = if (other == id) android.content.pm.PackageManager.COMPONENT_ENABLED_STATE_ENABLED else android.content.pm.PackageManager.COMPONENT_ENABLED_STATE_DISABLED
        pm.setComponentEnabledSetting(android.content.ComponentName(context.packageName, "${context.packageName}.AppIcon_$other"), state, android.content.pm.PackageManager.DONT_KILL_APP)
      }
      null
    }

    Function("settingsView") { tab: String?, query: String ->
      uniffi.ytm_mobile.settingsView(tab, query)
    }

    Function("settingsSet") { key: String, value: String ->
      val out = uniffi.ytm_mobile.settingsSet(key, value)
      // Settings › Playback › Lock screen › Full shows over the lock screen: Android asks once.
      if (key == "lock_screen" && value == "\"full\"") {
        appContext.currentActivity?.let { activity -> activity.runOnUiThread { LockScreen.ask(activity) } }
      }
      out
    }

    // Settings › Playback › Keep screen on, while playing (the desktop's `awake`).
    Function("keepScreenOn") { on: Boolean ->
      val activity = appContext.currentActivity ?: return@Function
      activity.runOnUiThread {
        if (on) {
          activity.window.addFlags(android.view.WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        } else {
          activity.window.clearFlags(android.view.WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        }
      }
    }

    // The music video's full screen: the system's bars hidden (a swipe from an edge shows
    // them a moment), and a wide video with the phone on its side. Off, as it was.
    Function("videoFullScreen") { on: Boolean, wide: Boolean ->
      val activity = appContext.currentActivity ?: return@Function
      activity.runOnUiThread {
        val window = activity.window
        val bars = androidx.core.view.WindowCompat.getInsetsController(window, window.decorView)
        val types = androidx.core.view.WindowInsetsCompat.Type.systemBars()
        if (on) {
          bars.systemBarsBehavior = androidx.core.view.WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
          bars.hide(types)
        } else {
          bars.show(types)
        }
        activity.requestedOrientation =
          if (on && wide) android.content.pm.ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
          else android.content.pm.ActivityInfo.SCREEN_ORIENTATION_PORTRAIT
      }
    }

    // Picture in picture (the desktop's mini player with a video): the app shrinks to the
    // video, `width`×`height` in shape, in a corner over other apps. False where the phone
    // has none.
    Function("pictureInPicture") { width: Int, height: Int ->
      val activity = appContext.currentActivity ?: return@Function false
      if (android.os.Build.VERSION.SDK_INT < 26 || !activity.packageManager.hasSystemFeature(android.content.pm.PackageManager.FEATURE_PICTURE_IN_PICTURE)) {
        return@Function false
      }
      // Android takes shapes between 1:2.39 and 2.39:1.
      val ratio = (width.coerceAtLeast(1).toDouble() / height.coerceAtLeast(1)).coerceIn(1 / 2.38, 2.38)
      val params = android.app.PictureInPictureParams.Builder().setAspectRatio(android.util.Rational((ratio * 1000).toInt(), 1000)).build()
      activity.runOnUiThread {
        try {
          activity.enterPictureInPictureMode(params)
        } catch (e: IllegalStateException) {
          android.util.Log.w("ytm-core", "picture in picture: $e")
        }
      }
      true
    }

    // Whether the app is in picture in picture now: read as the window changes.
    Function("inPictureInPicture") {
      val activity = appContext.currentActivity ?: return@Function false
      android.os.Build.VERSION.SDK_INT >= 24 && activity.isInPictureInPictureMode
    }

    // Settings' Restart to apply (a language, a proxy): the app starts again, as the
    // desktop's does, its session kept first.
    Function("restart") {
      val context = appContext.reactContext ?: return@Function null
      uniffi.ytm_mobile.savePlayer()
      val launch = context.packageManager.getLaunchIntentForPackage(context.packageName) ?: return@Function null
      launch.addFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK or android.content.Intent.FLAG_ACTIVITY_CLEAR_TASK)
      val pending = android.app.PendingIntent.getActivity(context, 0, launch, android.app.PendingIntent.FLAG_CANCEL_CURRENT or android.app.PendingIntent.FLAG_IMMUTABLE)
      val alarms = context.getSystemService(android.content.Context.ALARM_SERVICE) as android.app.AlarmManager
      alarms.set(android.app.AlarmManager.RTC, System.currentTimeMillis() + 300, pending)
      context.stopService(android.content.Intent(context, PlaybackService::class.java))
      Runtime.getRuntime().exit(0)
      null
    }

    // Copy link: the desktop puts it on the clipboard, and so does the phone.
    Function("copy") { text: String ->
      val context = appContext.reactContext ?: return@Function
      val clipboard = context.getSystemService(android.content.Context.CLIPBOARD_SERVICE) as android.content.ClipboardManager
      clipboard.setPrimaryClip(android.content.ClipData.newPlainText("link", text))
    }

    // A file the core made (a playlist's Export, the settings file): Android's own save
    // dialog asks where it goes, as the desktop's file picker does. True once written,
    // false when the person backed out.
    AsyncFunction("saveTextDocument") { name: String, mime: String, text: String, promise: expo.modules.kotlin.Promise ->
      if (pendingSave != null) {
        promise.reject("ERR_SAVE_IN_PROGRESS", "A save is already open", null)
        return@AsyncFunction
      }
      val intent = android.content.Intent(android.content.Intent.ACTION_CREATE_DOCUMENT).apply {
        addCategory(android.content.Intent.CATEGORY_OPENABLE)
        type = mime
        putExtra(android.content.Intent.EXTRA_TITLE, name)
      }
      pendingSave = text to promise
      try {
        appContext.throwingActivity.startActivityForResult(intent, SAVE_DOCUMENT_CODE)
      } catch (e: Exception) {
        pendingSave = null
        promise.reject("ERR_SAVE", e.message ?: e.toString(), e)
      }
    }

    OnActivityResult { _, (requestCode, resultCode, data) ->
      if (requestCode != SAVE_DOCUMENT_CODE) return@OnActivityResult
      val (text, promise) = pendingSave ?: return@OnActivityResult
      pendingSave = null
      val uri = data?.data
      if (resultCode != android.app.Activity.RESULT_OK || uri == null) {
        promise.resolve(false)
        return@OnActivityResult
      }
      val resolver = appContext.reactContext?.contentResolver
      if (resolver == null) {
        promise.reject("ERR_SAVE", "No app context", null)
        return@OnActivityResult
      }
      // Off the main thread: a file in the cloud can take a while to write.
      Thread {
        try {
          // "wt" empties a file picked again; a provider without it takes "w".
          val out = try { resolver.openOutputStream(uri, "wt") } catch (_: Exception) { resolver.openOutputStream(uri, "w") }
          out?.use { it.write(text.toByteArray(Charsets.UTF_8)) } ?: throw java.io.IOException("Couldn't open $uri")
          promise.resolve(true)
        } catch (e: Exception) {
          promise.reject("ERR_SAVE", e.message ?: e.toString(), e)
        }
      }.start()
    }

    Function("position") {
      uniffi.ytm_mobile.position()
    }

    Function("coverImage") { thumbs: String, px: Int ->
      uniffi.ytm_mobile.coverImage(thumbs, px.toUInt())
    }

    // What the status bar, the navigation bar and a cutout cover of the window, in dp:
    // the app draws edge to edge and keeps its controls clear of them. Asked once, it
    // also says `onInsets` whenever they change: a navigation bar that wasn't there yet
    // as the app started (`useInsets`).
    Function("insets") {
      val activity = appContext.currentActivity
      val view = activity?.window?.decorView
      if (view != null && view !== watched) {
        watched = view
        // The app paints under a three-button navigation bar itself (its tab bar runs to
        // the edge): without the system's veil over it.
        if (android.os.Build.VERSION.SDK_INT >= 29) activity.runOnUiThread { activity.window.isNavigationBarContrastEnforced = false }
        view.viewTreeObserver.addOnGlobalLayoutListener {
          val now = insetsOf(view)
          if (now != lastInsets) {
            lastInsets = now
            sendEvent("onInsets", now)
          }
        }
      }
      insetsOf(view).also { lastInsets = it }
    }

    // The phone's accent, read again: it changes with the wallpaper.
    Function("readSystemAccent") {
      appContext.reactContext?.let { CoreHost.readSystemAccent(it) }
    }
  }
}
