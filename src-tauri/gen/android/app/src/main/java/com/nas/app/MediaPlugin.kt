package com.scm.nas

import android.Manifest
import android.app.Activity
import android.content.pm.PackageManager
import android.database.ContentObserver
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.provider.MediaStore
import androidx.core.content.ContextCompat
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.Permission
import app.tauri.annotation.PermissionCallback
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSArray
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.io.File

@InvokeArg
class VolumeArgs {
    var volume: String = "external_primary"
}

@InvokeArg
class QueryArgs {
    var volume: String = "external_primary"
    /** delta：水位线增量；reconcile：全量校准翻页。 */
    var mode: String = "delta"
    var maxId: Long = 0
    var maxModified: Long = 0
    var afterId: Long = 0
    var limit: Int = 500
}

@InvokeArg
class ExportArgs {
    var uri: String = ""
    var dest: String = ""
}

/**
 * 相册备份桥：向 Rust 暴露 MediaStore 查询、变更哨兵与原图导出。
 *
 * 图片与视频的 _id 属于不同的 id 空间，统一编码为 rawId * 10 + mediaType，
 * 保证 Rust 侧的 nas_media_item 主键唯一，同时仍可反推出原始 _id 用于翻页。
 */
@TauriPlugin(
    permissions = [
        Permission(
            strings = [
                Manifest.permission.READ_MEDIA_IMAGES,
                Manifest.permission.READ_MEDIA_VIDEO,
            ],
            alias = "media",
        ),
        Permission(
            strings = [Manifest.permission.READ_EXTERNAL_STORAGE],
            alias = "storage",
        ),
    ],
)
class MediaPlugin(private val activity: Activity) : Plugin(activity) {
    companion object {
        private const val TYPE_IMAGE = 1
        private const val TYPE_VIDEO = 2
    }

    @Volatile
    private var dirty = false

    @Volatile
    private var selfDirty = false

    private var observer: ContentObserver? = null

    private val resolver
        get() = activity.contentResolver

    @Command
    fun hasAccess(invoke: Invoke) {
        invoke.resolveObject(accessState())
    }

