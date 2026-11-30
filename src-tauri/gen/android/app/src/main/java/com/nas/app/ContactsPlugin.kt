package com.nas.app

import android.Manifest
import android.app.Activity
import android.content.ContentProviderOperation
import android.content.pm.PackageManager
import android.database.Cursor
import android.provider.ContactsContract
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
import java.util.Locale
import org.json.JSONArray
import org.json.JSONObject

@InvokeArg
class ExportContactsArgs {
    var items: String = "[]"
}

@TauriPlugin(
    permissions = [
        Permission(
            strings = [Manifest.permission.READ_CONTACTS],
            alias = "contactsRead",
        ),
        Permission(
            strings = [Manifest.permission.WRITE_CONTACTS],
            alias = "contactsWrite",
        ),
    ],
)
class ContactsPlugin(private val activity: Activity) : Plugin(activity) {
    private val resolver
        get() = activity.contentResolver

    @Command
    fun importContacts(invoke: Invoke) {
        if (!hasPermission(Manifest.permission.READ_CONTACTS)) {
            requestPermissionForAlias("contactsRead", invoke, "contactsReadCallback")
            return
        }
        performImport(invoke)
    }

    @PermissionCallback
    fun contactsReadCallback(invoke: Invoke) {
        if (!hasPermission(Manifest.permission.READ_CONTACTS)) {
            invoke.reject("用户未授予通讯录读取权限，无法导入联系人")
            return
        }
        performImport(invoke)
    }

    @Command
    fun exportContacts(invoke: Invoke) {
        if (!hasPermission(Manifest.permission.WRITE_CONTACTS)) {
            requestPermissionForAlias("contactsWrite", invoke, "contactsWriteCallback")
            return
        }
        performExport(invoke)
    }

    @PermissionCallback
    fun contactsWriteCallback(invoke: Invoke) {
        if (!hasPermission(Manifest.permission.WRITE_CONTACTS)) {
            invoke.reject("用户未授予通讯录写入权限，无法导出联系人")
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
            val cursor = resolver.query(
                ContactsContract.Contacts.CONTENT_URI,
                arrayOf(
                    ContactsContract.Contacts._ID,
                    ContactsContract.Contacts.DISPLAY_NAME,
                    ContactsContract.Contacts.PHOTO_URI,
                    ContactsContract.Contacts.PHOTO_THUMBNAIL_URI,
                ),
                null,
                null,
                "${ContactsContract.Contacts.DISPLAY_NAME} ASC",
            ) ?: throw IllegalStateException("无法查询系统通讯录")

            cursor.use {
                val idColumn = it.getColumnIndexOrThrow(ContactsContract.Contacts._ID)
                val nameColumn = it.getColumnIndexOrThrow(
                    ContactsContract.Contacts.DISPLAY_NAME
                )
                val photoColumn = it.getColumnIndexOrThrow(ContactsContract.Contacts.PHOTO_URI)
                val thumbnailColumn = it.getColumnIndexOrThrow(
                    ContactsContract.Contacts.PHOTO_THUMBNAIL_URI
                )

                while (it.moveToNext()) {
                    val contactId = it.getLong(idColumn)
                    val item = JSObject()
                    for (key in arrayOf(
                        "firstName",
                        "middleName",
                        "lastName",
                        "namePrefix",
                        "nameSuffix",
                        "nickname",
                        "company",
                        "title",
                        "department",
                        "website",
                        "note",
                    )) {
                        item.put(key, "")
                    }
                    item.put("name", it.text(nameColumn))
                    item.put("photoUri", it.text(photoColumn))
                    item.put("photoThumbUri", it.text(thumbnailColumn))
                    item.put("resId", contactId.toString())
                    item.put("source", contactSource(contactId))

                    val phones = JSArray()
                    val emails = JSArray()
                    val addresses = JSArray()
                    val imAddresses = JSArray()
                    val dates = JSArray()
                    readContactData(contactId, item, phones, emails, addresses, imAddresses, dates)
                    item.put("phones", phones)
                    item.put("emails", emails)
                    item.put("addresses", addresses)
                    item.put("imAddresses", imAddresses)
                    item.put("dates", dates)
                    items.put(item)
                }
            }

            val result = JSObject()
            result.put("items", items)
            invoke.resolveObject(result)
        } catch (error: SecurityException) {
            invoke.reject("缺少通讯录读取权限：${error.message}")
        } catch (error: Exception) {
            invoke.reject("读取系统通讯录失败：${error.message}")
        }
    }

