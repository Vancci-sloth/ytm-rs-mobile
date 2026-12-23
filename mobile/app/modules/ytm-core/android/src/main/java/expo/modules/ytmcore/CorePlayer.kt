package expo.modules.ytmcore

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.net.Uri
import android.net.wifi.WifiManager
import android.os.Looper
import android.os.PowerManager
import androidx.core.content.ContextCompat
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.Player
import androidx.media3.common.SimpleBasePlayer
import com.google.common.util.concurrent.Futures
import com.google.common.util.concurrent.ListenableFuture
import uniffi.ytm_mobile.MediaCommand
import uniffi.ytm_mobile.MediaState
import uniffi.ytm_mobile.mediaCommand

/**
 * The Rust player, as Android's media session sees it. It shows what the core says
 * (`MediaState`), and hands what the notification, the lock screen, headphones or a car
 * ask for back to the core, which decides as the desktop app does. Around it, what only
 * a phone needs: audio focus, pausing when headphones come out, and keeping the CPU and
 * Wi-Fi awake while music plays with the screen off.
 */
class CorePlayer(private val context: Context) : SimpleBasePlayer(Looper.getMainLooper()) {
  private var media: MediaState? = CoreHost.media
  private val onMedia: (MediaState) -> Unit = { state ->
    media = state
    follow(state)
    invalidateState()
  }

  /** The queue as media3 has it, made once for each queue: the state is read again at every play and pause. */
  private var made: List<uniffi.ytm_mobile.MediaItem>? = null
  private var items: List<MediaItemData> = emptyList()

  private fun itemsOf(queue: List<uniffi.ytm_mobile.MediaItem>): List<MediaItemData> {
    if (queue !== made) {
      items = queue.mapIndexed { i, item -> itemData(i, item.id, item.title, item.artist, null, item.art, item.durationMs) }
      made = queue
    }
    return items
  }

  private fun itemData(place: Int, id: String, title: String, artist: String, album: String?, art: String?, duration: ULong?): MediaItemData {
    val metadata = MediaMetadata.Builder()
      .setTitle(title)
      .setArtist(artist)
      .setAlbumTitle(album)
      .setArtworkUri(art?.let(Uri::parse))
      .setIsPlayable(true)
      .setIsBrowsable(false)
      .build()
    // The same song can be in the queue twice: its place makes it unique.
    return MediaItemData.Builder("$place:$id")
      .setMediaItem(MediaItem.Builder().setMediaId(id).setMediaMetadata(metadata).build())
      .setMediaMetadata(metadata)
      .setDurationUs(duration?.let { it.toLong() * 1000 } ?: C.TIME_UNSET)
      .setIsSeekable(true)
      .build()
  }

