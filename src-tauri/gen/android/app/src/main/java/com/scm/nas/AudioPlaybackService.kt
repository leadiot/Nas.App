package com.scm.nas

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.Looper
import androidx.core.app.NotificationCompat
import androidx.media3.common.MediaItem
import androidx.media3.common.Player
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.session.MediaSession
import androidx.media3.session.MediaSessionService
import org.json.JSONArray
import org.json.JSONObject

/**
 * 音频后台播放服务：WebView 退到后台/锁屏后仍连续播放。
 *
 * 由 MainActivity 的 __nasAudio Bridge 通过 start/命令驱动，播放状态经
 * WebView.evaluateJavascript("window.__nasAudioState(...)") 回推前端。
 * 队列与进度持久化到 SharedPreferences，冷启动恢复但不自动播放。
 */
class AudioPlaybackService : MediaSessionService() {

  private var player: ExoPlayer? = null
  private var session: MediaSession? = null
  private var webView: android.webkit.WebView? = null
  private val handler = Handler(Looper.getMainLooper())

  private var tracks = mutableListOf<Track>()
  private var queueId = ""
  private var mode = "sequential"
  private var timerMode = ""
  private var timerRemaining = 0
  private var timerRunnable: Runnable? = null

  private val prefs by lazy { getSharedPreferences(PREFS, Context.MODE_PRIVATE) }

  data class Track(val name: String, val url: String, val local: Boolean)

  override fun onCreate() {
    super.onCreate()
    instance = this
    createChannel()
    player = ExoPlayer.Builder(this).build().apply {
      addListener(object : Player.Listener {
        override fun onPlaybackStateChanged(state: Int) {
          if (state == Player.STATE_ENDED) handleEnded()
          pushState()
          saveSnapshot()
        }
        override fun onIsPlayingChanged(isPlaying: Boolean) {
          pushState()
        }
      })
    }
    session = MediaSession.Builder(this, player!!).build()
    restoreSnapshot()
    attachWebView()
  }

  override fun onGetSession(controllerInfo: MediaSession.ControllerInfo): MediaSession? = session

