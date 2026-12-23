package expo.modules.ytmcore

import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Rect
import android.graphics.Typeface
import android.os.SystemClock
import android.util.TypedValue
import android.view.View
import com.facebook.react.common.assets.ReactFontManager
import expo.modules.kotlin.AppContext
import expo.modules.kotlin.views.ExpoView
import kotlin.math.PI
import kotlin.math.max
import kotlin.math.roundToInt
import kotlin.math.sin

// What moves on the pages while a song plays, drawn by the app's window alone: a step of
// theirs draws a few pixels again, where one of the JavaScript's lays the page out anew.

/** A view that looks after itself every so often while it's on show. */
abstract class SteppingView(context: Context, appContext: AppContext) : ExpoView(context, appContext) {
  protected val paint = Paint(Paint.ANTI_ALIAS_FLAG)
  private var showing = false
  private val step = Runnable { look() }

  init {
    setWillNotDraw(false)
  }

  var color = 0
    set(value) {
      field = value
      paint.color = value
      invalidate()
    }

  /** Sees how things are now, and answers how long till the next look; null: till told. */
  protected abstract fun see(): Long?

  fun look() {
    removeCallbacks(step)
    if (!showing) return
    see()?.let { postDelayed(step, it) }
  }

  override fun onVisibilityAggregated(isVisible: Boolean) {
    super.onVisibilityAggregated(isVisible)
    showing = isVisible
    look()
  }

  override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
    super.onSizeChanged(w, h, oldw, oldh)
    look()
  }

  override fun onDetachedFromWindow() {
    super.onDetachedFromWindow()
    showing = false
    removeCallbacks(step)
  }
}

/** One that shows where the song is. */
abstract class SongView(context: Context, appContext: AppContext) : SteppingView(context, appContext), CoreHost.PlayerWatcher {
  /** The song moves, and this with it. */
  var follows = false
    set(value) {
      field = value
      look()
    }

  // Paused, another song or another place in it: the player says so.
  override fun onPlayer() {
    post { look() }
  }

  override fun onAttachedToWindow() {
    super.onAttachedToWindow()
    CoreHost.watch(this)
  }

  override fun onDetachedFromWindow() {
    super.onDetachedFromWindow()
    CoreHost.unwatch(this)
  }
}

/** How much of the song has played, from the left: the progress lines' lit part. */
class SongLineView(context: Context, appContext: AppContext) : SongView(context, appContext) {
  /** How far to show it instead of where the song is (a finger has it), 0 to 1; or less than 0. */
  var part = -1f
    set(value) {
      field = value
      look()
    }

  /** Where the lit part ends, in pixels. */
  private var end = 0

  override fun see(): Long? {
    if (width == 0) return null
    val place = if (part < 0) CoreNative.songPlace() else 0L
    val pos = (place ushr 32).toFloat()
    val total = (place and 0xffffffffL).toFloat()
    val lit = if (part >= 0) part else if (total > 0) pos / total else 0f
    val to = (lit.coerceIn(0f, 1f) * width).roundToInt()
    if (to != end) {
      end = to
      invalidate()
    }
    if (!follows || part >= 0) return null
    // As often as it gains two pixels, less than the eye sees it move by.
    return (total * 2 / width).toLong().coerceIn(33, 500)
  }

  override fun onDraw(canvas: Canvas) = canvas.drawRect(0f, 0f, end.toFloat(), height.toFloat(), paint)
}

/** The time under a progress line's start, how far the song is, or its end: how long it is,
 * or what's left of it. As the app writes them (ui/time.ts). */
class SongTimeView(context: Context, appContext: AppContext) : SongView(context, appContext) {
  /** The one at the line's end, against the right. */
  var atEnd = false
    set(value) {
      field = value
      paint.textAlign = if (value) Paint.Align.RIGHT else Paint.Align.LEFT
      look()
    }

  /** The end says what's left. */
  var left = false
    set(value) {
      field = value
      look()
    }

  /** The seconds to show instead of where the song is (it's been sent there); or less than 0. */
  var held = -1f
    set(value) {
      field = value
      look()
    }

  private var text = ""

  /** The interface's face, and its size in the text's own points; no `family` is the phone's own. */
  var family: String? = null
  var weight = 400
  var size = 12f

  fun dress() {
    val family = family
    paint.typeface = if (family == null) Typeface.create(Typeface.DEFAULT, weight, false)
    else ReactFontManager.getInstance().getTypeface(family, Typeface.NORMAL, context.assets)
    paint.textSize = TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, size, resources.displayMetrics)
    invalidate()
  }

  override fun see(): Long? {
    val place = CoreNative.songPlace()
    val total = place and 0xffffffffL
    val pos = if (held >= 0) (held * 1000).toLong() else place ushr 32
    // The length in whole seconds as the song's row has it, rounded; the place, cut.
    val whole = (total + 500) / 1000
    val now = when {
      !atEnd -> written(pos / 1000)
      left && total > 0 -> "-" + written(if (pos >= total) 0 else max(0L, whole - pos / 1000))
      else -> written(whole)
    }
    if (now != text) {
      text = now
      contentDescription = now
      invalidate()
    }
    if (!follows || held >= 0) return null
    // As its next second comes; looked for sooner, as a song can play faster.
    return (1000 - pos % 1000).coerceIn(16, 250)
  }

  private fun written(secs: Long) = "${secs / 60}:${(secs % 60).toString().padStart(2, '0')}"

  override fun onDraw(canvas: Canvas) {
    // In the middle, as the app's own lines of text are.
    val base = (height - paint.descent() - paint.ascent()) / 2
    canvas.drawText(text, if (atEnd) width.toFloat() else 0f, base, paint)
  }
}

/** The bars of a song playing (`widgets::equalizer`): two slow waves each, resting when paused. */
class SoundBarsView(context: Context, appContext: AppContext) : SteppingView(context, appContext) {
  var playing = false
    set(value) {
      field = value
      invalidate()
      look()
    }

  private val seen = Rect()

  override fun see(): Long? {
    if (!playing) return null
    // Scrolled out of sight, they wait.
    if (!getLocalVisibleRect(seen)) return 300
    invalidate()
    return FRAME
  }

  override fun onDraw(canvas: Canvas) {
    val side = height.toFloat()
    val bar = max(side * 0.22f, 2 * resources.displayMetrics.density)
    val gap = bar * 0.75f
    val time = SystemClock.uptimeMillis() % LOOP / 1000.0
    var x = (width - 3 * bar - 2 * gap) / 2
    for (i in 0..2) {
      val (a, b, off) = WAVES[i]
      val wave = 0.5 + 0.3 * sin(time * a + off) + 0.2 * sin(time * b + off * 1.7)
      val tall = if (playing) 0.3 + 0.7 * wave.coerceIn(0.0, 1.0) else REST[i]
      canvas.drawRoundRect(x, side - max((side * tall).toFloat(), bar), x + bar, side, bar / 2, bar / 2, paint)
      x += bar + gap
    }
  }

  private companion object {
    /** Between frames: each draws the whole window again, and the waves are slow enough that
     * a step moves a bar two pixels at most. */
    const val FRAME = 50L
    /** Each bar's two waves: their speeds (radians a second) and where it starts. */
    val WAVES = arrayOf(Triple(4.1, 2.3, 0.0), Triple(3.3, 5.2, 1.9), Triple(4.7, 2.9, 3.7))
    val REST = arrayOf(0.35, 0.6, 0.45)
    /** Every speed is so many tenths, so the waves come round again after this long, in ms. */
    val LOOP = (20 * PI * 1000).toLong()
  }
}
