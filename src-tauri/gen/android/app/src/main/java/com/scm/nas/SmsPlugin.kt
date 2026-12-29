package com.scm.nas

import android.Manifest
import android.app.Activity
import android.content.ContentValues
import android.content.pm.PackageManager
import android.database.Cursor
import android.os.Build
import android.provider.Telephony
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
import org.json.JSONArray
import org.json.JSONObject

@InvokeArg
class ExportSmsArgs {
    var items: String = "[]"
}

// WRITE_SMS 未开放到公开 SDK，只能用全限定字符串
private const val WRITE_SMS_PERMISSION = "android.permission.WRITE_SMS"

// 部分厂商的短信视图缺少 creator/priority 扩展列，查询需逐级回退。
private val SMS_COLUMNS_FULL = arrayOf(
    Telephony.Sms._ID,
    Telephony.Sms.ADDRESS,
    Telephony.Sms.BODY,
    Telephony.Sms.DATE,
    Telephony.Sms.DATE_SENT,
    Telephony.Sms.TYPE,
    Telephony.Sms.PERSON,
    Telephony.Sms.THREAD_ID,
    Telephony.Sms.PROTOCOL,
    Telephony.Sms.READ,
    Telephony.Sms.STATUS,
    Telephony.Sms.SEEN,
    Telephony.Sms.SUBJECT,
    Telephony.Sms.SERVICE_CENTER,
    Telephony.Sms.LOCKED,
    Telephony.Sms.ERROR_CODE,
    "creator",
    "priority",
    Telephony.Sms.REPLY_PATH_PRESENT,
)

private val SMS_COLUMNS_STANDARD = arrayOf(
    Telephony.Sms._ID,
    Telephony.Sms.ADDRESS,
    Telephony.Sms.BODY,
    Telephony.Sms.DATE,
    Telephony.Sms.DATE_SENT,
    Telephony.Sms.TYPE,
    Telephony.Sms.PERSON,
    Telephony.Sms.THREAD_ID,
    Telephony.Sms.PROTOCOL,
    Telephony.Sms.READ,
    Telephony.Sms.STATUS,
    Telephony.Sms.SEEN,
    Telephony.Sms.SUBJECT,
    Telephony.Sms.SERVICE_CENTER,
    Telephony.Sms.LOCKED,
    Telephony.Sms.ERROR_CODE,
    Telephony.Sms.REPLY_PATH_PRESENT,
)

private val SMS_COLUMNS_MINIMAL = arrayOf(
    Telephony.Sms._ID,
    Telephony.Sms.ADDRESS,
    Telephony.Sms.BODY,
    Telephony.Sms.DATE,
    Telephony.Sms.TYPE,
)

private val SMS_COLUMN_SETS = listOf(SMS_COLUMNS_FULL, SMS_COLUMNS_STANDARD, SMS_COLUMNS_MINIMAL)

@TauriPlugin(
    permissions = [
        Permission(
            strings = [Manifest.permission.READ_SMS],
            alias = "smsRead",
        ),
        Permission(
            strings = [WRITE_SMS_PERMISSION],
            alias = "smsWrite",
        ),
    ],
)
class SmsPlugin(private val activity: Activity) : Plugin(activity) {
    private val resolver
        get() = activity.contentResolver

    @Command
    fun importMessages(invoke: Invoke) {
        if (!hasPermission(Manifest.permission.READ_SMS)) {
            requestPermissionForAlias("smsRead", invoke, "smsReadCallback")
            return
        }
        performImport(invoke)
    }

    @PermissionCallback
    fun smsReadCallback(invoke: Invoke) {
        if (!hasPermission(Manifest.permission.READ_SMS)) {
            invoke.reject("用户未授予短信读取权限，无法导入短信")
            return
        }
        performImport(invoke)
    }

    @Command
    fun exportMessages(invoke: Invoke) {
        if (!hasPermission(WRITE_SMS_PERMISSION)) {
            requestPermissionForAlias("smsWrite", invoke, "smsWriteCallback")
            return
        }
        performExport(invoke)
    }