  override fun getState(): State {
    val m = media
    val commands = Player.Commands.Builder()
      .addAll(
        COMMAND_PLAY_PAUSE,
        COMMAND_STOP,
        COMMAND_SEEK_TO_NEXT,
        COMMAND_SEEK_TO_NEXT_MEDIA_ITEM,
        COMMAND_SEEK_TO_PREVIOUS,
        COMMAND_SEEK_TO_PREVIOUS_MEDIA_ITEM,
        COMMAND_SEEK_IN_CURRENT_MEDIA_ITEM,
        COMMAND_SEEK_BACK,
        COMMAND_SEEK_FORWARD,
        COMMAND_SEEK_TO_MEDIA_ITEM,
        COMMAND_SET_SHUFFLE_MODE,
        COMMAND_SET_REPEAT_MODE,
        COMMAND_GET_CURRENT_MEDIA_ITEM,
        COMMAND_GET_TIMELINE,
        COMMAND_GET_METADATA,
        COMMAND_GET_AUDIO_ATTRIBUTES,
        COMMAND_RELEASE,
      )
      .build()
    val builder = State.Builder()
      .setAvailableCommands(commands)
      .setAudioAttributes(AudioAttributes.Builder().setUsage(C.USAGE_MEDIA).setContentType(C.AUDIO_CONTENT_TYPE_MUSIC).build())
      // As the desktop's Back (3 s) and its OS seeks (10 s, `player::media::SEEK_STEP`).
      .setMaxSeekToPreviousPositionMs(3_000)
      .setSeekBackIncrementMs(10_000)
      .setSeekForwardIncrementMs(10_000)
    val queue = m?.queue.orEmpty()
    if (m == null || m.empty || queue.isEmpty()) {
      return builder.setPlaybackState(STATE_IDLE).build()
    }
    val index = (m.index?.toInt() ?: 0).coerceIn(0, queue.size - 1)
    // The one playing as the core shows it: a song version standing in has its own title
    // and length.
    val playlist = itemsOf(queue).toMutableList()
    playlist[index] = itemData(index, queue[index].id, m.title, m.artist, m.album, m.art, m.durationMs)
    val position = m.positionMs.toLong()
    val moving = m.playing && !m.loading
    return builder
      .setPlaylist(playlist)
      .setCurrentMediaItemIndex(index)
      .setContentPositionMs(PositionSupplier.getExtrapolating(position, if (moving) 1f else 0f))
      .setPlayWhenReady(m.playing, PLAY_WHEN_READY_CHANGE_REASON_USER_REQUEST)
      .setPlaybackState(if (m.loading) STATE_BUFFERING else STATE_READY)
      .setIsLoading(m.loading)
      .setShuffleModeEnabled(m.shuffle)
      .setRepeatMode(
        when (m.repeat) {
          "all" -> REPEAT_MODE_ALL
          "one" -> REPEAT_MODE_ONE
          else -> REPEAT_MODE_OFF
        },
      )
      .build()
  }

  private fun send(cmd: MediaCommand): ListenableFuture<*> {
    mediaCommand(cmd)
    return Futures.immediateVoidFuture()
  }

  override fun handleSetPlayWhenReady(playWhenReady: Boolean): ListenableFuture<*> {
    if (playWhenReady) pausedForFocus = false
    return send(if (playWhenReady) MediaCommand.Play else MediaCommand.Pause)
  }

  override fun handleStop(): ListenableFuture<*> = send(MediaCommand.Stop)

  override fun handleSeek(mediaItemIndex: Int, positionMs: Long, seekCommand: Int): ListenableFuture<*> {
    val current = media?.index?.toInt()
    val position = if (positionMs == C.TIME_UNSET) 0uL else positionMs.coerceAtLeast(0).toULong()
    return send(
      when (seekCommand) {
        COMMAND_SEEK_TO_NEXT, COMMAND_SEEK_TO_NEXT_MEDIA_ITEM -> MediaCommand.Next
        COMMAND_SEEK_TO_PREVIOUS, COMMAND_SEEK_TO_PREVIOUS_MEDIA_ITEM -> MediaCommand.Previous
        COMMAND_SEEK_TO_MEDIA_ITEM, COMMAND_SEEK_TO_DEFAULT_POSITION ->
          if (mediaItemIndex != current) MediaCommand.Jump(mediaItemIndex.toUInt()) else MediaCommand.SeekTo(position)
        else -> MediaCommand.SeekTo(position)
      },
    )
  }

  override fun handleSetShuffleModeEnabled(shuffleModeEnabled: Boolean): ListenableFuture<*> =
    send(MediaCommand.SetShuffle(shuffleModeEnabled))

  override fun handleSetRepeatMode(repeatMode: Int): ListenableFuture<*> =
    send(
      MediaCommand.SetRepeat(
        when (repeatMode) {
          REPEAT_MODE_ALL -> "all"
          REPEAT_MODE_ONE -> "one"
          else -> "off"
        },
      ),
    )

  override fun handleRelease(): ListenableFuture<*> {
    CoreHost.offMedia(onMedia)
    setPlaying(false)
    abandonFocus()
    return Futures.immediateVoidFuture()
  }

  // What a phone needs around the player, following whether it plays.

  private val audioManager = context.getSystemService(AudioManager::class.java)
  private var hasFocus = false

  /** Paused by a call or another app's short sound: it plays on when that's over. */
  private var pausedForFocus = false

