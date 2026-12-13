package expo.modules.ytmcore

import android.app.PendingIntent
import android.os.Build
import androidx.media3.session.CacheBitmapLoader
import androidx.media3.session.DefaultMediaNotificationProvider
import androidx.media3.session.MediaSession
import androidx.media3.session.MediaSessionService

/**
 * Keeps the music playing with the app in the background, and gives it its media
 * session: the notification, the lock screen, headphone and Bluetooth buttons, a car or
 * a watch. Media3 brings it to the foreground while the player plays.
 */
class PlaybackService : MediaSessionService() {
  private var session: MediaSession? = null

  override fun onCreate() {
    super.onCreate()
    // Started by a media button with the app closed: the core starts here.
    CoreHost.start(this)
    val player = CorePlayer(this)
    val builder = MediaSession.Builder(this, player)
    // Android 13's player, on the lock screen and in the shade, shows the cover as "Tajo".
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
      builder.setBitmapLoader(CacheBitmapLoader(TajoBitmapLoader(this)))
    }
    // A tap on the notification opens the app.
    packageManager.getLaunchIntentForPackage(packageName)?.let { launch ->
      builder.setSessionActivity(PendingIntent.getActivity(this, 0, launch, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT))
    }
    session = builder.build()
    // The app's own mark where Android's player shows whose it is, not Media3's ▶.
    setMediaNotificationProvider(DefaultMediaNotificationProvider(this).apply { setSmallIcon(R.drawable.onii_notification) })
  }

  override fun onGetSession(controllerInfo: MediaSession.ControllerInfo): MediaSession? = session

  override fun onDestroy() {
    // The app's session is kept first: Android may not come back to it.
    uniffi.ytm_mobile.savePlayer()
    session?.run {
      player.release()
      release()
    }
    session = null
    super.onDestroy()
  }
}