    private fun contactSource(contactId: Long): String {
        resolver.query(
            ContactsContract.RawContacts.CONTENT_URI,
            arrayOf(
                ContactsContract.RawContacts.ACCOUNT_NAME,
                ContactsContract.RawContacts.ACCOUNT_TYPE,
            ),
            "${ContactsContract.RawContacts.CONTACT_ID} = ?",
            arrayOf(contactId.toString()),
            null,
        )?.use { cursor ->
            val accountNameColumn = cursor.getColumnIndexOrThrow(
                ContactsContract.RawContacts.ACCOUNT_NAME
            )
            val accountTypeColumn = cursor.getColumnIndexOrThrow(
                ContactsContract.RawContacts.ACCOUNT_TYPE
            )
            while (cursor.moveToNext()) {
                val accountName = cursor.text(accountNameColumn)
                if (accountName.isNotBlank()) {
                    return accountName
                }
                val accountType = cursor.text(accountTypeColumn)
                if (accountType.isNotBlank()) {
                    return accountType
                }
            }
        }
        return "android"
    }

    private fun readContactData(
        contactId: Long,
        item: JSObject,
        phones: JSArray,
        emails: JSArray,
        addresses: JSArray,
        imAddresses: JSArray,
        dates: JSArray,
    ) {
        resolver.query(
            ContactsContract.Data.CONTENT_URI,
            arrayOf(
                ContactsContract.Data.MIMETYPE,
                ContactsContract.Data.DATA1,
                ContactsContract.Data.DATA2,
                ContactsContract.Data.DATA3,
                ContactsContract.Data.DATA4,
                ContactsContract.Data.DATA5,
                ContactsContract.Data.DATA6,
            ),
            "${ContactsContract.Data.CONTACT_ID} = ?",
            arrayOf(contactId.toString()),
            null,
        )?.use { cursor ->
            val mimeColumn = cursor.getColumnIndexOrThrow(ContactsContract.Data.MIMETYPE)
            val data1 = cursor.getColumnIndexOrThrow(ContactsContract.Data.DATA1)
            val data2 = cursor.getColumnIndexOrThrow(ContactsContract.Data.DATA2)
            val data3 = cursor.getColumnIndexOrThrow(ContactsContract.Data.DATA3)
            val data4 = cursor.getColumnIndexOrThrow(ContactsContract.Data.DATA4)
            val data5 = cursor.getColumnIndexOrThrow(ContactsContract.Data.DATA5)
            val data6 = cursor.getColumnIndexOrThrow(ContactsContract.Data.DATA6)

            while (cursor.moveToNext()) {
                when (cursor.text(mimeColumn)) {
                    ContactsContract.CommonDataKinds.StructuredName.CONTENT_ITEM_TYPE -> {
                        putText(item, "firstName", cursor.text(data2))
                        putText(item, "middleName", cursor.text(data5))
                        putText(item, "lastName", cursor.text(data3))
                        putText(item, "namePrefix", cursor.text(data4))
                        putText(item, "nameSuffix", cursor.text(data6))
                    }
                    ContactsContract.CommonDataKinds.Organization.CONTENT_ITEM_TYPE -> {
                        putText(item, "company", cursor.text(data1))
                        putText(item, "title", cursor.text(data4))
                        putText(item, "department", cursor.text(data5))
                    }
                    ContactsContract.CommonDataKinds.Phone.CONTENT_ITEM_TYPE -> {
                        val value = cursor.text(data1)
                        if (value.isNotBlank()) {
                            phones.put(nativeValue("phone", value, phoneType(cursor.getInt(data2))))
                        }
                    }
                    ContactsContract.CommonDataKinds.Email.CONTENT_ITEM_TYPE -> {
                        val value = cursor.text(data1)
                        if (value.isNotBlank()) {
                            emails.put(nativeValue("email", value, emailType(cursor.getInt(data2))))
                        }
                    }
                    ContactsContract.CommonDataKinds.StructuredPostal.CONTENT_ITEM_TYPE -> {
                        val value = cursor.text(data1)
                        if (value.isNotBlank()) {
                            addresses.put(
                                nativeValue("address", value, postalType(cursor.getInt(data2)))
                            )
                        }
                    }
                    ContactsContract.CommonDataKinds.Website.CONTENT_ITEM_TYPE -> {
                        putText(item, "website", cursor.text(data1))
                    }
                    ContactsContract.CommonDataKinds.Note.CONTENT_ITEM_TYPE -> {
                        putText(item, "note", cursor.text(data1))
                    }
                    ContactsContract.CommonDataKinds.Nickname.CONTENT_ITEM_TYPE -> {
                        putText(item, "nickname", cursor.text(data1))
                    }
                    ContactsContract.CommonDataKinds.Im.CONTENT_ITEM_TYPE -> {
                        val value = cursor.text(data1)
                        if (value.isNotBlank()) {
                            imAddresses.put(
                                nativeValue(
                                    "imaddress",
                                    value,
                                    imType(cursor.getInt(data2), cursor.text(data3)),
                                )
                            )
                        }
                    }
                    ContactsContract.CommonDataKinds.Event.CONTENT_ITEM_TYPE -> {
                        val value = cursor.text(data1)
                        if (value.isNotBlank()) {
                            dates.put(
                                nativeValue(
                                    "date",
                                    value,
                                    eventType(cursor.getInt(data2), cursor.text(data3)),
                                )
                            )
                        }
                    }
                }
            }
        }
    }