  private val focusRequest =
    AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
      .setAudioAttributes(
        android.media.AudioAttributes.Builder()
          .setUsage(android.media.AudioAttributes.USAGE_MEDIA)
          .setContentType(android.media.AudioAttributes.CONTENT_TYPE_MUSIC)
          .build(),
      )
      // Ducking under a navigation prompt is the system's to do.
      .setWillPauseWhenDucked(false)
      .setOnAudioFocusChangeListener { change ->
        when (change) {
          AudioManager.AUDIOFOCUS_LOSS -> {
            // Another app plays now: pause, and leave it to them.
            pausedForFocus = false
            abandonFocus()
            mediaCommand(MediaCommand.Pause)
          }
          AudioManager.AUDIOFOCUS_LOSS_TRANSIENT -> {
            if (media?.playing == true) {
              pausedForFocus = true
              mediaCommand(MediaCommand.Pause)
            }
          }
          AudioManager.AUDIOFOCUS_GAIN -> {
            hasFocus = true
            if (pausedForFocus) {
              pausedForFocus = false
              mediaCommand(MediaCommand.Play)
            }
          }
        }
      }
      .build()

  private fun requestFocus() {
    if (hasFocus) return
    hasFocus = audioManager.requestAudioFocus(focusRequest) == AudioManager.AUDIOFOCUS_REQUEST_GRANTED
    // Refused (a call is on): it doesn't play over it.
    if (!hasFocus) mediaCommand(MediaCommand.Pause)
  }

  private fun abandonFocus() {
    if (!hasFocus) return
    hasFocus = false
    audioManager.abandonAudioFocusRequest(focusRequest)
  }

  /** Headphones unplugged or a Bluetooth headset gone: the music stops rather than come out of the speaker. */
  private val noisy = object : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
      if (intent.action == AudioManager.ACTION_AUDIO_BECOMING_NOISY) mediaCommand(MediaCommand.Pause)
    }
  }
  private var listening = false

  /** The screen off or on while music plays: Settings › Playback › Lock screen › Full's page. */
  private val screen = object : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
      when (intent.action) {
        Intent.ACTION_SCREEN_OFF -> LockScreen.onScreenOff(context)
        Intent.ACTION_SCREEN_ON -> LockScreen.onScreenOn(context)
      }
    }
  }

  private val wakeLock =
    context.getSystemService(PowerManager::class.java)
      .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "ytm:playback")
      .apply { setReferenceCounted(false) }

  @Suppress("DEPRECATION")
  private val wifiLock =
    context.applicationContext.getSystemService(WifiManager::class.java)
      .createWifiLock(WifiManager.WIFI_MODE_FULL_HIGH_PERF, "ytm:playback")
      .apply { setReferenceCounted(false) }

  private fun follow(state: MediaState) {
    val playing = state.playing && !state.empty
    if (playing) {
      requestFocus()
    } else if (!pausedForFocus) {
      abandonFocus()
    }
    setPlaying(playing)
  }

  private fun setPlaying(playing: Boolean) {
    if (playing && !listening) {
      ContextCompat.registerReceiver(context, noisy, IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY), ContextCompat.RECEIVER_NOT_EXPORTED)
      val screenFilter = IntentFilter().apply {
        addAction(Intent.ACTION_SCREEN_OFF)
        addAction(Intent.ACTION_SCREEN_ON)
      }
      ContextCompat.registerReceiver(context, screen, screenFilter, ContextCompat.RECEIVER_NOT_EXPORTED)
      listening = true
    } else if (!playing && listening) {
      context.unregisterReceiver(noisy)
      context.unregisterReceiver(screen)
      listening = false
    }
    // Songs stream: the next one downloads while this one plays, screen off or not.
    if (playing) {
      if (!wakeLock.isHeld) wakeLock.acquire()
      if (!wifiLock.isHeld) wifiLock.acquire()
    } else {
      if (wakeLock.isHeld) wakeLock.release()
      if (wifiLock.isHeld) wifiLock.release()
    }
  }

  // Last: what it starts with uses the focus request, the receiver and the locks above.
  init {
    CoreHost.onMedia(onMedia)
    media?.let { follow(it) }
  }
}
