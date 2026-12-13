package expo.modules.ytmcore

import android.app.Activity
import android.app.KeyguardManager
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.graphics.Color
import android.os.Build
import android.os.Bundle
import androidx.annotation.RequiresApi
import androidx.core.content.ContextCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import uniffi.ytm_mobile.MediaState

/**
 * Onii-Sound's own lock screen ("Reloj-portada", `LockScreenView`), over Android's while
 * music plays (`LockScreen`). A swipe up unlocks, as on Android's; unlocked any other way
 * (a fingerprint), it's gone too.
 */
@RequiresApi(Build.VERSION_CODES.O_MR1)
class LockScreenActivity : Activity() {
  companion object {
    /** Open (on show, or waiting behind a screen that went off): not asked for again. */
    @Volatile var open = false
  }

  private lateinit var view: LockScreenView

  private val onMedia: (MediaState) -> Unit = { state ->
    if (state.empty) finish() else view.media(state)
  }

  private val receiver = object : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
      when (intent.action) {
        Intent.ACTION_USER_PRESENT -> finish()
        else -> view.invalidate()
      }
    }
  }

  override fun onCreate(savedInstanceState: Bundle?) {
    super.onCreate(savedInstanceState)
    open = true
    setShowWhenLocked(true)
    setTurnScreenOn(false)
    // There at once, not opening like an app; and gone at once once unlocked.
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
      overrideActivityTransition(OVERRIDE_TRANSITION_OPEN, 0, 0)
      overrideActivityTransition(OVERRIDE_TRANSITION_CLOSE, 0, 0)
    } else {
      @Suppress("DEPRECATION")
      overridePendingTransition(0, 0)
    }
    LockScreen.opened(this)
    WindowCompat.setDecorFitsSystemWindows(window, false)
    @Suppress("DEPRECATION")
    window.statusBarColor = Color.TRANSPARENT
    @Suppress("DEPRECATION")
    window.navigationBarColor = Color.TRANSPARENT
    view = LockScreenView(this, ::unlock)
    setContentView(view)
    // No navigation bar, as on Android's lock screen; a swipe from the edge shows it a moment.
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) window.isNavigationBarContrastEnforced = false
    WindowInsetsControllerCompat(window, view).apply {
      isAppearanceLightStatusBars = false
      isAppearanceLightNavigationBars = false
      systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
      hide(WindowInsetsCompat.Type.navigationBars())
    }
    CoreHost.media?.let { view.media(it, CoreHost.mediaAt) }
    CoreHost.onMedia(onMedia)
    val filter = IntentFilter().apply {
      addAction(Intent.ACTION_USER_PRESENT)
      // The clock.
      addAction(Intent.ACTION_TIME_TICK)
      addAction(Intent.ACTION_TIME_CHANGED)
      addAction(Intent.ACTION_TIMEZONE_CHANGED)
    }
    ContextCompat.registerReceiver(this, receiver, filter, ContextCompat.RECEIVER_NOT_EXPORTED)
  }

  override fun onResume() {
    super.onResume()
    view.invalidate()
  }

  /** Swiped up: Android's own unlock (the PIN, a face), then away. */
  private fun unlock() {
    val keyguard = getSystemService(KeyguardManager::class.java)
    if (!keyguard.isKeyguardLocked) {
      finish()
      return
    }
    keyguard.requestDismissKeyguard(
      this,
      object : KeyguardManager.KeyguardDismissCallback() {
        override fun onDismissSucceeded() = finish()
        override fun onDismissCancelled() = view.settle()
        override fun onDismissError() = view.settle()
      },
    )
  }

  override fun finish() {
    super.finish()
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
      @Suppress("DEPRECATION")
      overridePendingTransition(0, 0)
    }
  }

  override fun onDestroy() {
    open = false
    CoreHost.offMedia(onMedia)
    unregisterReceiver(receiver)
    super.onDestroy()
  }
}