    /** 申请相册权限；Android 13 起按媒体类型，12 及以下回退存储权限。 */
    @Command
    fun requestAccess(invoke: Invoke) {
        if (fullAccess() || partialAccess()) {
            invoke.resolveObject(accessState())
            return
        }
        val alias = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            "media"
        } else {
            "storage"
        }
        requestPermissionForAlias(alias, invoke, "accessCallback")
    }

    /** 权限对话框关闭后统一返回当前可备份范围，由前端决定提示文案。 */
    @PermissionCallback
    fun accessCallback(invoke: Invoke) {
        invoke.resolveObject(accessState())
    }

    private fun accessState(): JSObject {
        val result = JSObject()
        result.put("granted", fullAccess() || partialAccess())
        result.put("partial", partialAccess())
        result.put("total", 0)
        return result
    }

    private fun fullAccess(): Boolean {
        val permission = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            Manifest.permission.READ_MEDIA_IMAGES
        } else {
            Manifest.permission.READ_EXTERNAL_STORAGE
        }
        return ContextCompat.checkSelfPermission(activity, permission) ==
            PackageManager.PERMISSION_GRANTED
    }

    /** 注册相册变更监听；事件只置脏，真正的数据以 Rust 的水位线查询为准。 */
    @Command
    fun watch(invoke: Invoke) {
        if (observer == null) {
            val created = object : ContentObserver(Handler(Looper.getMainLooper())) {
                override fun onChange(selfChange: Boolean) {
                    dirty = true
                    selfDirty = selfDirty || selfChange
                }
            }
            resolver.registerContentObserver(
                MediaStore.Images.Media.EXTERNAL_CONTENT_URI, true, created
            )
            resolver.registerContentObserver(
                MediaStore.Video.Media.EXTERNAL_CONTENT_URI, true, created
            )
            observer = created
        }
        invoke.resolve()
    }

    @Command
    fun unwatch(invoke: Invoke) {
        observer?.let { resolver.unregisterContentObserver(it) }
        observer = null
        invoke.resolve()
    }

    /** 读取并清除脏标记；进程被杀后观察者会消失，Rust 仍靠 generation 兜底。 */
    @Command
    fun takeDirty(invoke: Invoke) {
        val result = JSObject()
        result.put("dirty", dirty)
        result.put("selfChange", selfDirty)
        dirty = false
        selfDirty = false
        invoke.resolveObject(result)
    }

    /** MediaStore 的变更计数器：任意媒体增删改都会递增，是最可靠的廉价哨兵。 */
    @Command
    fun generation(invoke: Invoke) {
        val args = invoke.parseArgs(VolumeArgs::class.java)
        val result = JSObject()
        val value = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            MediaStore.getGeneration(activity, volumeName(args.volume))
        } else {
            0L
        }
        result.put("generation", value)
        invoke.resolveObject(result)
    }

    @Command
    fun query(invoke: Invoke) {
        try {
            val args = invoke.parseArgs(QueryArgs::class.java)
            val items = queryMedia(args)
            val result = JSObject()
            val array = JSArray()
            for (item in items) {
                array.put(item)
            }
            result.put("items", array)
            result.put("partialAccess", partialAccess())
            invoke.resolveObject(result)
        } catch (error: SecurityException) {
            invoke.reject("缺少相册访问权限：${error.message}")
        } catch (error: Exception) {
            invoke.reject("读取相册失败：${error.message}")
        }
    }

    /**
     * 导出原图。必须 setRequireOriginal，否则 Android 11+ 读取其他应用创建的
     * HEIC 等媒体时可能返回转码后的副本，备份的就不是原图。
     */
    @Command
    fun export(invoke: Invoke) {
        try {
            val args = invoke.parseArgs(ExportArgs::class.java)
            val target = File(args.dest)
            target.parentFile?.mkdirs()
            val source = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                MediaStore.setRequireOriginal(Uri.parse(args.uri))
            } else {
                Uri.parse(args.uri)
            }
            val size = resolver.openInputStream(source).use { input ->
                if (input == null) {
                    throw IllegalStateException("无法打开媒体：${args.uri}")
                }
                target.outputStream().use { output -> input.copyTo(output) }
            }
            val result = JSObject()
            result.put("size", size)
            result.put("path", target.absolutePath)
            invoke.resolveObject(result)
        } catch (error: Exception) {
            invoke.reject("导出原图失败：${error.message}")
        }
    }

    private fun volumeName(volume: String): String {
        return if (volume.isBlank() || volume == "external_primary") {
            MediaStore.VOLUME_EXTERNAL_PRIMARY
        } else {
            volume
        }
    }

    /** Android 14 允许只授权选中的照片，此时消失的行不能当作删除上报。 */
    private fun partialAccess(): Boolean {
        if (Build.VERSION.SDK_INT < 34) {
            return false
        }
        val partial = ContextCompat.checkSelfPermission(
            activity, Manifest.permission.READ_MEDIA_VISUAL_USER_SELECTED
        ) == PackageManager.PERMISSION_GRANTED
        val full = ContextCompat.checkSelfPermission(
            activity, Manifest.permission.READ_MEDIA_IMAGES
        ) == PackageManager.PERMISSION_GRANTED
        return partial && !full
    }

    private fun queryMedia(args: QueryArgs): List<JSObject> {
        val limit = args.limit.coerceIn(1, 1000)
        val result = mutableListOf<JSObject>()
        for (type in intArrayOf(TYPE_IMAGE, TYPE_VIDEO)) {
            result += queryCollection(args, type, limit)
        }
        // 两个集合按编码 id 归并排序，翻页时才能用 after_id 稳定推进。
        return result.sortedBy { it.getLong("mediaId") }.take(limit)
    }

    private fun queryCollection(args: QueryArgs, type: Int, limit: Int): List<JSObject> {
        val collection = if (type == TYPE_IMAGE) {
            MediaStore.Images.Media.EXTERNAL_CONTENT_URI
        } else {
            MediaStore.Video.Media.EXTERNAL_CONTENT_URI
        }
        val projection = mutableListOf(
            MediaStore.MediaColumns._ID,
            MediaStore.MediaColumns.DISPLAY_NAME,
            MediaStore.MediaColumns.SIZE,
            MediaStore.MediaColumns.DATE_MODIFIED,
        )
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            projection += MediaStore.MediaColumns.RELATIVE_PATH
        }

        // SQL 条件取宽松下界，精确的水位线判断在内存里按编码 id 完成。
        val selection: String?
        val selectionArgs: Array<String>?
        val boundary: Long
        if (args.mode == "reconcile") {
            boundary = args.afterId / 10
            selection = "${MediaStore.MediaColumns._ID} > ?"
            selectionArgs = arrayOf(boundary.toString())
        } else {
            boundary = args.maxId / 10
            selection = "${MediaStore.MediaColumns._ID} > ? OR " +
                "${MediaStore.MediaColumns.DATE_MODIFIED} >= ?"
            selectionArgs = arrayOf(
                boundary.toString(),
                (args.maxModified - 1).coerceAtLeast(0).toString(),
            )
        }

        val items = mutableListOf<JSObject>()
        val cursor = resolver.query(
            collection,
            projection.toTypedArray(),
            selection,
            selectionArgs,
            "${MediaStore.MediaColumns._ID} ASC",
        ) ?: return items

        cursor.use {
            val idColumn = it.getColumnIndexOrThrow(MediaStore.MediaColumns._ID)
            val nameColumn = it.getColumnIndexOrThrow(MediaStore.MediaColumns.DISPLAY_NAME)
            val sizeColumn = it.getColumnIndexOrThrow(MediaStore.MediaColumns.SIZE)
            val modifiedColumn = it.getColumnIndexOrThrow(MediaStore.MediaColumns.DATE_MODIFIED)
            val relativeColumn = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                it.getColumnIndexOrThrow(MediaStore.MediaColumns.RELATIVE_PATH)
            } else {
                -1
            }

            while (it.moveToNext()) {
                val rawId = it.getLong(idColumn)
                val mediaId = rawId * 10 + type
                val modified = it.getLong(modifiedColumn)
                val matched = if (args.mode == "reconcile") {
                    mediaId > args.afterId
                } else {
                    mediaId > args.maxId || modified >= args.maxModified - 1
                }
                if (!matched) {
                    continue
                }

                val item = JSObject()
                item.put("mediaId", mediaId)
                item.put("uri", Uri.withAppendedPath(collection, rawId.toString()).toString())
                item.put("displayName", it.getString(nameColumn) ?: "media-$rawId")
                item.put("size", it.getLong(sizeColumn))
                item.put("dateModified", modified)
                item.put("mediaType", type)
                item.put(
                    "relativePath",
                    if (relativeColumn >= 0) it.getString(relativeColumn) ?: "" else "",
                )
                items += item
            }
        }

        return items.take(limit)
    }
}