    private fun nativeValue(key: String, value: String, type: String): JSObject {
        val result = JSObject()
        result.put(key, value)
        result.put("type", type)
        return result
    }

    private fun putText(target: JSObject, key: String, value: String) {
        if (value.isNotBlank()) {
            target.put(key, value)
        }
    }

    private fun phoneType(type: Int): String {
        return when (type) {
            ContactsContract.CommonDataKinds.Phone.TYPE_MOBILE -> "MOBILE"
            ContactsContract.CommonDataKinds.Phone.TYPE_WORK -> "WORK"
            ContactsContract.CommonDataKinds.Phone.TYPE_HOME -> "HOME"
            ContactsContract.CommonDataKinds.Phone.TYPE_FAX_WORK -> "WORK_FAX"
            ContactsContract.CommonDataKinds.Phone.TYPE_FAX_HOME -> "HOME_FAX"
            else -> "OTHER"
        }
    }

    private fun emailType(type: Int): String {
        return when (type) {
            ContactsContract.CommonDataKinds.Email.TYPE_MOBILE -> "MOBILE"
            ContactsContract.CommonDataKinds.Email.TYPE_WORK -> "WORK"
            ContactsContract.CommonDataKinds.Email.TYPE_HOME -> "HOME"
            else -> "OTHER"
        }
    }

    private fun postalType(type: Int): String {
        return when (type) {
            ContactsContract.CommonDataKinds.StructuredPostal.TYPE_WORK -> "WORK"
            ContactsContract.CommonDataKinds.StructuredPostal.TYPE_HOME -> "HOME"
            else -> "OTHER"
        }
    }

    private fun imType(protocol: Int, customProtocol: String): String {
        if (protocol == ContactsContract.CommonDataKinds.Im.PROTOCOL_QQ) {
            return "QQ"
        }
        val custom = customProtocol.uppercase(Locale.ROOT)
        return when {
            custom.contains("WECHAT") || custom.contains("微信") -> "WECHAT"
            custom.contains("WEIBO") || custom.contains("微博") -> "WEIBO"
            custom.contains("QQ") -> "QQ"
            else -> "OTHER"
        }
    }

