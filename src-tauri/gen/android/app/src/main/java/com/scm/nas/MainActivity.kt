package com.scm.nas

import android.content.res.Configuration
import android.graphics.Color
import android.os.Bundle
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.activity.OnBackPressedCallback
import androidx.activity.enableEdgeToEdge
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import org.json.JSONObject

class MainActivity : TauriActivity() {
  // 旧版 WebView 不会把系统栏高度交给 CSS env()，按 CSS 像素缓存后注入页面
  @Volatile private var insetTop = 0f
  @Volatile private var insetBottom = 0f
  private var appWebView: WebView? = null

  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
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
    // 绑定地址可能是 HTTP，Vf/Df 直链由 WebView 直接请求，不放行会被 mixed content 拦截。
    webView.settings.mixedContentMode = android.webkit.WebSettings.MIXED_CONTENT_ALWAYS_ALLOW
    ViewCompat.setOnApplyWindowInsetsListener(webView) { view, insets ->
      val bars = insets.getInsets(
        WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout(),
      )
      val density = view.resources.displayMetrics.density
      insetTop = bars.top / density
      insetBottom = bars.bottom / density
      applyInsets(webView)
      insets
    }
  }

  /** 把系统栏高度写成 CSS 变量，旋转或导航模式变化时同步刷新。 */
  private fun applyInsets(webView: WebView) {
    webView.evaluateJavascript(
      "document.documentElement.style.setProperty('--safe-top','${insetTop}px');" +
        "document.documentElement.style.setProperty('--safe-bottom','${insetBottom}px');",
      null,
    )
  }

  /** 页面启动时主动读取一次，避免首次注入落在 about:blank 而丢失。 */
  inner class InsetsBridge {
    @JavascriptInterface
    fun top(): Float = insetTop

    @JavascriptInterface
    fun bottom(): Float = insetBottom
  }

  /** 同步启停时由前端调用，保证后台分片传输不会被系统回收。 */
  inner class SyncBridge {
    @JavascriptInterface
    fun start() = SyncForegroundService.start(this@MainActivity)

    @JavascriptInterface
    fun stop() = SyncForegroundService.stop(this@MainActivity)
  }

  /** 前端切换主题 / 色板时调用（window.__nasTheme.apply），同步系统栏图标明暗。 */
  inner class ThemeBridge {
    @JavascriptInterface
    fun apply(json: String) {
      val dark = try {
        JSONObject(json).optBoolean("dark", false)
      } catch (_: Exception) {
        false
      }
      runOnUiThread { applySystemBarAppearance(dark) }
    }
  }

  /**
   * 系统栏背景保持透明，由 WebView 顶部内容透出（Android 15+ 已强制 edge-to-edge，
   * targetSdk 35 起 statusBarColor 为 no-op），这里只负责图标明暗：浅底深图标、深底浅图标。
   */
  @Suppress("DEPRECATION")
  private fun applySystemBarAppearance(dark: Boolean) {
    window.statusBarColor = Color.TRANSPARENT
    window.navigationBarColor = Color.TRANSPARENT
    WindowCompat.getInsetsController(window, window.decorView).apply {
      isAppearanceLightStatusBars = !dark
      isAppearanceLightNavigationBars = !dark
    }
  }
}