    @PermissionCallback
    fun smsWriteCallback(invoke: Invoke) {
        if (!hasPermission(WRITE_SMS_PERMISSION)) {
            invoke.reject("用户未授予短信写入权限，无法导出短信")
            return
        }
        performExport(invoke)
    }

    private fun hasPermission(permission: String): Boolean {
        return ContextCompat.checkSelfPermission(activity, permission) ==
            PackageManager.PERMISSION_GRANTED
    }

    private fun performImport(invoke: Invoke) {
        try {
            val items = JSArray()
            val cursor = queryMessages()

            cursor?.use {
                val idColumn = it.getColumnIndex(Telephony.Sms._ID)
                while (it.moveToNext()) {
                    val item = JSObject()
                    item.put("sourceId", it.text(idColumn))
                    item.put("address", it.text(it.getColumnIndex(Telephony.Sms.ADDRESS)))
                    item.put("body", it.text(it.getColumnIndex(Telephony.Sms.BODY)))
                    item.put("date", it.number(it.getColumnIndex(Telephony.Sms.DATE)))
                    item.put("type", it.number(it.getColumnIndex(Telephony.Sms.TYPE)).toInt())
                    item.put("person", it.text(it.getColumnIndex(Telephony.Sms.PERSON)))
                    item.put("threadId", it.text(it.getColumnIndex(Telephony.Sms.THREAD_ID)))
                    item.put("protocol", it.number(it.getColumnIndex(Telephony.Sms.PROTOCOL)).toInt())
                    item.put("read", it.number(it.getColumnIndex(Telephony.Sms.READ)).toInt())
                    item.put("status", it.number(it.getColumnIndex(Telephony.Sms.STATUS)).toInt())
                    item.put("seen", it.number(it.getColumnIndex(Telephony.Sms.SEEN)).toInt())
                    item.put("subject", it.text(it.getColumnIndex(Telephony.Sms.SUBJECT)))
                    item.put(
                        "serviceCenter",
                        it.text(it.getColumnIndex(Telephony.Sms.SERVICE_CENTER)),
                    )
                    item.put("locked", it.number(it.getColumnIndex(Telephony.Sms.LOCKED)).toInt())
                    item.put(
                        "errorCode",
                        it.number(it.getColumnIndex(Telephony.Sms.ERROR_CODE)).toInt(),
                    )
                    item.put("dateSent", it.number(it.getColumnIndex(Telephony.Sms.DATE_SENT)))
                    item.put("creator", it.text(it.getColumnIndex("creator")))
                    item.put("priority", it.number(it.getColumnIndex("priority")).toInt())
                    item.put(
                        "replyPathPresent",
                        it.text(it.getColumnIndex(Telephony.Sms.REPLY_PATH_PRESENT)),
                    )
                    item.put("deliveryDate", 0)
                    item.put("lockedAs", 0)
                    item.put("source", Build.MANUFACTURER)
                    items.put(item)
                }
            }

            val result = JSObject()
            result.put("items", items)
            invoke.resolveObject(result)
        } catch (error: SecurityException) {
            invoke.reject("缺少短信读取权限：${error.message}")
        } catch (error: Exception) {
            invoke.reject("读取系统短信失败：${error.message}")
        }
    }

    /**
     * 按完整列、标准列依次查询；缺少扩展列时自动降级，避免整次读取失败。
     */
    private fun queryMessages(): Cursor? {
        for (columns in SMS_COLUMN_SETS) {
            try {
                val cursor = resolver.query(
                    Telephony.Sms.CONTENT_URI,
                    columns,
                    null,
                    null,
                    "${Telephony.Sms.DATE} DESC",
                )
                if (cursor != null) {
                    return cursor
                }
            } catch (error: Exception) {
                // 该列集合不被当前厂商短信库支持，换下一组重试。
            }
        }
        return null
    }