    private fun eventType(type: Int, label: String): String {
        return when {
            type == ContactsContract.CommonDataKinds.Event.TYPE_BIRTHDAY -> "BIRTHDAY"
            type == ContactsContract.CommonDataKinds.Event.TYPE_ANNIVERSARY -> "ANNIVERSARY"
            type == ContactsContract.CommonDataKinds.Event.TYPE_CUSTOM &&
                label.equals("LUNAR_BIRTHDAY", ignoreCase = true) -> "LUNAR_BIRTHDAY"
            else -> "OTHER"
        }
    }

    private fun performExport(invoke: Invoke) {
        try {
            val args = invoke.parseArgs(ExportContactsArgs::class.java)
            val items = JSONArray(args.items)
            var count = 0
            for (index in 0 until items.length()) {
                val value = items.opt(index)
                if (value !is JSONObject) {
                    continue
                }
                exportContact(value)
                count += 1
            }
            val result = JSObject()
            result.put("count", count)
            invoke.resolveObject(result)
        } catch (error: SecurityException) {
            invoke.reject("缺少通讯录写入权限：${error.message}")
        } catch (error: Exception) {
            invoke.reject("写入系统通讯录失败：${error.message}")
        }
    }

    private fun exportContact(contact: JSONObject) {
        val operations = arrayListOf<ContentProviderOperation>()
        operations.add(
            ContentProviderOperation.newInsert(ContactsContract.RawContacts.CONTENT_URI)
                .withValue(ContactsContract.RawContacts.ACCOUNT_NAME, null)
                .withValue(ContactsContract.RawContacts.ACCOUNT_TYPE, null)
                .build()
        )
        addStructuredName(operations, contact)
        addOrganization(operations, contact)
        addSingleValue(
            operations,
            ContactsContract.CommonDataKinds.Website.CONTENT_ITEM_TYPE,
            ContactsContract.CommonDataKinds.Website.URL,
            jsonString(contact, "website"),
        )
        addSingleValue(
            operations,
            ContactsContract.CommonDataKinds.Note.CONTENT_ITEM_TYPE,
            ContactsContract.CommonDataKinds.Note.NOTE,
            jsonString(contact, "note"),
        )
        addSingleValue(
            operations,
            ContactsContract.CommonDataKinds.Nickname.CONTENT_ITEM_TYPE,
            ContactsContract.CommonDataKinds.Nickname.NAME,
            jsonString(contact, "nickname"),
        )
        addPhones(operations, contact.optJSONArray("phones"))
        addEmails(operations, contact.optJSONArray("emails"))
        addAddresses(operations, contact.optJSONArray("addresses"))
        addImAddresses(operations, contact.optJSONArray("imAddresses"))
        addDates(operations, contact.optJSONArray("dates"))
        resolver.applyBatch(ContactsContract.AUTHORITY, operations)
    }

    private fun newDataBuilder(mimeType: String): ContentProviderOperation.Builder {
        return ContentProviderOperation.newInsert(ContactsContract.Data.CONTENT_URI)
            .withValueBackReference(ContactsContract.Data.RAW_CONTACT_ID, 0)
            .withValue(ContactsContract.Data.MIMETYPE, mimeType)
    }

    private fun addStructuredName(
        operations: ArrayList<ContentProviderOperation>,
        contact: JSONObject,
    ) {
        val fields = arrayOf(
            ContactsContract.CommonDataKinds.StructuredName.DISPLAY_NAME to
                jsonString(contact, "name"),
            ContactsContract.CommonDataKinds.StructuredName.GIVEN_NAME to
                jsonString(contact, "firstName"),
            ContactsContract.CommonDataKinds.StructuredName.MIDDLE_NAME to
                jsonString(contact, "middleName"),
            ContactsContract.CommonDataKinds.StructuredName.FAMILY_NAME to
                jsonString(contact, "lastName"),
            ContactsContract.CommonDataKinds.StructuredName.PREFIX to
                jsonString(contact, "namePrefix"),
            ContactsContract.CommonDataKinds.StructuredName.SUFFIX to
                jsonString(contact, "nameSuffix"),
        )
        if (fields.none { it.second.isNotBlank() }) {
            return
        }
        var builder = newDataBuilder(
            ContactsContract.CommonDataKinds.StructuredName.CONTENT_ITEM_TYPE
        )
        for ((key, value) in fields) {
            if (value.isNotBlank()) {
                builder = builder.withValue(key, value)
            }
        }
        operations.add(builder.build())
    }

