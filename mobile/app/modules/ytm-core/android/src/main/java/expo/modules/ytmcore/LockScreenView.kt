package expo.modules.ytmcore

import android.animation.ValueAnimator
import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.BitmapShader
import android.graphics.Canvas
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Path
import android.graphics.Rect
import android.graphics.RectF
import android.graphics.Shader
import android.graphics.Typeface
import android.os.Build
import android.os.SystemClock
import android.text.TextPaint
import android.text.TextUtils
import android.text.format.DateFormat
import android.util.Log
import android.view.MotionEvent
import android.view.VelocityTracker
import android.view.View
import android.view.ViewConfiguration
import android.view.WindowInsets
import org.json.JSONObject
import uniffi.ytm_mobile.MediaCommand
import uniffi.ytm_mobile.MediaState
import uniffi.ytm_mobile.mediaCommand
import java.net.URL
import java.util.Calendar
import java.util.Locale
import java.util.concurrent.Executors

/**
 * "Reloj-portada": the time in two huge lines filled with the song's cover, the date,
 * the song, a blade of a progress line, the controls, and "swipe up to unlock". Drawn
 * on a 900-wide design scaled to the screen: the clock from the top, the rest from the
 * bottom, so a taller or shorter phone only changes the gap between them.
 */
class LockScreenView(context: Context, private val onUnlock: () -> Unit) : View(context) {
  private val ink = 0xFF0A0A0B.toInt()
  private val paper = 0xFFF4F1EA.toInt()

  private fun font(path: String): Typeface =
    try {
      Typeface.createFromAsset(context.assets, path)
    } catch (e: RuntimeException) {
      Log.w(TAG, "no $path: $e")
      Typeface.DEFAULT_BOLD
    }

  private val dela = font("fonts/lock/DelaGothicOne.ttf")
  private val zen = font("fonts/lock/ZenKakuGothicNew-Regular.ttf")
  private val zenBold = font("fonts/lock/ZenKakuGothicNew-Bold.ttf")
  // The app's own icon fonts, which expo-font puts in the app's assets.
  private val symbols = font("fonts/OniiSymbols-Solid.ttf")
  private val icons = font("fonts/OniiIcons.ttf")

