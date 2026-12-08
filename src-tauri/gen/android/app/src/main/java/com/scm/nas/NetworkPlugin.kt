package com.scm.nas

import android.app.Activity
import android.content.Context
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.os.Build
import app.tauri.annotation.Command
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin

/**
 * 网络状态桥：向 Rust 暴露当前网络是否可用、是否计费（仅 WiFi 同步的依据）。
 *
 * 判定以 NetworkCapabilities 为准而不是 isActiveNetworkMetered——后者在
 * WiFi / 蜂窝静默切换时存在滞后；优先用 NET_CAPABILITY_NOT_METERED（API 28+），
 * 低版本回退到 TRANSPORT_WIFI / TRANSPORT_ETHERNET 判定。
 */
@TauriPlugin
class NetworkPlugin(private val activity: Activity) : Plugin(activity) {
    @Command
    fun current(invoke: Invoke) {
        val result = JSObject()
        result.put("state", currentState())
        invoke.resolveObject(result)
    }

    private fun currentState(): String {
        val cm = activity.getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager
            ?: return "offline"
        val network = cm.activeNetwork ?: return "offline"
        val caps = cm.getNetworkCapabilities(network) ?: return "offline"
        val unmetered = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED)
        } else {
            caps.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) ||
                caps.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET)
        }
        return when {
            unmetered -> "unmetered"
            caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET) -> "metered"
            else -> "offline"
        }
    }
}
