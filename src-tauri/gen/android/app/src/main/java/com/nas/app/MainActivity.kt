package com.scm.nas

import android.os.Bundle
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.activity.enableEdgeToEdge
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat

class MainActivity : TauriActivity() {
  // 旧版 WebView 不会把系统栏高度交给 CSS env()，按 CSS 像素缓存后注入页面
  @Volatile private var insetTop = 0f
  @Volatile private var insetBottom = 0f

  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
    // 存储权限不再启动即申请（上架合规审查），由 StoragePlugin 在用户首次操作
    // 同步目录时按需触发。
  }

  override fun onWebViewCreate(webView: WebView) {
    super.onWebViewCreate(webView)
    webView.addJavascriptInterface(InsetsBridge(), "__nasInsets")
    webView.addJavascriptInterface(SyncBridge(), "__nasSync")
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
}