    private fun performExport(invoke: Invoke) {
        try {
            val args = invoke.parseArgs(ExportSmsArgs::class.java)
            val items = JSONArray(args.items)
            var count = 0
            for (index in 0 until items.length()) {
                val value = items.opt(index)
                if (value !is JSONObject) {
                    continue
                }
                if (exportMessage(value)) {
                    count += 1
                }
            }
            val result = JSObject()
            result.put("count", count)
            invoke.resolveObject(result)
        } catch (error: SecurityException) {
            invoke.reject("缺少短信写入权限：${error.message}")
        } catch (error: Exception) {
            invoke.reject("写入系统短信失败：${error.message}")
        }
    }

    /**
     * 写入单条短信到系统短信库；thread_id 等只读列由系统维护，不写入。
     */
    private fun exportMessage(message: JSONObject): Boolean {
        return try {
            val values = ContentValues()
            val address = jsonString(message, "address")
            if (address.isNotEmpty()) {
                values.put(Telephony.Sms.ADDRESS, address)
            }
            val body = jsonString(message, "body")
            if (body.isNotEmpty()) {
                values.put(Telephony.Sms.BODY, body)
            }
            val date = jsonLong(message, "date")
            if (date > 0) {
                values.put(Telephony.Sms.DATE, date)
            }
            val type = jsonInt(message, "type")
            if (type >= 1 && type <= 6) {
                values.put(Telephony.Sms.TYPE, type)
            }
            val person = jsonString(message, "person")
            if (person.isNotEmpty()) {
                values.put(Telephony.Sms.PERSON, person)
            }
            val protocol = jsonInt(message, "protocol")
            if (protocol >= 0) {
                values.put(Telephony.Sms.PROTOCOL, protocol)
            }
            val read = jsonInt(message, "read")
            if (read >= 0) {
                values.put(Telephony.Sms.READ, read)
            }
            val status = jsonInt(message, "status")
            if (status >= -1) {
                values.put(Telephony.Sms.STATUS, status)
            }
            val seen = jsonInt(message, "seen")
            if (seen >= 0) {
                values.put(Telephony.Sms.SEEN, seen)
            }
            val subject = jsonString(message, "subject")
            if (subject.isNotEmpty()) {
                values.put(Telephony.Sms.SUBJECT, subject)
            }
            val serviceCenter = jsonString(message, "serviceCenter")
            if (serviceCenter.isNotEmpty()) {
                values.put(Telephony.Sms.SERVICE_CENTER, serviceCenter)
            }
            val locked = jsonInt(message, "locked")
            if (locked >= 0) {
                values.put(Telephony.Sms.LOCKED, locked)
            }
            val errorCode = jsonInt(message, "errorCode")
            if (errorCode >= 0) {
                values.put(Telephony.Sms.ERROR_CODE, errorCode)
            }
            val dateSent = jsonLong(message, "dateSent")
            if (dateSent > 0) {
                values.put(Telephony.Sms.DATE_SENT, dateSent)
            }

            resolver.insert(Telephony.Sms.CONTENT_URI, values) != null
        } catch (error: Exception) {
            false
        }
    }

    private fun jsonString(item: JSONObject, key: String): String {
        if (!item.has(key) || item.isNull(key)) {
            return ""
        }
        return item.optString(key, "")
    }

    private fun jsonLong(item: JSONObject, key: String): Long {
        if (!item.has(key) || item.isNull(key)) {
            return 0
        }
        return item.optLong(key, 0)
    }

    private fun jsonInt(item: JSONObject, key: String): Int {
        if (!item.has(key) || item.isNull(key)) {
            return 0
        }
        return item.optInt(key, 0)
    }

    private fun Cursor.text(column: Int): String {
        return if (column < 0 || isNull(column)) "" else getString(column) ?: ""
    }

    private fun Cursor.number(column: Int): Long {
        return if (column < 0 || isNull(column)) 0 else getLong(column)
    }
}