  private val text = TextPaint(Paint.ANTI_ALIAS_FLAG or Paint.SUBPIXEL_TEXT_FLAG)
  private val digits = TextPaint(Paint.ANTI_ALIAS_FLAG)
  private val outline = TextPaint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE }
  private val fill = Paint(Paint.ANTI_ALIAS_FLAG)
  private val picture = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)
  private val bounds = Rect()
  private val unlockHint = uniffi.ytm_mobile.tr("lock-screen-unlock")

  private var state: MediaState? = null
  /** When `state` came, which its position counts on from while playing. */
  private var stateAt = 0L
  private var cover: Bitmap? = null
  private var coverOf: String? = null
  private var shader: BitmapShader? = null
  /** The song heard, as the core's Like takes it, and whether it's liked; none signed out. */
  private var heard: JSONObject? = null
  private var liked = false

  private val work = Executors.newSingleThreadExecutor()

  // The controls' places, for taps, as last drawn.
  private val hits = mutableMapOf<String, RectF>()

  /** `at`: when `s` came, as `SystemClock.elapsedRealtime`; one kept from earlier counts on from then. */
  fun media(s: MediaState, at: Long = SystemClock.elapsedRealtime()) {
    state = s
    stateAt = at
    if (s.art != coverOf) loadCover(s.art)
    readRating()
    invalidate()
  }

  private fun loadCover(uri: String?) {
    coverOf = uri
    if (uri == null) {
      cover = null
      shader = null
      return
    }
    background {
      val bitmap = try {
        // Our own file of it (play/media_cover.rs), or the URL until there is one.
        val bytes = if (uri.startsWith("file://")) java.io.File(android.net.Uri.parse(uri).path.orEmpty()).readBytes() else URL(uri).openStream().use { it.readBytes() }
        BitmapFactory.decodeByteArray(bytes, 0, bytes.size)
      } catch (e: Exception) {
        Log.w(TAG, "cover: $e")
        null
      }
      post {
        if (coverOf != uri) return@post
        cover = bitmap
        shader = bitmap?.let { BitmapShader(it, Shader.TileMode.CLAMP, Shader.TileMode.CLAMP) }
        invalidate()
      }
    }
  }

  /** Off the main thread: the core's locks and the disk. Nothing once the page is gone. */
  private fun background(block: () -> Unit) {
    if (!work.isShutdown) work.execute(block)
  }

  private fun readRating() {
    background {
      val got = try {
        JSONObject(uniffi.ytm_mobile.heardRating())
      } catch (e: Exception) {
        null
      }
      post {
        heard = got?.takeIf { it.optBoolean("signedIn") }?.optJSONObject("heard")
        liked = heard?.optBoolean("liked") == true
        invalidate()
      }
    }
  }

  private fun like() {
    val track = heard?.optJSONObject("track") ?: return
    liked = !liked
    invalidate()
    val act = JSONObject().put("type", "Like").put("track", track).put("like", liked).toString()
    background {
      try {
        uniffi.ytm_mobile.contentAct(act)
      } catch (e: Exception) {
        Log.w(TAG, "like: $e")
      }
    }
    postDelayed(::readRating, 700)
  }

  // ---- Drawing ----

  private var s = 1f

  /** The system bars' room, top and bottom, hidden or not (the activity hides the navigation bar). */
  private fun insets(): Pair<Float, Float> {
    val i = rootWindowInsets ?: return 0f to 0f
    return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
      val bars = i.getInsetsIgnoringVisibility(WindowInsets.Type.systemBars())
      bars.top.toFloat() to bars.bottom.toFloat()
    } else {
      @Suppress("DEPRECATION")
      i.stableInsetTop.toFloat() to i.stableInsetBottom.toFloat()
    }
  }

  override fun onDraw(c: Canvas) {
    val w = width.toFloat()
    val h = height.toFloat()
    s = w / 900f
    c.drawColor(ink)
    c.save()
    c.translate(0f, lift)
    val (top, bottom) = insets()
    // The design's bottom, 2000 tall, sits on the screen's.
    val base = h - bottom + 24 * s
    val y = { design: Float -> base - (2000 - design) * s }
    val dateTop = y(1050f)
    drawClock(c, maxOf(top + 30 * s, 150 * s), dateTop - 50 * s)
    drawDate(c, dateTop)
    val st = state
    if (st != null) {
      drawSong(c, st, y(1190f))
      drawBlade(c, st, y(1440f))
      drawControls(c, st, y(1665f))
    }
    drawHint(c, base - 52 * s)
    c.restore()
    if (st?.playing == true) postInvalidateDelayed(500)
  }

  /** The hours over the minutes, as big as fit between `top` and `bottom`. */
  private fun drawClock(c: Canvas, top: Float, bottom: Float) {
    val now = Calendar.getInstance()
    val hours = if (DateFormat.is24HourFormat(context)) now.get(Calendar.HOUR_OF_DAY) else (now.get(Calendar.HOUR).takeIf { it != 0 } ?: 12)
    val lines = listOf(String.format(Locale.ROOT, "%02d", hours), String.format(Locale.ROOT, "%02d", now.get(Calendar.MINUTE)))
    digits.typeface = dela
    digits.letterSpacing = -0.03f
    digits.textSize = 470 * s
    // Every pair of digits as tall as "00", whatever they are.
    digits.getTextBounds("00", 0, 2, bounds)
    val gap = 34 * s
    val wide = lines.maxOf { digits.measureText(it) }
    val fit = minOf(1f, (width - 60 * s) / wide, (bottom - top - gap) / (2f * bounds.height()))
    digits.textSize *= fit
    digits.getTextBounds("00", 0, 2, bounds)
    val lineH = bounds.height().toFloat()
    val left = 34 * s
    val block = RectF(left, top, left + lines.maxOf { digits.measureText(it) }, top + 2 * lineH + gap)
    val sh = shader
    val pic = cover
    if (sh != null && pic != null) {
      // The cover over the whole block, cropped to it.
      val scale = maxOf(block.width() / pic.width, block.height() / pic.height)
      val m = Matrix()
      m.setScale(scale, scale)
      m.postTranslate(block.centerX() - pic.width * scale / 2, block.centerY() - pic.height * scale / 2)
      sh.setLocalMatrix(m)
      digits.shader = sh
    } else {
      digits.shader = null
      digits.color = paper
    }
    // A thin edge, so a dark cover's digits still stand off the ink.
    outline.set(digits)
    outline.shader = null
    outline.style = Paint.Style.STROKE
    outline.strokeWidth = 2.5f * s
    outline.color = paper
    outline.alpha = 46
    lines.forEachIndexed { i, line ->
      val baseline = top + (i + 1) * lineH + i * gap - bounds.bottom
      c.drawText(line, left - bounds.left, baseline, digits)
      c.drawText(line, left - bounds.left, baseline, outline)
    }
  }

  private fun drawDate(c: Canvas, top: Float) {
    val locale = Locale.getDefault()
    val pattern = DateFormat.getBestDateTimePattern(locale, "EEEdMMM")
    val date = DateFormat.format(pattern, Calendar.getInstance()).toString().replace(".", "").replace(",", "").uppercase(locale)
    text.pen(zenBold, 32f, paper, 0.7f)
    text.letterSpacing = 0.32f
    c.drawText(date, 62 * s, top + 32 * s, text)
  }

  private fun TextPaint.pen(face: Typeface, size: Float, color: Int, opacity: Float) {
    shader = null
    typeface = face
    textSize = size * s
    letterSpacing = 0f
    this.color = color
    alpha = (opacity * 255).toInt()
  }

  private fun drawSong(c: Canvas, st: MediaState, top: Float) {
    val thumb = RectF(60 * s, top, 210 * s, top + 150 * s)
    val pic = cover
    if (pic != null) {
      val side = minOf(pic.width, pic.height)
      val src = Rect((pic.width - side) / 2, (pic.height - side) / 2, (pic.width + side) / 2, (pic.height + side) / 2)
      c.drawBitmap(pic, src, thumb, picture)
    } else {
      fill.color = 0xFF1E1E21.toInt()
      c.drawRect(thumb, fill)
    }
    val x = thumb.right + 34 * s
    val room = width - x - 60 * s
    text.pen(dela, 58f, paper, 1f)
    c.drawText(TextUtils.ellipsize(st.title, text, room, TextUtils.TruncateAt.END).toString(), x, top + 70 * s, text)
    text.pen(zen, 32f, paper, 0.7f)
    c.drawText(TextUtils.ellipsize(st.artist, text, room, TextUtils.TruncateAt.END).toString(), x, top + 122 * s, text)
  }

  private fun position(st: MediaState): Long {
    val moving = st.playing && !st.loading
    val at = st.positionMs.toLong() + if (moving) SystemClock.elapsedRealtime() - stateAt else 0
    val length = st.durationMs?.toLong() ?: return at
    return at.coerceIn(0, length)
  }

  private fun drawBlade(c: Canvas, st: MediaState, top: Float) {
    val left = 60 * s
    val right = width - 60 * s
    fill.color = paper
    fill.alpha = 64
    c.drawRect(left, top, right, top + 4 * s, fill)
    val length = st.durationMs?.toLong()
    val at = position(st)
    if (length != null && length > 0) {
      // Filled to where it plays, its end cut at a slant like a blade's.
      val end = left + (right - left) * at / length
      val cut = 12 * s
      fill.alpha = 255
      val blade = Path().apply {
        moveTo(left, top - 4 * s); lineTo(maxOf(left, end), top - 4 * s); lineTo(maxOf(left, end - cut), top + 8 * s); lineTo(left, top + 8 * s); close()
      }
      c.drawPath(blade, fill)
    }
    hits["seek"] = RectF(left, top - 40 * s, right, top + 40 * s)
    text.pen(zen, 26f, paper, 0.6f)
    c.drawText(clock(at), left, top + 52 * s, text)
    length?.let {
      val total = clock(it)
      c.drawText(total, right - text.measureText(total), top + 52 * s, text)
    }
  }

  private fun clock(ms: Long): String {
    val secs = ms / 1000
    return if (secs >= 3600) String.format(Locale.ROOT, "%d:%02d:%02d", secs / 3600, secs / 60 % 60, secs % 60) else String.format(Locale.ROOT, "%d:%02d", secs / 60, secs % 60)
  }

  /** Like, Back, Play or Pause, Next, Shuffle, around a centre line at `cy`. */
  private fun drawControls(c: Canvas, st: MediaState, cy: Float) {
    val mid = width / 2f
    glyph(c, "main", symbols, if (st.playing) "" else "", 150f, mid, cy, 1f)
    glyph(c, "prev", symbols, "", 96f, mid - 215 * s, cy, 1f)
    glyph(c, "next", symbols, "", 96f, mid + 215 * s, cy, 1f)
    glyph(c, "shuffle", symbols, "", 64f, mid + 387 * s, cy, if (st.shuffle) 1f else 0.42f)
    if (heard != null) {
      glyph(c, "like", icons, if (liked) "" else "", 64f, mid - 387 * s, cy, if (liked) 1f else 0.8f)
    } else {
      hits.remove("like")
    }
  }

  /** A glyph with its ink centred on (cx, cy). */
  private fun glyph(c: Canvas, name: String, face: Typeface, g: String, size: Float, cx: Float, cy: Float, opacity: Float) {
    text.pen(face, size, paper, opacity)
    text.getTextBounds(g, 0, g.length, bounds)
    c.drawText(g, cx - bounds.exactCenterX(), cy - bounds.exactCenterY(), text)
    val reach = maxOf(size * s * 0.75f, 64 * s)
    hits[name] = RectF(cx - reach, cy - reach, cx + reach, cy + reach)
  }

  private fun drawHint(c: Canvas, baseline: Float) {
    text.pen(zen, 28f, paper, 0.6f)
    text.letterSpacing = 0.04f
    c.drawText(unlockHint, (width - text.measureText(unlockHint)) / 2, baseline, text)
    // A short slanted bar over it.
    fill.color = paper
    fill.alpha = 178
    val mid = width / 2f
    val y = baseline - 28 * s - 28 * s
    val bar = Path().apply {
      moveTo(mid - 60 * s + 6 * s, y); lineTo(mid + 60 * s, y); lineTo(mid + 60 * s - 6 * s, y + 6 * s); lineTo(mid - 60 * s, y + 6 * s); close()
    }
    c.drawPath(bar, fill)
  }

  // ---- Touch: a tap on a control, a swipe up to unlock ----

  /** How far the page has followed the finger up (negative). */
  private var lift = 0f
  private var downX = 0f
  private var downY = 0f
  private var dragging = false
  private var velocity: VelocityTracker? = null
  private val slop = ViewConfiguration.get(context).scaledTouchSlop
  private var settling: ValueAnimator? = null

  override fun onTouchEvent(e: MotionEvent): Boolean {
    when (e.actionMasked) {
      MotionEvent.ACTION_DOWN -> {
        settling?.cancel()
        downX = e.x
        downY = e.y
        dragging = false
        velocity = VelocityTracker.obtain().also { it.addMovement(e) }
      }
      MotionEvent.ACTION_MOVE -> {
        velocity?.addMovement(e)
        val dy = e.y - downY
        if (!dragging && dy < -slop) dragging = true
        if (dragging) {
          lift = minOf(0f, dy)
          alpha = (1f + lift / height * 1.6f).coerceAtLeast(0f)
          invalidate()
        }
      }
      MotionEvent.ACTION_UP -> {
        velocity?.addMovement(e)
        velocity?.computeCurrentVelocity(1000)
        val vy = velocity?.yVelocity ?: 0f
        velocity?.recycle()
        velocity = null
        if (dragging) {
          if (lift < -height * 0.18f || vy < -2500) onUnlock() else settle()
        } else {
          tap(e.x, e.y)
        }
        dragging = false
      }
      MotionEvent.ACTION_CANCEL -> {
        velocity?.recycle()
        velocity = null
        if (dragging) settle()
        dragging = false
      }
    }
    return true
  }

  /** Back where it was: the unlock was called off, or the swipe was too short. */
  fun settle() {
    settling?.cancel()
    settling = ValueAnimator.ofFloat(lift, 0f).apply {
      duration = 220
      addUpdateListener {
        lift = it.animatedValue as Float
        alpha = (1f + lift / height * 1.6f).coerceAtLeast(0f)
        invalidate()
      }
      start()
    }
  }

  private fun tap(x: Float, y: Float) {
    val st = state ?: return
    val hit = hits.entries.firstOrNull { it.value.contains(x, y - lift) }?.key ?: return
    performHapticFeedback(android.view.HapticFeedbackConstants.CONTEXT_CLICK)
    when (hit) {
      "main" -> mediaCommand(if (st.playing) MediaCommand.Pause else MediaCommand.Play)
      "prev" -> mediaCommand(MediaCommand.Previous)
      "next" -> mediaCommand(MediaCommand.Next)
      "shuffle" -> mediaCommand(MediaCommand.SetShuffle(!st.shuffle))
      "like" -> like()
      "seek" -> {
        val length = st.durationMs?.toLong() ?: return
        val r = hits["seek"] ?: return
        val f = ((x - r.left) / r.width()).coerceIn(0f, 1f)
        mediaCommand(MediaCommand.SeekTo((length * f).toLong().toULong()))
      }
    }
  }

  override fun onDetachedFromWindow() {
    super.onDetachedFromWindow()
    work.shutdown()
  }

  private companion object {
    const val TAG = "ytm-lock"
  }
}
