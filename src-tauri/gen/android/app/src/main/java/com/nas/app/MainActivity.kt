package com.nas.app

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Environment
import android.provider.Settings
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
    ensureStorageAccess()
  }

  override fun onWebViewCreate(webView: WebView) {
    super.onWebViewCreate(webView)
    webView.addJavascriptInterface(InsetsBridge(), "__nasInsets")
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

  /**
   * 同步引擎直接读写共享存储：Android 11+ 引导开启“所有文件访问权限”，
   * 旧系统申请读写权限。
   */
  private fun ensureStorageAccess() {
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
      if (Environment.isExternalStorageManager()) {
        return
      }

      val intent = Intent(
        Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION,
        Uri.parse("package:$packageName"),
      )
      try {
        startActivity(intent)
      } catch (_: Exception) {
        try {
          startActivity(Intent(Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION))
        } catch (_: Exception) {
          // 部分设备没有该设置页，保持应用可用，由目录访问错误提示用户
        }
      }
      return
    }

    if (checkSelfPermission(Manifest.permission.WRITE_EXTERNAL_STORAGE) !=
      PackageManager.PERMISSION_GRANTED
    ) {
      requestPermissions(
        arrayOf(
          Manifest.permission.READ_EXTERNAL_STORAGE,
          Manifest.permission.WRITE_EXTERNAL_STORAGE,
        ),
        STORAGE_PERMISSION_REQUEST,
      )
    }
  }

  private companion object {
    const val STORAGE_PERMISSION_REQUEST = 1001
  }
}