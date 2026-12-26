package com.scm.nas

import android.app.Activity
import android.content.Intent
import android.content.pm.PackageInfo
import android.content.pm.PackageManager
import android.content.pm.Signature
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.core.content.FileProvider
import app.tauri.annotation.Command
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.io.File
import java.security.MessageDigest
import java.util.Locale

/**
 * 应用内更新安装桥：把已下载的 APK 交给系统安装器。
 *
 * 普通应用不能静默安装，最终确认必然发生在系统安装界面；这里只负责
 * 检查安装权限、打开授权页，以及用 FileProvider 生成合规的 content Uri。
 */
@TauriPlugin
class UpdaterPlugin(private val activity: Activity) : Plugin(activity) {
    @Command
    fun canInstall(invoke: Invoke) {
        val allowed = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            activity.packageManager.canRequestPackageInstalls()
        } else {
            true
        }
        val result = JSObject()
        result.put("allowed", allowed)
        invoke.resolveObject(result)
    }

    @Command
    fun openInstallSettings(invoke: Invoke) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val uri = Uri.parse("package:${activity.packageName}")
            val intent = Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, uri)
            intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            activity.startActivity(intent)
        }
        invoke.resolve()
    }

    // 安装前校验：签名不一致时 Android 只会笼统报「未安装应用」，这里提前给出明确结论。
    // 合规说明：仅查询本应用自身包信息与签名，不枚举/不读取用户的软件安装列表。
    @Command
    fun verifySignature(invoke: Invoke) {
        val path = invoke.getArgs().getString("path", null)
        if (path.isNullOrBlank()) {
            invoke.reject("APK path is missing")
            return
        }
        val file = File(path)
        if (!file.exists()) {
            invoke.reject("APK file not found")
            return
        }

        val flags = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            PackageManager.GET_SIGNING_CERTIFICATES
        } else {
            @Suppress("DEPRECATION")
            PackageManager.GET_SIGNATURES
        }
        val installed = try {
            activity.packageManager.getPackageInfo(activity.packageName, flags)
        } catch (error: Exception) {
            invoke.reject("Unable to read installed signature: ${error.message}")
            return
        }
        val candidate = activity.packageManager.getPackageArchiveInfo(file.absolutePath, flags)
            ?: run {
                invoke.reject("Unable to parse APK signature")
                return
            }

        val result = JSObject()
        if (candidate.packageName != activity.packageName) {
            result.put("matches", false)
            result.put("reason", "package")
            invoke.resolveObject(result)
            return
        }
        val installedDigests = signatureDigests(installed)
        val candidateDigests = signatureDigests(candidate)
        val matches = installedDigests.isNotEmpty() &&
            candidateDigests.isNotEmpty() &&
            installedDigests.any { candidateDigests.contains(it) }
        result.put("matches", matches)
        if (!matches) result.put("reason", "signature")
        invoke.resolveObject(result)
    }

    private fun signatureDigests(info: PackageInfo): List<String> {
        val signatures: List<Signature> = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            info.signingInfo?.signingCertificateHistory?.toList().orEmpty()
        } else {
            @Suppress("DEPRECATION")
            info.signatures?.toList().orEmpty()
        }
        return signatures.mapNotNull { signature ->
            try {
                MessageDigest.getInstance("SHA-256").digest(signature.toByteArray())
                    .joinToString("") { byte -> "%02x".format(Locale.ROOT, byte) }
            } catch (_: Exception) {
                null
            }
        }
    }

    @Command
    fun install(invoke: Invoke) {
        val path = invoke.getArgs().getString("path", null)
        if (path.isNullOrBlank()) {
            invoke.reject("APK path is missing")
            return
        }
        val file = File(path)
        if (!file.exists()) {
            invoke.reject("APK file not found")
            return
        }
        val uri = FileProvider.getUriForFile(
            activity,
            "${activity.packageName}.fileprovider",
            file,
        )
        val intent = Intent(Intent.ACTION_VIEW).apply {
            setDataAndType(uri, "application/vnd.android.package-archive")
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        try {
            activity.startActivity(intent)
            invoke.resolve()
        } catch (error: Exception) {
            invoke.reject(error.message ?: "Unable to start installer")
        }
    }
}
