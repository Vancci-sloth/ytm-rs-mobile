package expo.modules.ytmcore

import android.animation.ValueAnimator
import android.view.MotionEvent
import android.view.VelocityTracker
import android.view.View
import android.view.animation.DecelerateInterpolator
import android.widget.HorizontalScrollView
import java.util.WeakHashMap
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.roundToInt

/**
 * A sideways shelf that goes an item a swipe, as YouTube Music's columns of songs: let go
 * of, it rides to the next item the way the finger was going (or the nearest, let go of
 * still), starting at the finger's speed and slowing all the way there. React Native's own
 * snap runs to the place at full speed and stops dead, and a snap told from JavaScript
 * comes late when that is busy. A finger on it again stops the ride.
 */
internal object ShelfSnap {
  /** Below this (points a second) a finger let go rather than flicked. */
  private const val FLICK = 200f

  /** How steeply the ride slows: as 1 - (1 - t)^(2 SLOWING), which starts at 2 SLOWING
   * times its mean speed. */
  private const val SLOWING = 1.75f

  private class Shelf(var id: Int, var step: Float, var count: Int) {
    /** The finger's movement, while one is on the shelf. */
    var tracker: VelocityTracker? = null

    var ride: ValueAnimator? = null

    /** The item the ride goes to, and the one a finger stopped it short of (or -1). */
    var target = -1
    var caught = -1
  }

  private val shelves = WeakHashMap<View, Shelf>()

  /** `view` (a sideways ScrollView) holds `count` items `step` points apart; none: it
   * coasts as any list again. */
  fun set(view: View, step: Double, count: Int) {
    val scroll = view as? HorizontalScrollView ?: return
    if (step <= 0 || count <= 0) return forget(scroll)
    val px = (step * scroll.resources.displayMetrics.density).toFloat()
    shelves[scroll]?.let {
      it.id = scroll.id
      it.step = px
      it.count = count
      return
    }
    val shelf = Shelf(scroll.id, px, count)
    shelves[scroll] = shelf
    scroll.setOnTouchListener { _, event ->
      touch(scroll, shelf, event)
      false
    }
  }

  private fun forget(scroll: HorizontalScrollView) {
    val shelf = shelves.remove(scroll) ?: return
    shelf.ride?.cancel()
    shelf.tracker?.recycle()
    shelf.tracker = null
    scroll.setOnTouchListener(null)
  }

  /** What the shelf is told of a finger: all of it once the shelf is the one dragged. */
  private fun touch(scroll: HorizontalScrollView, shelf: Shelf, event: MotionEvent) {
    // React Native hands a view no longer shown to another list.
    if (scroll.id != shelf.id) return forget(scroll)
    val up = event.actionMasked == MotionEvent.ACTION_UP
    val tracker = shelf.tracker ?: VelocityTracker.obtain().also {
      shelf.tracker = it
      shelf.caught = if (shelf.ride != null) shelf.target else -1
      shelf.ride?.cancel()
    }
    tracker.addMovement(event)
    if (!up && event.actionMasked != MotionEvent.ACTION_CANCEL) return
    tracker.computeCurrentVelocity(1000)
    // The way the content goes: against the finger.
    val velocity = if (up) -tracker.xVelocity else 0f
    tracker.recycle()
    shelf.tracker = null
    // After the view has heard of the finger leaving, and begun to coast.
    scroll.post { settle(scroll, shelf, velocity) }
  }

  private fun settle(scroll: HorizontalScrollView, shelf: Shelf, velocity: Float) {
    if (scroll.id != shelf.id || shelves[scroll] !== shelf || shelf.tracker != null) return
    val density = scroll.resources.displayMetrics.density
    val max = maxOf(0, (scroll.getChildAt(0)?.width ?: 0) - scroll.width)
    val from = scroll.scrollX
    val at = from / shelf.step
    val caught = shelf.caught
    val item = when {
      velocity > FLICK * density -> maxOf(floor(at + 0.02f).toInt(), caught) + 1
      velocity < -FLICK * density -> minOf(ceil(at - 0.02f).toInt(), if (caught < 0) Int.MAX_VALUE else caught) - 1
      else -> at.roundToInt()
    }.coerceIn(0, shelf.count - 1)
    val to = (item * shelf.step).roundToInt().coerceIn(0, max)
    // The coasting it began as the finger left: React Native's view has the way to stop it
    // (kept by name in proguard-rules.pro). Without that it's left to coast, which would
    // only fight the ride.
    if (runCatching { scroll.javaClass.getMethod("abortAnimation").invoke(scroll) }.isFailure) return
    val distance = to - from
    if (distance == 0) return
    // The time that makes the ride's first speed the finger's, within what reads as one
    // movement.
    val speed = abs(velocity) / 1000f
    val toward = velocity * distance > 0 && speed > 0.1f
    val ms = (if (toward) 2 * SLOWING * abs(distance) / speed else 360f).coerceIn(260f, 520f)
    val ride = ValueAnimator.ofFloat(0f, 1f)
    ride.duration = ms.toLong()
    ride.interpolator = DecelerateInterpolator(SLOWING)
    ride.addUpdateListener {
      if (shelf.ride === ride) scroll.scrollTo(from + (distance * it.animatedFraction).roundToInt(), scroll.scrollY)
    }
    ride.addListener(object : android.animation.AnimatorListenerAdapter() {
      override fun onAnimationEnd(animation: android.animation.Animator) {
        if (shelf.ride === ride) shelf.ride = null
      }
    })
    shelf.ride = ride
    shelf.target = item
    ride.start()
  }
}
