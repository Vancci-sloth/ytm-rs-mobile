package expo.modules.ytmcore

import android.Manifest
import android.app.Activity
import android.app.KeyguardManager
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.provider.Settings
import android.util.Log
import android.view.ViewTreeObserver
import androidx.core.app.NotificationCompat

/**
 * Settings › Playback › Lock screen › Full: Onii-Sound's own page over the lock screen
 * while music plays (`LockScreenActivity`). An app can't open a page from the background;
 * one whose accessibility service is on may (`LockScreenService`), and then the page opens
 * as the screen goes off, so that the screen comes back on to it, as to Android's own.
 * Without the service it's asked of Android as a full-screen notification as the screen
 * comes on, which Android turns into the page over its lock screen a moment later (not as
 * the screen goes off: Android would turn the screen back on for it); the notification
 * goes as the page opens. That takes notifications (Android 13) and full-screen
 * notifications (14). Picking Full asks for notifications, then opens the service's page
 * in Settings › Accessibility.
 */
object LockScreen {
  private const val TAG = "ytm-core"
  private const val CHANNEL = "lock_screen"
  private const val NOTIFICATION = 0x0715
  private const val ASK = 0x0715

  /** Settings › Playback › Lock screen is Full, and Android can show the page. */
  fun wanted(): Boolean =
    Build.VERSION.SDK_INT >= Build.VERSION_CODES.O_MR1 &&
      try {
        uniffi.ytm_mobile.setting("lock_screen") == "full"
      } catch (e: Throwable) {
        false
      }

  /** May post the full-screen notification Android turns into the page. */
  private fun notifies(context: Context): Boolean {
    val nm = context.getSystemService(NotificationManager::class.java)
    if (!nm.areNotificationsEnabled()) return false
    return Build.VERSION.SDK_INT < Build.VERSION_CODES.UPSIDE_DOWN_CAKE || nm.canUseFullScreenIntent()
  }

  /** Full was just picked: what Android asks the person, one thing after the other. */
  fun ask(activity: Activity) {
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
      activity.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
    ) {
      activity.requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), ASK)
      // Back from Android's question, the next one.
      val tree = activity.window.decorView.viewTreeObserver
      tree.addOnWindowFocusChangeListener(object : ViewTreeObserver.OnWindowFocusChangeListener {
        override fun onWindowFocusChanged(hasFocus: Boolean) {
          if (!hasFocus) return
          activity.window.decorView.viewTreeObserver.removeOnWindowFocusChangeListener(this)
          askService(activity)
        }
      })
      return
    }
    askService(activity)
  }

  /** The service's own page in Settings › Accessibility, or the list where it is. */
  private fun askService(activity: Activity) {
    if (LockScreenService.on) return
    val component = ComponentName(activity, LockScreenService::class.java).flattenToString()
    try {
      activity.startActivity(Intent("android.settings.ACCESSIBILITY_DETAILS_SETTINGS").putExtra(Intent.EXTRA_COMPONENT_NAME, component))
    } catch (e: Exception) {
      activity.startActivity(Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS))
    }
  }

  private val main = Handler(Looper.getMainLooper())
  private var pending: Runnable? = null

  /**
   * The screen went off while music plays: with the service, the page opens behind it,
   * once Android has locked, which can be a while after the screen goes off (Settings ›
   * Security › Lock after).
   */
  fun onScreenOff(context: Context) {
    cancelPending()
    if (!LockScreenService.on) return
    val app = context.applicationContext
    val keyguard = app.getSystemService(KeyguardManager::class.java)
    val since = SystemClock.elapsedRealtime()
    val check = object : Runnable {
      override fun run() {
        pending = null
        if (keyguard.isKeyguardLocked) {
          show(app)
          return
        }
        // Locking after up to half an hour; looked at less often as time goes by.
        val waited = SystemClock.elapsedRealtime() - since
        if (waited > 31 * 60_000L || !wanted()) return
        pending = this
        main.postDelayed(this, if (waited < 15_000) 1_000 else 5_000)
      }
    }
    pending = check
    main.postDelayed(check, 300)
  }

  /** The screen came on while music plays: the page now if it isn't there yet. */
  fun onScreenOn(context: Context) {
    cancelPending()
    show(context)
  }

  private fun cancelPending() {
    pending?.let(main::removeCallbacks)
    pending = null
  }

  /** The page, if the phone's locked and it's wanted. */
  private fun show(context: Context) {
    if (LockScreenActivity.open) return
    val direct = LockScreenService.on
    val skip = when {
      !wanted() -> "Settings › Lock screen isn't Full"
      !direct && !notifies(context) -> "not allowed to"
      !context.getSystemService(KeyguardManager::class.java).isKeyguardLocked -> "not locked"
      CoreHost.media.let { it == null || it.empty || !it.playing } -> "nothing playing"
      else -> null
    }
    if (skip != null) {
      Log.i(TAG, "lock screen: not shown, $skip")
      return
    }
    val page = Intent(context, LockScreenActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_NO_USER_ACTION)
    if (direct) {
      try {
        context.startActivity(page)
        return
      } catch (e: Exception) {
        Log.w(TAG, "lock screen: couldn't open it: $e")
      }
    }
    if (notifies(context)) notify(context, page)
  }

  private fun notify(context: Context, page: Intent) {
    val media = CoreHost.media ?: return
    val nm = context.getSystemService(NotificationManager::class.java)
    if (nm.getNotificationChannel(CHANNEL) == null) {
      // High, as a full-screen notification needs; silent, since it's only there for a moment.
      nm.createNotificationChannel(
        NotificationChannel(CHANNEL, uniffi.ytm_mobile.tr("lock-screen-channel"), NotificationManager.IMPORTANCE_HIGH).apply {
          setSound(null, null)
          enableVibration(false)
          enableLights(false)
          setShowBadge(false)
        },
      )
    }
    val open = PendingIntent.getActivity(context, NOTIFICATION, page, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
    val notification = NotificationCompat.Builder(context, CHANNEL)
      .setSmallIcon(R.drawable.onii_notification)
      .setContentTitle(media.title)
      .setContentText(media.artist)
      .setPriority(NotificationCompat.PRIORITY_HIGH)
      .setVisibility(NotificationCompat.VISIBILITY_PUBLIC)
      .setFullScreenIntent(open, true)
      .setContentIntent(open)
      .setAutoCancel(true)
      // Not turned into the page (the phone was unlocked meanwhile): gone on its own.
      .setTimeoutAfter(4_000)
      .build()
    nm.notify(NOTIFICATION, notification)
  }

  /** The page opened: its notification, if any, has done its job. */
  fun opened(context: Context) {
    context.getSystemService(NotificationManager::class.java).cancel(NOTIFICATION)
  }
}
