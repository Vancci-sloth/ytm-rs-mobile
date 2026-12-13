package expo.modules.ytmcore

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BlurMaskFilter
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.Path
import android.graphics.Rect
import android.graphics.RectF
import android.graphics.Shader
import android.net.Uri
import androidx.media3.common.util.BitmapLoader
import androidx.media3.datasource.DataSourceBitmapLoader
import com.google.common.util.concurrent.Futures
import com.google.common.util.concurrent.ListenableFuture
import com.google.common.util.concurrent.MoreExecutors

/**
 * The picture Android's own media player shows behind its controls on the lock screen
 * and in the notification shade ("Tajo"): the song's cover cut through by a katana
 * stroke, its two halves a little apart, the cut's edge lit, on the brand's ink, which
 * covers the left where Android writes the title. Android crops it to its player, about
 * 2.2 : 1 on a phone; from Android 13, where the player is that shape.
 */
object TajoArt {
  private const val W = 1000
  private const val H = 446
  private const val INK = 0xFF0A0A0B.toInt()
  private const val PAPER = 0xFFF4F1EA.toInt()

  fun compose(cover: Bitmap): Bitmap {
    val out = Bitmap.createBitmap(W, H, Bitmap.Config.ARGB_8888)
    val c = Canvas(out)
    val w = W.toFloat()
    val h = H.toFloat()
    c.drawColor(INK)
    // The cover as a square taller than the player, its middle right of centre.
    val side = h * 1.78f
    val left = w * 0.276f
    val top = -h * 0.393f
    val src = square(cover)
    val dst = RectF(left, top, left + side, top + side)
    val picture = Paint(Paint.FILTER_BITMAP_FLAG or Paint.ANTI_ALIAS_FLAG)
    // The cut, from the top edge down and to the left.
    val x0 = w * 0.70f
    val x1 = w * 0.528f
    val before = Path().apply {
      moveTo(0f, 0f); lineTo(x0, 0f); lineTo(x1, h); lineTo(0f, h); close()
    }
    // The half past the cut slides up along it: its shape goes on below the picture, so
    // that slid up it still reaches the bottom.
    val slideX = w * 0.0257f
    val slideY = h * 0.042f
    val below = h + slideY * 2
    val after = Path().apply {
      moveTo(x0, 0f); lineTo(w, 0f); lineTo(w, below); lineTo(x0 + (x1 - x0) * below / h, below); close()
    }
    c.save()
    c.clipPath(before)
    c.drawBitmap(cover, src, dst, picture)
    c.restore()
    c.save()
    c.translate(slideX, -slideY)
    c.clipPath(after)
    c.drawBitmap(cover, src, dst, picture)
    c.restore()
    // Ink where the title and artist go, fading into the cover.
    c.drawRect(0f, 0f, left, h, Paint().apply { color = INK })
    c.drawRect(left, 0f, w * 0.514f, h, Paint().apply { shader = LinearGradient(left, 0f, w * 0.514f, 0f, INK, Color.TRANSPARENT, Shader.TileMode.CLAMP) })
    // The cut's edge, lit, past both edges of the picture: bright, as Android dims the
    // picture under its controls.
    val dx = (x1 - x0) * 0.05f
    val dy = h * 0.05f
    val (sx, sy, ex, ey) = floatArrayOf(x0 - dx, -dy, x1 + dx, h + dy)
    val halo = Paint(Paint.ANTI_ALIAS_FLAG).apply {
      color = PAPER; alpha = 90; strokeWidth = h * 0.06f; strokeCap = Paint.Cap.ROUND
      maskFilter = BlurMaskFilter(h * 0.07f, BlurMaskFilter.Blur.NORMAL)
    }
    val glow = Paint(Paint.ANTI_ALIAS_FLAG).apply {
      color = PAPER; alpha = 200; strokeWidth = h * 0.022f; strokeCap = Paint.Cap.ROUND
      maskFilter = BlurMaskFilter(h * 0.025f, BlurMaskFilter.Blur.NORMAL)
    }
    c.drawLine(sx, sy, ex, ey, halo)
    c.drawLine(sx, sy, ex, ey, glow)
    c.drawLine(sx, sy, ex, ey, Paint(Paint.ANTI_ALIAS_FLAG).apply { color = PAPER; strokeWidth = h * 0.011f })
    return out
  }

  /** The middle square of `b`: a music video's picture is wide. */
  private fun square(b: Bitmap): Rect {
    val s = minOf(b.width, b.height)
    val x = (b.width - s) / 2
    val y = (b.height - s) / 2
    return Rect(x, y, x + s, y + s)
  }
}

/** Media3's own loader, its covers drawn as `TajoArt`. */
class TajoBitmapLoader(context: Context) : BitmapLoader {
  private val inner = DataSourceBitmapLoader.Builder(context).build()

  override fun supportsMimeType(mimeType: String): Boolean = inner.supportsMimeType(mimeType)

  override fun decodeBitmap(data: ByteArray): ListenableFuture<Bitmap> =
    Futures.transform(inner.decodeBitmap(data), { TajoArt.compose(it!!) }, MoreExecutors.directExecutor())

  override fun loadBitmap(uri: Uri): ListenableFuture<Bitmap> =
    Futures.transform(inner.loadBitmap(uri), { TajoArt.compose(it!!) }, MoreExecutors.directExecutor())
}
