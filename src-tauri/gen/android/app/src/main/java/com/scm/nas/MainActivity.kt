package com.scm.nas

import android.content.Intent
import android.content.res.Configuration
import android.graphics.Color
import android.os.Bundle
import android.view.View
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.activity.OnBackPressedCallback
import androidx.activity.enableEdgeToEdge
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import org.json.JSONObject

class MainActivity : TauriActivity() {
  // 全版本统一 edge-to-edge：WebView 铺满屏幕，状态栏由 ScAppBar 的 --inset-top 中国蓝区域透出，
  // 底部由 --inset-bottom 避让导航栏。不依赖 MIUI 是否尊重 statusBarColor，
  // 也避免非 edge-to-edge 下 WebView 高度与窗口内容区不一致露出窗口背景。
  // @compat[android-insets] B 类：edge-to-edge 下按 CSS 像素缓存系统栏高度并注入页面
  // （旧版 WebView 不提供 env(safe-area-inset-*)），对应前端 src/compat/insets.js
  @Volatile private var insetTop = 0f
  @Volatile private var insetBottom = 0f
  @Volatile private var insetLeft = 0f
  @Volatile private var insetRight = 0f
  // @compat[android-ime] B 类：实测 IME 高度（CSS px）与 content 收缩基线
  @Volatile private var imeHeight = 0f
  private var baseVisibleBottom = 0
  private var baseContentHeight = android.view.ViewGroup.LayoutParams.MATCH_PARENT
  private var baseContentHeightCaptured = false
  private var appWebView: WebView? = null
  private var pendingAudioOpen = false

  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
    WindowCompat.setDecorFitsSystemWindows(window, false)
    ViewCompat.setOnApplyWindowInsetsListener(window.decorView) { view, insets ->
      val bars = insets.getInsets(
        WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout(),
      )
      val density = view.resources.displayMetrics.density
      insetTop = bars.top / density
      insetBottom = bars.bottom / density
      insetLeft = bars.left / density
      insetRight = bars.right / density
      applyInsets()
      insets
    }
    pendingAudioOpen = intent?.getBooleanExtra(AudioPlaybackService.EXTRA_OPEN_PLAYER, false) == true
    // 冷启动先按系统夜间模式设一次图标明暗，页面脚本就绪后会经 __nasTheme 校正到应用内主题
    applySystemBarAppearance(
      resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK ==
        Configuration.UI_MODE_NIGHT_YES,
    )
    // 前端二级页使用自有返回栈，不在 WebView 历史里；系统返回先交给前端处理，
    // 根页面未消费时才恢复 Activity 默认返回行为。
    onBackPressedDispatcher.addCallback(this, object : OnBackPressedCallback(true) {
      override fun handleOnBackPressed() {
        fun fallback() {
          isEnabled = false
          onBackPressedDispatcher.onBackPressed()
          isEnabled = true
        }

        val webView = appWebView ?: return fallback()
        webView.evaluateJavascript("window.__nasHandleBack?.() === true") { handled ->
          if (handled != "true") {
            fallback()
          }
        }
      }
    })
    // 存储权限不再启动即申请（上架合规审查），由 StoragePlugin 在用户首次操作
    // 同步目录时按需触发。
  }

  override fun onWebViewCreate(webView: WebView) {
    super.onWebViewCreate(webView)
    appWebView = webView
    webView.addJavascriptInterface(InsetsBridge(), "__nasInsets")
    webView.addJavascriptInterface(SyncBridge(), "__nasSync")
    webView.addJavascriptInterface(ThemeBridge(), "__nasTheme")
    webView.addJavascriptInterface(AudioBridge(), "__nasAudio")
    // 绑定地址可能是 HTTP，Vf/Df 直链由 WebView 直接请求，不放行会被 mixed content 拦截。
    webView.settings.mixedContentMode = android.webkit.WebSettings.MIXED_CONTENT_ALWAYS_ALLOW
    if (pendingAudioOpen) tryOpenAudioPlayer(webView, 0)
    installKeyboardInset(webView)
    applyInsets()
  }

  override fun onNewIntent(intent: Intent) {
    super.onNewIntent(intent)
    if (intent.getBooleanExtra(AudioPlaybackService.EXTRA_OPEN_PLAYER, false)) {
      pendingAudioOpen = true
      appWebView?.let { tryOpenAudioPlayer(it, 0) }
    }
  }

  /** 通知栏点击后等前端挂载好宿主再打开播放页；最多重试 4 秒，避免页面未就绪时丢失跳转。 */
  private fun tryOpenAudioPlayer(webView: WebView, attempt: Int) {
    if (!pendingAudioOpen || attempt >= 20) return
    webView.evaluateJavascript("window.__nasOpenAudioPlayer?.() === true") { result ->
      if (result == "true") {
        pendingAudioOpen = false
      } else {
        webView.postDelayed({ tryOpenAudioPlayer(webView, attempt + 1) }, 200)
      }
    }
  }

  /**
   * @compat[android-ime] B 类：实测软键盘高度并收缩 content 布局高度
   *
   * WebView 83 的视觉视口不随 IME 变化；MIUI / edge-to-edge 下 adjustResize 也未必
   * 真正收缩 WebView，导致全屏编辑层的底部（含保存按钮）被键盘盖住。
   * 以无键盘时 decorView 的可见显示帧底边为基线，差值即键盘高度。
   * 注意 WebView 的 padding 不参与内容视口计算，必须收缩 android.R.id.content 的
   * 真实布局高度（AndroidBug5497Workaround 口径）：键盘态直接取可见显示帧的 rect.bottom
   * （edge-to-edge 下 content 顶边为 0，rect.top 是状态栏高度，不可扣除），
   * 与系统是否已 adjustResize 幂等，不会双重收缩；收起时恢复原始 layoutParams.height。
   * 基线（可见帧底边与 content 原始高度）只在无键盘时捕获，避免把收缩态写进基线。
   * 数值均来自系统显示帧与 View 尺寸，不接受前端输入，无脚本注入面。
   */
  private fun installKeyboardInset(webView: WebView) {
    val decor = window.decorView
    val content = decor.findViewById<View>(android.R.id.content) ?: return
    decor.viewTreeObserver.addOnGlobalLayoutListener {
      // 延迟到下一帧，避免与系统自身的窗口调整抢同一帧
      webView.post {
        val rect = android.graphics.Rect()
        decor.getWindowVisibleDisplayFrame(rect)
        val keyboardPx = (baseVisibleBottom - rect.bottom).coerceAtLeast(0)
        val active = keyboardPx > 120
        if (!active) {
          // 仅无键盘时刷新基线，并只在首次捕获 content 原始高度，
          // 避免把键盘态写进去的收缩高度误当成未收缩基线（MATCH_PARENT 也是 -1，不能用 <0 判断）
          baseVisibleBottom = rect.bottom
          if (!baseContentHeightCaptured) {
            baseContentHeight = content.layoutParams.height
            baseContentHeightCaptured = true
          }
        }
        val lp = content.layoutParams
        // 键盘态直接取 rect.bottom 让 content 底边落在键盘上沿；
        // 底部导航栏避让由 applyInsets() 归零，避免露出空白。
        val targetHeight = if (active) rect.bottom else baseContentHeight
        val nextIme = if (active) keyboardPx / webView.resources.displayMetrics.density else 0f
        if (lp.height != targetHeight || nextIme != imeHeight) {
          lp.height = targetHeight
          content.layoutParams = lp
          content.requestLayout()
          imeHeight = nextIme
          applyInsets()
        }
      }
    }
  }

  /** 把系统栏与刘海安全区写成 CSS 变量，旋转或导航模式变化时同步刷新。
   *  数值来自系统 insets / density（Float），不接受前端或网络输入，无脚本注入面。
   *  键盘可见时 content 已收缩到键盘上沿，底部不再需要避让导航栏：直接把
   *  --inset-bottom 覆盖为 0（含 ScFullscreenDialog 的底部安全区占位），
   *  收起时移除内联覆盖恢复 CSS 的 max(env(), --safe-bottom)；
   *  --ime-height 供前端判定 keyboardOpen，仅在视口未收缩时作 --keyboard-height 兜底。 */
  private fun applyInsets() {
    val webView = appWebView ?: return
    val keyboardVisible = imeHeight > 0f
    val bottomOverride = if (keyboardVisible) {
      "document.documentElement.style.setProperty('--inset-bottom','0px');"
    } else {
      "document.documentElement.style.removeProperty('--inset-bottom');"
    }
    webView.evaluateJavascript(
      "document.documentElement.style.setProperty('--safe-top','${insetTop}px');" +
        "document.documentElement.style.setProperty('--safe-bottom','${insetBottom}px');" +
        "document.documentElement.style.setProperty('--safe-left','${insetLeft}px');" +
        "document.documentElement.style.setProperty('--safe-right','${insetRight}px');" +
        "document.documentElement.style.setProperty('--ime-height','${imeHeight}px');" +
        bottomOverride,
      null,
    )
  }

  /** 页面启动时主动读取一次，避免首次注入落在 about:blank 而丢失。 */
  inner class InsetsBridge {
    @JavascriptInterface
    fun top(): Float = insetTop

    @JavascriptInterface
    fun bottom(): Float = insetBottom

    @JavascriptInterface
    fun ime(): Float = imeHeight
  }

  /** 同步启停时由前端调用，保证后台分片传输不会被系统回收。 */
  inner class SyncBridge {
    @JavascriptInterface
    fun start() = SyncForegroundService.start(this@MainActivity)

    @JavascriptInterface
    fun stop() = SyncForegroundService.stop(this@MainActivity)
  }

  /** 前端切换主题 / 色板时调用（window.__nasTheme.apply），同步系统栏主色与图标明暗。 */
  inner class ThemeBridge {
    @JavascriptInterface
    fun apply(json: String) {
      val payload = try {
        JSONObject(json)
      } catch (_: Exception) {
        null
      }
      val dark = payload?.optBoolean("dark", false) == true
      val accent = payload?.optString("accent")?.takeIf { it.isNotBlank() }
      runOnUiThread { applySystemBarAppearance(dark, accent) }
    }
  }

  /** 音频后台播放桥：命令转发给 AudioPlaybackService，状态由服务回推 window.__nasAudioState。 */
  inner class AudioBridge {
    // 前台服务启动是异步的：首条命令先入队，服务就绪后按顺序放行，避免 120ms 定时竞态丢命令。
    private val pendingCommands = java.util.concurrent.ConcurrentLinkedQueue<(AudioPlaybackService) -> Unit>()
    private val audioHandler = android.os.Handler(android.os.Looper.getMainLooper())

    private fun withService(action: (AudioPlaybackService) -> Unit) {
      val view = appWebView
      val command: (AudioPlaybackService) -> Unit = { service ->
        service.bindWebView(view)
        action(service)
      }
      val service = AudioPlaybackService.instance
      if (service != null) {
        // ExoPlayer 要求主线程访问；Bridge 回调在 JavaBridge 线程，必须切回主线程。
        audioHandler.post { command(service) }
        return
      }
      pendingCommands.add(command)
      ensureNotificationPermission()
      AudioPlaybackService.start(this@MainActivity)
      drainPending(0)
    }

    /** Android 13+ 首次播放时申请通知权限，失败不阻断播放（通知栏不可见但音频继续）。 */
    private fun ensureNotificationPermission() {
      if (android.os.Build.VERSION.SDK_INT < 33) return
      val granted = androidx.core.content.ContextCompat.checkSelfPermission(
        this@MainActivity,
        android.Manifest.permission.POST_NOTIFICATIONS,
      ) == android.content.pm.PackageManager.PERMISSION_GRANTED
      if (granted) return
      runOnUiThread {
        requestPermissions(arrayOf(android.Manifest.permission.POST_NOTIFICATIONS), 2001)
      }
    }

    private fun drainPending(attempt: Int) {
      if (attempt >= 10) return
      audioHandler.postDelayed({
        val service = AudioPlaybackService.instance
        if (service == null) {
          drainPending(attempt + 1)
          return@postDelayed
        }
        while (true) {
          val command = pendingCommands.poll() ?: break
          command(service)
        }
      }, 100)
    }

    @JavascriptInterface
    fun load(json: String) = withService { it.load(json) }

    @JavascriptInterface
    fun play() = withService { it.play() }

    @JavascriptInterface
    fun pause() = withService { it.pause() }

    @JavascriptInterface
    fun toggle() = withService { it.toggle() }

    @JavascriptInterface
    fun next() = withService { it.next() }

    @JavascriptInterface
    fun prev() = withService { it.prev() }

    @JavascriptInterface
    fun select(json: String) = withService { it.select(json) }

    @JavascriptInterface
    fun seek(json: String) = withService { it.seek(json) }

    @JavascriptInterface
    fun setMode(json: String) = withService { it.setModeCommand(json) }

    @JavascriptInterface
    fun remove(json: String) = withService { it.remove(json) }

    @JavascriptInterface
    fun setTimer(json: String) = withService { it.setTimerCommand(json) }

    @JavascriptInterface
    fun queryState() {
      val service = AudioPlaybackService.instance ?: return
      val view = appWebView
      audioHandler.post {
        service.bindWebView(view)
        service.queryState()
      }
    }

    @JavascriptInterface
    fun stop() = withService { it.stopCommand() }
  }

  /**
   * @compat[android-rom] B 类：MIUI / 部分 ROM 与旧版 Android 的状态栏配色兜底
   *
   * 状态栏跟随前端当前主题主色（与 ScAppBar 一致），图标固定浅色，避免非 edge-to-edge
   * 环境（MuMu / 部分 ROM）露出系统默认深/浅色，或浅色模式下蓝底配黑图标。
   * Android 15+（targetSdk 35+）强制 edge-to-edge，statusBarColor 为 no-op，
   * 此时由 WebView 顶部 ScAppBar 的 --inset-top 同色区域透出，视觉保持一致。
   * 图标固定浅色的前提是 paletteSeeds 的主色均为深色；若以后加入浅色主色，
   * 需改按主色亮度切换 isAppearanceLightStatusBars（与 palettes.js 的 foregroundOn 同口径）。
   */
  @Suppress("DEPRECATION")
  private fun applySystemBarAppearance(dark: Boolean, accent: String? = null) {
    val fallback = androidx.core.content.ContextCompat.getColor(
      this,
      if (dark) R.color.primary_700 else R.color.primary_500,
    )
    val statusBarColor = accent?.let {
      try {
        Color.parseColor(it)
      } catch (_: IllegalArgumentException) {
        fallback
      }
    } ?: fallback
    window.statusBarColor = statusBarColor
    window.navigationBarColor = Color.TRANSPARENT
    WindowCompat.getInsetsController(window, window.decorView).apply {
      isAppearanceLightStatusBars = false
      isAppearanceLightNavigationBars = !dark
    }
  }
}
