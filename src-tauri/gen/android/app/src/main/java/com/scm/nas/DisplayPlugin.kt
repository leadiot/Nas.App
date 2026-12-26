package com.scm.nas

import android.app.Activity
import android.content.pm.ActivityInfo
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.Plugin

@InvokeArg
class OrientationArgs {
    var landscape: Boolean = false
}

/**
 * 屏幕方向桥：移动端视频播放器切换横竖屏时调用。
 *
 * 竖屏用 SCREEN_ORIENTATION_UNSPECIFIED 恢复系统默认，尊重用户的自动旋转设置；
 * 横屏用 SCREEN_ORIENTATION_SENSOR_LANDSCAPE，兼容横持设备与自动旋转。
 * Manifest 已声明 orientation|screenSize 等 configChanges，旋转不会重建 Activity、打断播放。
 */
@TauriPlugin
class DisplayPlugin(private val activity: Activity) : Plugin(activity) {
    @Command
    fun setOrientation(invoke: Invoke) {
        val args = invoke.parseArgs(OrientationArgs::class.java)
        activity.setRequestedOrientation(
            if (args.landscape) {
                ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
            } else {
                ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
            }
        )
        invoke.resolve()
    }
}