  override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
    startForeground(NOTIFICATION_ID, buildNotification())
    return START_NOT_STICKY
  }

  override fun onDestroy() {
    cancelTimer()
    saveSnapshot()
    session?.release()
    player?.release()
    session = null
    player = null
    detachWebView()
    instance = null
    super.onDestroy()
  }

  // —— 命令入口（供 Bridge 调用）——

  fun bindWebView(view: android.webkit.WebView?) {
    webView = view
    if (session != null) pushState()
  }

  fun load(json: String) {
    try {
      val data = JSONObject(json)
      queueId = data.optString("queueId", "")
      mode = data.optString("mode", "sequential")
      val arr = data.optJSONArray("tracks") ?: JSONArray()
      tracks.clear()
      for (i in 0 until arr.length()) {
        val item = arr.getJSONObject(i)
        tracks.add(
          Track(
            name = item.optString("name", ""),
            url = item.optString("url", ""),
            local = item.optBoolean("local", false),
          ),
        )
      }
      val index = data.optInt("index", 0)
      setCurrent(index, autoplay = true)
      saveSnapshot()
    } catch (_: Exception) {
      // 格式错误忽略
    }
  }

  fun play() {
    if (tracks.isEmpty()) return
    if (player?.currentMediaItem == null) setCurrent(currentIndex(), autoplay = false)
    startForeground(NOTIFICATION_ID, buildNotification())
    player?.play()
    pushState()
  }

  fun pause() {
    player?.pause()
    saveSnapshot()
    pushState()
  }

  fun toggle() {
    if (player?.isPlaying == true) pause() else play()
  }

  fun next() {
    if (tracks.isEmpty()) return
    setCurrent(pickIndex(1), autoplay = true)
  }

  fun prev() {
    if (tracks.isEmpty()) return
    val pos = player?.currentPosition ?: 0
    if (pos > 5000) {
      player?.seekTo(0)
      return
    }
    setCurrent(pickIndex(-1), autoplay = true)
  }

  fun select(json: String) {
    try {
      val index = JSONObject(json).optInt("index", 0)
      setCurrent(index, autoplay = true)
    } catch (_: Exception) {
    }
  }

  fun seek(json: String) {
    try {
      val position = JSONObject(json).optLong("position", 0L)
      player?.seekTo(position)
      pushState()
    } catch (_: Exception) {
    }
  }

  fun setModeCommand(json: String) {
    try {
      mode = JSONObject(json).optString("mode", "sequential")
      saveSnapshot()
      pushState()
    } catch (_: Exception) {
    }
  }

  fun remove(json: String) {
    try {
      val index = JSONObject(json).optInt("index", -1)
      if (index < 0 || index >= tracks.size) return
      val currentBefore = currentIndex()
      val wasPlaying = player?.isPlaying == true
      val position = player?.currentPosition ?: 0L
      tracks.removeAt(index)
      if (tracks.isEmpty()) {
        player?.stop()
        player?.clearMediaItems()
      } else if (index == currentBefore) {
        setCurrent(index.coerceAtMost(tracks.size - 1), autoplay = wasPlaying)
      } else {
        // 被删项在当前曲之前时下标前移，之后的项则保持原位；两者都要重建 MediaItem 列表。
        val next = if (index < currentBefore) currentBefore - 1 else currentBefore
        rebuildQueue(next, position, wasPlaying)
      }
      saveSnapshot()
      pushState()
    } catch (_: Exception) {
    }
  }

  fun setTimerCommand(json: String) {
    try {
      val data = JSONObject(json)
      timerMode = data.optString("mode", "")
      timerRemaining = data.optInt("seconds", 0)
      cancelTimerRunnable()
      if (timerMode == "minutes" && timerRemaining > 0) {
        timerRunnable = object : Runnable {
          override fun run() {
            timerRemaining -= 1
            if (timerRemaining <= 0) {
              player?.pause()
              timerMode = ""
              timerRemaining = 0
              pushState()
              return
            }
            pushState()
            handler.postDelayed(this, 1000)
          }
        }
        handler.postDelayed(timerRunnable!!, 1000)
      }
      pushState()
    } catch (_: Exception) {
    }
  }

  fun stopCommand() {
    cancelTimer()
    player?.stop()
    player?.clearMediaItems()
    tracks.clear()
    queueId = ""
    stopForeground(android.app.Service.STOP_FOREGROUND_REMOVE)
    stopSelf()
    prefs.edit().clear().apply()
    pushState()
  }

  fun queryState() {
    pushState()
  }

  // —— 播放控制内部实现 ——

  private fun currentIndex(): Int {
    val mediaId = player?.currentMediaItem?.mediaId ?: return 0
    return mediaId.toIntOrNull()?.coerceIn(0, maxOf(0, tracks.size - 1)) ?: 0
  }

  private fun pickIndex(delta: Int): Int {
    if (tracks.isEmpty()) return 0
    if (mode == "shuffle" && tracks.size > 1) {
      var next = currentIndex()
      while (next == currentIndex()) next = (0 until tracks.size).random()
      return next
    }
    return (currentIndex() + delta + tracks.size) % tracks.size
  }

  private fun handleEnded() {
    if (timerMode == "current") {
      player?.pause()
      timerMode = ""
      timerRemaining = 0
      pushState()
      return
    }
    when (mode) {
      "repeatOne" -> {
        player?.seekTo(0)
        player?.play()
      }
      "sequential" -> {
        if (currentIndex() >= tracks.size - 1) {
          player?.pause()
        } else {
          setCurrent(currentIndex() + 1, autoplay = true)
        }
      }
      else -> setCurrent(pickIndex(1), autoplay = true)
    }
  }

  private fun setCurrent(index: Int, autoplay: Boolean) {
    if (tracks.isEmpty()) return
    val at = index.coerceIn(0, tracks.size - 1)
    player?.setMediaItems(buildItems(), at, 0L)
    // setMediaItems 会把播放器重置到 IDLE，必须显式 prepare 才允许 play 生效。
    player?.prepare()
    if (autoplay) player?.play()
    startForeground(NOTIFICATION_ID, buildNotification())
    pushState()
  }

  /** 删除非当前项后重建队列，保留播放状态与进度，不重新起播。 */
  private fun rebuildQueue(current: Int, position: Long, resume: Boolean) {
    if (tracks.isEmpty()) return
    player?.setMediaItems(buildItems(), current.coerceIn(0, tracks.size - 1), position)
    player?.prepare()
    if (resume) player?.play()
  }

  private fun buildItems(): List<MediaItem> = tracks.mapIndexed { i, track ->
    val meta = androidx.media3.common.MediaMetadata.Builder().setTitle(track.name).build()
    MediaItem.Builder().setUri(resolveUri(track)).setMediaId(i.toString()).setMediaMetadata(meta).build()
  }

  private fun resolveUri(track: Track): Uri {
    if (track.url.startsWith("http", ignoreCase = true) || track.url.startsWith("content", ignoreCase = true)) {
      return Uri.parse(track.url)
    }
    if (track.url.startsWith("file:", ignoreCase = true)) return Uri.parse(track.url)
    return Uri.fromFile(java.io.File(track.url))
  }

  // —— 通知与会话 ——

  private fun createChannel() {
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
      val manager = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
      if (manager.getNotificationChannel(CHANNEL_ID) == null) {
        manager.createNotificationChannel(
          NotificationChannel(CHANNEL_ID, "音频播放", NotificationManager.IMPORTANCE_LOW),
        )
      }
    }
  }

  private fun buildNotification(): Notification {
    val intent = Intent(this, MainActivity::class.java).apply {
      putExtra(EXTRA_OPEN_PLAYER, true)
      flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
    }
    val flags = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.M) {
      PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
    } else {
      PendingIntent.FLAG_UPDATE_CURRENT
    }
    val title = tracks.getOrNull(currentIndex())?.name ?: "音频播放"
    return NotificationCompat.Builder(this, CHANNEL_ID)
      .setSmallIcon(android.R.drawable.ic_media_play)
      .setContentTitle(title)
      .setContentText("正在后台播放，点击返回应用")
      .setContentIntent(PendingIntent.getActivity(this, 0, intent, flags))
      .setOngoing(true)
      .build()
  }

  // —— 状态回推 ——

  // WebView 由 MainActivity 的 Bridge 在每次命令时通过 bindWebView 注入。
  private fun attachWebView() {}

  private fun detachWebView() {
    webView = null
  }

  private fun pushState() {
    val view = webView ?: return
    val data = JSONObject().apply {
      put("queueId", queueId)
      put("index", currentIndex())
      put("position", player?.currentPosition ?: 0L)
      put("duration", player?.duration?.takeIf { it > 0 } ?: 0L)
      put("playing", player?.isPlaying == true)
      put("mode", mode)
      put("timerMode", timerMode)
      put("timerRemaining", timerRemaining)
      put("error", "")
    }
    view.post {
      view.evaluateJavascript("window.__nasAudioState?.('${data.toString().replace("'", "\\'")}')", null)
    }
  }

  // —— 持久化 ——

  private fun saveSnapshot() {
    try {
      val arr = JSONArray()
      tracks.forEach { track ->
        arr.put(
          JSONObject().apply {
            put("name", track.name)
            put("url", track.url)
            put("local", track.local)
          },
        )
      }
      val data = JSONObject().apply {
        put("queueId", queueId)
        put("tracks", arr)
        put("index", currentIndex())
        put("position", player?.currentPosition ?: 0L)
        put("mode", mode)
      }
      prefs.edit().putString(SNAPSHOT, data.toString()).apply()
    } catch (_: Exception) {
    }
  }

  private fun restoreSnapshot() {
    try {
      val raw = prefs.getString(SNAPSHOT, null) ?: return
      val data = JSONObject(raw)
      queueId = data.optString("queueId", "")
      mode = data.optString("mode", "sequential")
      val arr = data.optJSONArray("tracks") ?: JSONArray()
      tracks.clear()
      for (i in 0 until arr.length()) {
        val item = arr.getJSONObject(i)
        tracks.add(
          Track(
            name = item.optString("name", ""),
            url = item.optString("url", ""),
            local = item.optBoolean("local", false),
          ),
        )
      }
      val index = data.optInt("index", 0)
      val position = data.optLong("position", 0L)
      if (tracks.isNotEmpty()) {
        // 只恢复队列与进度，不调用 play()：冷启动直接出声体验差，也会被 WebView 自动播放策略拦截。
        player?.setMediaItems(buildItems(), index.coerceAtMost(tracks.size - 1), position)
        player?.prepare()
      }
    } catch (_: Exception) {
    }
  }

  private fun cancelTimerRunnable() {
    timerRunnable?.let { handler.removeCallbacks(it) }
    timerRunnable = null
  }

  private fun cancelTimer() {
    cancelTimerRunnable()
    timerMode = ""
    timerRemaining = 0
  }

  companion object {
    @Volatile
    var instance: AudioPlaybackService? = null
      private set

    const val EXTRA_OPEN_PLAYER = "nas_open_audio_player"

    private const val CHANNEL_ID = "nas_audio"
    private const val NOTIFICATION_ID = 1002
    private const val PREFS = "nas_audio_prefs"
    private const val SNAPSHOT = "snapshot"

    fun start(context: Context) {
      val intent = Intent(context, AudioPlaybackService::class.java)
      if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
        context.startForegroundService(intent)
      } else {
        context.startService(intent)
      }
    }
  }
}
