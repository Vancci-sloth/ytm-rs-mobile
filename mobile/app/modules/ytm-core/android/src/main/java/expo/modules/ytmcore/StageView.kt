package expo.modules.ytmcore

import android.content.Context
import android.graphics.Matrix
import android.graphics.PixelFormat
import android.graphics.Region
import android.graphics.SurfaceTexture
import android.os.Build
import android.view.Choreographer
import android.view.MotionEvent
import android.view.Surface
import android.view.SurfaceControl
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.TextureView
import android.view.View
import android.view.ViewTreeObserver
import expo.modules.kotlin.AppContext
import expo.modules.kotlin.views.ExpoView

/**
 * A surface the Rust core draws on itself, with the desktop's code (mobile/rust/src/stage.rs):
 * the pages' background (`kind` 0), Now playing's (1), its lyrics (2, see-through, and
 * touched: the core gets the fingers as egui does), the music video (3), the cover's
 * animated clip (4) or the video in full screen (5), see-through where there's no picture yet. The core draws on a thread of its own;
 * this only hands it the surface, its size, whether the pages are light, and touches.
 *
 * The backgrounds and the lyrics move all the while music plays, with everything else on the
 * page still. Theirs are layers of the screen's own under the app's window (a SurfaceView):
 * the screen puts them together, and the app draws nothing for their frames. The rest are
 * pictures in the window (a TextureView), which fade and round their corners with it.
 */
class StageView(context: Context, appContext: AppContext) :
  ExpoView(context, appContext), TextureView.SurfaceTextureListener, SurfaceHolder.Callback2 {
  override val shouldUseAndroidLayout = true

  /** The core's handle while it draws here, else 0. */
  private var handle = 0L
  /** The texture's, to let go; a layer's is its own. */
  private var surface: Surface? = null

  /** What it shows; none till the app says. */
  var kind = -1
  /** The lyrics over something the window itself draws (a theme's full-screen cover): a
   * picture in it like the rest, as a layer's place in the window shows what's under it. */
  var inWindow = false
  /** `kind` and `inWindow` as they're shown. */
  private var shows: Pair<Int, Boolean>? = null

  /** What the app says it shows, now that it has said it all. */
  fun show() {
    val wanted = kind to inWindow
    if (shows == wanted) return
    shows = wanted
    // Drawn anew for the other kind.
    removeAllViews()
    detach()
    val layered = Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE && (kind < LYRICS || (kind == LYRICS && !inWindow))
    addView(if (layered) layer() else texture(), LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT))
  }

  private fun texture(): View = TextureView(context).also {
    it.isOpaque = kind < LYRICS
    it.surfaceTextureListener = this
  }

  /** From Android 14, which can keep it while it's hidden: the pages come back from under
   * Now playing with their background there, not a hole till it's drawn again. */
  @androidx.annotation.RequiresApi(Build.VERSION_CODES.UPSIDE_DOWN_CAKE)
  private fun layer(): View = SurfaceView(context).also {
    it.setSurfaceLifecycle(SurfaceView.SURFACE_LIFECYCLE_FOLLOWS_ATTACHMENT)
    // Now playing's over the pages', and the lyrics over it (before Android 16, by coming
    // after it).
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.BAKLAVA) it.setCompositionOrder(kind - LYRICS - 1)
    else if (kind >= NOW_PLAYING) it.setZOrderMediaOverlay(true)
    it.holder.setFormat(if (kind == LYRICS) PixelFormat.TRANSLUCENT else PixelFormat.OPAQUE)
    it.holder.addCallback(this)
  }

  /** How much of a layer shows, last told to the screen. */
  private var opacity = -1f

  private val place = Matrix()
  private val placed = FloatArray(9)

  /** On whole pixels wherever the views around it leave it: a layer between two of them
   * comes out a pixel bigger than it was drawn, and stretching it takes the graphics card
   * at every frame, where the screen puts the rest together by itself. */
  @androidx.annotation.RequiresApi(Build.VERSION_CODES.Q)
  private fun snap(layer: View) {
    place.reset()
    transformMatrixToGlobal(place)
    place.getValues(placed)
    val x = placed[Matrix.MTRANS_X]
    val y = placed[Matrix.MTRANS_Y]
    layer.translationX = Math.round(x) - x
    layer.translationY = Math.round(y) - y
  }

  /** A layer isn't in the window, so it doesn't fade with the views around it by itself:
   * the lyrics' is told how much they do, on the frame they do. */
  private val following = ViewTreeObserver.OnPreDrawListener {
    val layer = getChildAt(0)
    if (kind == LYRICS && layer is SurfaceView && Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
      snap(layer)
      var shown = 1f
      var v: View? = this
      while (v != null) {
        shown *= v.alpha
        v = v.parent as? View
      }
      // None till the layer's surface is made.
      val control: SurfaceControl? = layer.surfaceControl
      if (shown != opacity && control?.isValid == true) {
        opacity = shown
        layer.applyTransactionToFrame(SurfaceControl.Transaction().setAlpha(control, shown))
      }
    }
    true
  }

  /** The window shows everywhere: a layer in it has Android cut the parts nothing draws on
   * out of the window, as laid out, and what moves over one later (the cover, on its way up
   * to the status bar) would be cut too. */
  override fun gatherTransparentRegion(region: Region?): Boolean {
    region?.setEmpty()
    return false
  }

  override fun onAttachedToWindow() {
    super.onAttachedToWindow()
    opacity = -1f
    viewTreeObserver.addOnPreDrawListener(following)
  }

  override fun onDetachedFromWindow() {
    viewTreeObserver.removeOnPreDrawListener(following)
    super.onDetachedFromWindow()
  }

  var light = false
    set(value) {
      field = value
      if (handle != 0L) CoreNative.stageSetLight(handle, value)
    }

  /** Now playing's background as two colours, the top's and the bottom's. */
  var tint: IntArray? = null
    set(value) {
      field = value
      tell()
    }

  private fun tell() {
    val (top, bottom) = tint?.takeIf { it.size == 2 } ?: return
    if (handle != 0L) CoreNative.stageSetTint(handle, top, bottom)
  }

  private fun attach(s: Surface, width: Int, height: Int) {
    handle = CoreNative.stageAttach(s, kind, width, height, resources.displayMetrics.density, light)
    tell()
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

  override fun surfaceCreated(holder: SurfaceHolder) {
    opacity = -1f
    invalidate()
  }

  override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {
    if (handle == 0L) attach(holder.surface, width, height) else CoreNative.stageResize(handle, width, height)
  }

  // Back once the core has stopped drawing on it.
  override fun surfaceDestroyed(holder: SurfaceHolder) = detach()

  override fun surfaceRedrawNeeded(holder: SurfaceHolder) {}

  // The window opens over the layer once this is done: not before there's a frame on it,
  // or it'd show black.
  override fun surfaceRedrawNeededAsync(holder: SurfaceHolder, drawingFinished: Runnable) {
    var left = LONGEST_WAIT
    fun look() {
      if (handle == 0L || CoreNative.stageDrawn(handle) || left-- == 0) drawingFinished.run()
      else Choreographer.getInstance().postFrameCallback { look() }
    }
    look()
  }

  override fun onSurfaceTextureAvailable(st: SurfaceTexture, width: Int, height: Int) {
    val s = Surface(st)
    surface = s
    attach(s, width, height)
  }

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
    const val NOW_PLAYING = 1
    const val LYRICS = 2
    /** The screen's refreshes a layer's first frame is waited for, at most. */
    const val LONGEST_WAIT = 90
  }
}