    private fun addOrganization(
        operations: ArrayList<ContentProviderOperation>,
        contact: JSONObject,
    ) {
        val fields = arrayOf(
            ContactsContract.CommonDataKinds.Organization.COMPANY to
                jsonString(contact, "company"),
            ContactsContract.CommonDataKinds.Organization.TITLE to
                jsonString(contact, "title"),
            ContactsContract.CommonDataKinds.Organization.DEPARTMENT to
                jsonString(contact, "department"),
        )
        if (fields.none { it.second.isNotBlank() }) {
            return
        }
        var builder = newDataBuilder(ContactsContract.CommonDataKinds.Organization.CONTENT_ITEM_TYPE)
        for ((key, value) in fields) {
            if (value.isNotBlank()) {
                builder = builder.withValue(key, value)
            }
        }
        operations.add(builder.build())
    }

    private fun addSingleValue(
        operations: ArrayList<ContentProviderOperation>,
        mimeType: String,
        key: String,
        value: String,
    ) {
        if (value.isBlank()) {
            return
        }
        operations.add(newDataBuilder(mimeType).withValue(key, value).build())
    }

    private fun addPhones(
        operations: ArrayList<ContentProviderOperation>,
        items: JSONArray?,
    ) {
        val array = items ?: return
        for (index in 0 until array.length()) {
            val item = array.optJSONObject(index) ?: continue
            val value = jsonString(item, "phone")
            if (value.isBlank()) {
                continue
            }
            val type = when (jsonString(item, "type").uppercase(Locale.ROOT)) {
                "MOBILE" -> ContactsContract.CommonDataKinds.Phone.TYPE_MOBILE
                "WORK" -> ContactsContract.CommonDataKinds.Phone.TYPE_WORK
                "HOME" -> ContactsContract.CommonDataKinds.Phone.TYPE_HOME
                "WORK_FAX" -> ContactsContract.CommonDataKinds.Phone.TYPE_FAX_WORK
                "HOME_FAX" -> ContactsContract.CommonDataKinds.Phone.TYPE_FAX_HOME
                else -> ContactsContract.CommonDataKinds.Phone.TYPE_OTHER
            }
            operations.add(
                newDataBuilder(ContactsContract.CommonDataKinds.Phone.CONTENT_ITEM_TYPE)
                    .withValue(ContactsContract.CommonDataKinds.Phone.NUMBER, value)
                    .withValue(ContactsContract.CommonDataKinds.Phone.TYPE, type)
                    .build()
            )
        }
    }

    private fun addEmails(
        operations: ArrayList<ContentProviderOperation>,
        items: JSONArray?,
    ) {
        val array = items ?: return
        for (index in 0 until array.length()) {
            val item = array.optJSONObject(index) ?: continue
            val value = jsonString(item, "email")
            if (value.isBlank()) {
                continue
            }
            val type = when (jsonString(item, "type").uppercase(Locale.ROOT)) {
                "MOBILE" -> ContactsContract.CommonDataKinds.Email.TYPE_MOBILE
                "WORK" -> ContactsContract.CommonDataKinds.Email.TYPE_WORK
                "HOME" -> ContactsContract.CommonDataKinds.Email.TYPE_HOME
                else -> ContactsContract.CommonDataKinds.Email.TYPE_OTHER
            }
            operations.add(
                newDataBuilder(ContactsContract.CommonDataKinds.Email.CONTENT_ITEM_TYPE)
                    .withValue(ContactsContract.CommonDataKinds.Email.ADDRESS, value)
                    .withValue(ContactsContract.CommonDataKinds.Email.TYPE, type)
                    .build()
            )
        }
    }

