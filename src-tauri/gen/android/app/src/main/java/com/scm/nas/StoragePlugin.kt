package com.scm.nas

import android.Manifest
import android.app.Activity
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.Settings
import androidx.core.content.ContextCompat
import app.tauri.annotation.Command
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin

/**
 * 文件访问权限桥：Android 11+ 引导开启"所有文件访问权限"，旧系统申请读写权限。
 *
 * 由前端按需触发：用户点击"新增同步目录 / 从服务端恢复 / 添加公共目录"时先检查，
 * 未授权则打开系统设置页，由用户授予后再次点击操作即可继续（设置页没有回调，
 * 不阻塞本次调用）。启动时不主动申请，满足应用商店上架合规要求。
 */
@TauriPlugin
class StoragePlugin(private val activity: Activity) : Plugin(activity) {

    @Command
    fun check(invoke: Invoke) {
        invoke.resolveObject(state())
    }

    @Command
    fun request(invoke: Invoke) {
        if (!granted()) {
            openGrantFlow()
        }
        invoke.resolveObject(state())
    }

    private fun state(): JSObject {
        val result = JSObject()
        result.put("granted", granted())
        return result
    }

    private fun granted(): Boolean {
        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            Environment.isExternalStorageManager()
        } else {
            ContextCompat.checkSelfPermission(activity, Manifest.permission.READ_EXTERNAL_STORAGE) ==
                PackageManager.PERMISSION_GRANTED &&
                ContextCompat.checkSelfPermission(activity, Manifest.permission.WRITE_EXTERNAL_STORAGE) ==
                PackageManager.PERMISSION_GRANTED
        }
    }

    private fun openGrantFlow() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            val intent = Intent(
                Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION,
                Uri.parse("package:${activity.packageName}"),
            )
            try {
                activity.startActivity(intent)
            } catch (_: Exception) {
                try {
                    activity.startActivity(Intent(Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION))
                } catch (_: Exception) {
                    // 部分设备没有该设置页，保持应用可用，由目录访问错误提示用户
                }
            }
            return
        }

        activity.requestPermissions(
            arrayOf(
                Manifest.permission.READ_EXTERNAL_STORAGE,
                Manifest.permission.WRITE_EXTERNAL_STORAGE,
            ),
            STORAGE_PERMISSION_REQUEST,
        )
    }

    companion object {
        private const val STORAGE_PERMISSION_REQUEST = 1001
    }
}
