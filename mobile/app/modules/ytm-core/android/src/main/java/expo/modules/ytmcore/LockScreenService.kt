package expo.modules.ytmcore

import android.accessibilityservice.AccessibilityService
import android.content.Intent
import android.view.accessibility.AccessibilityEvent

/**
 * Settings › Accessibility › Onii-Sound: what lets Settings › Playback › Lock screen ›
 * Full open its page as the screen goes off, so the screen comes back on to it. An app
 * can't open a page from the background, and Android's way around that for any app, a
 * full-screen notification, turns the screen back on; an app whose accessibility service
 * is on may. It reads nothing on the screen and does nothing else (`res/xml`).
 */
class LockScreenService : AccessibilityService() {
  companion object {
    /** On in Settings, and Android has it running. */
    @Volatile var on = false
      private set
  }

  override fun onServiceConnected() {
    on = true
  }

  override fun onAccessibilityEvent(event: AccessibilityEvent?) {}

  override fun onInterrupt() {}

  override fun onUnbind(intent: Intent?): Boolean {
    on = false
    return super.onUnbind(intent)
  }

  override fun onDestroy() {
    on = false
    super.onDestroy()
  }
}