    private fun addAddresses(
        operations: ArrayList<ContentProviderOperation>,
        items: JSONArray?,
    ) {
        val array = items ?: return
        for (index in 0 until array.length()) {
            val item = array.optJSONObject(index) ?: continue
            val value = jsonString(item, "address")
            if (value.isBlank()) {
                continue
            }
            val type = when (jsonString(item, "type").uppercase(Locale.ROOT)) {
                "WORK" -> ContactsContract.CommonDataKinds.StructuredPostal.TYPE_WORK
                "HOME" -> ContactsContract.CommonDataKinds.StructuredPostal.TYPE_HOME
                else -> ContactsContract.CommonDataKinds.StructuredPostal.TYPE_OTHER
            }
            operations.add(
                newDataBuilder(ContactsContract.CommonDataKinds.StructuredPostal.CONTENT_ITEM_TYPE)
                    .withValue(ContactsContract.CommonDataKinds.StructuredPostal.FORMATTED_ADDRESS, value)
                    .withValue(ContactsContract.CommonDataKinds.StructuredPostal.TYPE, type)
                    .build()
            )
        }
    }

    private fun addImAddresses(
        operations: ArrayList<ContentProviderOperation>,
        items: JSONArray?,
    ) {
        val array = items ?: return
        for (index in 0 until array.length()) {
            val item = array.optJSONObject(index) ?: continue
            val value = jsonString(item, "imaddress")
            if (value.isBlank()) {
                continue
            }
            val nativeType = jsonString(item, "type").uppercase(Locale.ROOT)
            val protocol = when (nativeType) {
                "QQ" -> ContactsContract.CommonDataKinds.Im.PROTOCOL_QQ
                else -> ContactsContract.CommonDataKinds.Im.PROTOCOL_CUSTOM
            }
            var builder = newDataBuilder(ContactsContract.CommonDataKinds.Im.CONTENT_ITEM_TYPE)
                .withValue(ContactsContract.CommonDataKinds.Im.DATA, value)
                .withValue(ContactsContract.CommonDataKinds.Im.PROTOCOL, protocol)
            if (protocol == ContactsContract.CommonDataKinds.Im.PROTOCOL_CUSTOM) {
                builder = builder.withValue(
                    ContactsContract.CommonDataKinds.Im.CUSTOM_PROTOCOL,
                    nativeType.ifBlank { "OTHER" },
                )
            }
            operations.add(builder.build())
        }
    }

    private fun addDates(
        operations: ArrayList<ContentProviderOperation>,
        items: JSONArray?,
    ) {
        val array = items ?: return
        for (index in 0 until array.length()) {
            val item = array.optJSONObject(index) ?: continue
            val value = jsonString(item, "date")
            if (value.isBlank()) {
                continue
            }
            val nativeType = jsonString(item, "type").uppercase(Locale.ROOT)
            val type = when (nativeType) {
                "BIRTHDAY" -> ContactsContract.CommonDataKinds.Event.TYPE_BIRTHDAY
                "ANNIVERSARY" -> ContactsContract.CommonDataKinds.Event.TYPE_ANNIVERSARY
                "LUNAR_BIRTHDAY" -> ContactsContract.CommonDataKinds.Event.TYPE_CUSTOM
                else -> ContactsContract.CommonDataKinds.Event.TYPE_OTHER
            }
            var builder = newDataBuilder(ContactsContract.CommonDataKinds.Event.CONTENT_ITEM_TYPE)
                .withValue(ContactsContract.CommonDataKinds.Event.START_DATE, value)
                .withValue(ContactsContract.CommonDataKinds.Event.TYPE, type)
            if (nativeType == "LUNAR_BIRTHDAY") {
                builder = builder.withValue(
                    ContactsContract.CommonDataKinds.Event.LABEL,
                    "LUNAR_BIRTHDAY",
                )
            }
            operations.add(builder.build())
        }
    }

    private fun jsonString(item: JSONObject, key: String): String {
        if (!item.has(key) || item.isNull(key)) {
            return ""
        }
        return item.optString(key, "")
    }

    private fun Cursor.text(column: Int): String {
        return if (isNull(column)) "" else getString(column) ?: ""
    }
}
