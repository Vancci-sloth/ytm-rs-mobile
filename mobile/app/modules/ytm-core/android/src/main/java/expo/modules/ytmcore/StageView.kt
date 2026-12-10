package expo.modules.ytmcore

import android.content.Context
import android.graphics.SurfaceTexture
import android.view.MotionEvent
import android.view.Surface
import android.view.TextureView
import expo.modules.kotlin.AppContext
import expo.modules.kotlin.views.ExpoView

/**
 * A surface the Rust core draws on itself, with the desktop's code (mobile/rust/src/stage.rs):
 * the pages' background (`kind` 0), Now playing's (1), its lyrics (2, see-through, and
 * touched: the core gets the fingers as egui does), the music video (3), the cover's
 * animated clip (4) or the video in full screen (5), see-through where there's no picture yet. The core draws on a thread of its own;
 * this only hands it the surface, its size, whether the pages are light, and touches.
 */
class StageView(context: Context, appContext: AppContext) : ExpoView(context, appContext), TextureView.SurfaceTextureListener {
  override val shouldUseAndroidLayout = true

  private val texture = TextureView(context).also {
    it.isOpaque = true
    it.surfaceTextureListener = this
    addView(it, LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT))
  }

  /** The core's handle while it draws here, else 0. */
  private var handle = 0L
  private var surface: Surface? = null

  var kind = 0
    set(value) {
      if (field == value) return
      field = value
      texture.isOpaque = value < LYRICS
      // Drawn anew for the other kind.
      val st = texture.surfaceTexture ?: return
      detach()
      attach(st, texture.width, texture.height)
    }

  var light = false
    set(value) {
      field = value
      if (handle != 0L) CoreNative.stageSetLight(handle, value)
    }

  private fun attach(st: SurfaceTexture, width: Int, height: Int) {
    val s = Surface(st)
    surface = s
    handle = CoreNative.stageAttach(s, kind, width, height, resources.displayMetrics.density, light)
    if (handle != 0L && !isShown) CoreNative.stageSetShown(handle, false)
  }

  // Hidden (the pages under Now playing), it stops drawing until it shows again.
  override fun onVisibilityAggregated(isVisible: Boolean) {
    super.onVisibilityAggregated(isVisible)
    if (handle != 0L) CoreNative.stageSetShown(handle, isVisible)
  }

  private fun detach() {
    if (handle != 0L) CoreNative.stageDetach(handle)
    handle = 0L
    surface?.release()
    surface = null
  }

  /** The gesture's first finger: egui's pointer follows it. */
  private var firstFinger = -1

  override fun onTouchEvent(e: MotionEvent): Boolean {
    if (kind != LYRICS || handle == 0L) return super.onTouchEvent(e)
    fun send(action: Int, i: Int) {
      val id = e.getPointerId(i)
      CoreNative.stageTouch(handle, action, id, id == firstFinger, e.getX(i), e.getY(i))
    }
    when (e.actionMasked) {
      MotionEvent.ACTION_DOWN -> {
        firstFinger = e.getPointerId(0)
        // The lyrics scroll themselves: nothing around them takes the gesture.
        parent?.requestDisallowInterceptTouchEvent(true)
        send(0, 0)
      }
      MotionEvent.ACTION_POINTER_DOWN -> send(0, e.actionIndex)
      MotionEvent.ACTION_MOVE -> for (i in 0 until e.pointerCount) send(1, i)
      MotionEvent.ACTION_POINTER_UP -> send(2, e.actionIndex)
      MotionEvent.ACTION_UP -> {
        send(2, e.actionIndex)
        firstFinger = -1
      }
      MotionEvent.ACTION_CANCEL -> {
        for (i in 0 until e.pointerCount) send(3, i)
        firstFinger = -1
      }
    }
    return true
  }

  override fun onSurfaceTextureAvailable(st: SurfaceTexture, width: Int, height: Int) = attach(st, width, height)

  override fun onSurfaceTextureSizeChanged(st: SurfaceTexture, width: Int, height: Int) {
    if (handle != 0L) CoreNative.stageResize(handle, width, height)
  }

  override fun onSurfaceTextureDestroyed(st: SurfaceTexture): Boolean {
    // Back once the core has stopped drawing on it.
    detach()
    return true
  }

  override fun onSurfaceTextureUpdated(st: SurfaceTexture) {}

  private companion object {
    const val LYRICS = 2
  }
}
