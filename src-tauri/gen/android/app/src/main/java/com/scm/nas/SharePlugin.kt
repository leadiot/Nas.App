package com.scm.nas

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.webkit.MimeTypeMap
import androidx.core.content.FileProvider
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.Plugin
import java.io.File

@InvokeArg
class ShareTextArgs {
    var title: String = ""
    var text: String = ""
}

@InvokeArg
class ShareFileArgs {
    var title: String = ""
    var path: String = ""
}

/**
 * 系统分享桥：拉起 Android / HarmonyOS 系统分享面板。
 *
 * 文本模式用于分享局域网访问链接（携带次数、有效期与撤销管控）；
 * 文件模式由 FileProvider 暴露已缓存的远端文件，避免把服务端鉴权令牌交给第三方应用。
 * Manifest 已声明 ${applicationId}.fileprovider，file_paths.xml 的 cache-path 覆盖缓存目录。
 */
@TauriPlugin
class SharePlugin(private val activity: Activity) : Plugin(activity) {
    @Command
    fun shareText(invoke: Invoke) {
        val args = invoke.parseArgs(ShareTextArgs::class.java)
        if (args.text.isBlank()) {
            invoke.reject("Share text is missing")
            return
        }
        val intent = Intent(Intent.ACTION_SEND).apply {
            type = "text/plain"
            putExtra(Intent.EXTRA_SUBJECT, args.title)
            putExtra(Intent.EXTRA_TEXT, args.text)
        }
        launchChooser(intent, args.title, invoke)
    }

    @Command
    fun shareFile(invoke: Invoke) {
        val args = invoke.parseArgs(ShareFileArgs::class.java)
        val file = File(args.path)
        if (!file.exists() || !file.isFile) {
            invoke.reject("Share file not found")
            return
        }
        val mime = MimeTypeMap.getSingleton()
            .getMimeTypeFromExtension(file.extension.lowercase())
            ?: "application/octet-stream"
        val uri: Uri = try {
            exposeFile(file)
        } catch (error: Exception) {
            invoke.reject(error.message ?: "Unable to expose share file")
            return
        }
        val intent = Intent(Intent.ACTION_SEND).apply {
            type = mime
            putExtra(Intent.EXTRA_STREAM, uri)
            putExtra(Intent.EXTRA_SUBJECT, args.title)
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }
        launchChooser(intent, args.title, invoke)
    }

    /** 文件不在 file_paths.xml 允许目录（如应用私有目录）时，复制到 cache 后再暴露。 */
    private fun exposeFile(file: File): Uri {
        val authority = "${activity.packageName}.fileprovider"
        return try {
            FileProvider.getUriForFile(activity, authority, file)
        } catch (_: IllegalArgumentException) {
            val dir = File(activity.cacheDir, "share")
            dir.mkdirs()
            val cacheFile = File(dir, "${System.currentTimeMillis()}_${file.name}")
            file.copyTo(cacheFile, overwrite = true)
            FileProvider.getUriForFile(activity, authority, cacheFile)
        }
    }

    private fun launchChooser(intent: Intent, title: String, invoke: Invoke) {
        val chooser = Intent.createChooser(intent, title)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        try {
            activity.startActivity(chooser)
            invoke.resolve()
        } catch (error: Exception) {
            invoke.reject(error.message ?: "Unable to start share sheet")
        }
    }
}
