package com.dvda.maker

import android.content.ContentProvider
import android.content.ContentResolver
import android.content.ContentValues
import android.content.Context
import android.database.Cursor
import android.database.MatrixCursor
import android.net.Uri
import android.os.ParcelFileDescriptor
import android.provider.OpenableColumns
import android.system.ErrnoException
import android.system.Os
import android.system.OsConstants
import java.io.File
import java.io.FileNotFoundException

/**
 * Exposes only verified, app-private update APKs to Android package installers.
 *
 * This provider deliberately has no AndroidX dependency so it works on every
 * supported API level and does not need a manifest-declared file-path table.
 */
class UpdateApkProvider : ContentProvider() {
    override fun onCreate(): Boolean = true

    override fun getType(uri: Uri): String? =
        if (resolveApkFile(uri) != null) MIME_TYPE else null

    override fun openFile(uri: Uri, mode: String): ParcelFileDescriptor {
        if (mode != "r") {
            throw SecurityException("Read-only provider")
        }
        val file = resolveApkFile(uri)
            ?: throw FileNotFoundException("Update APK is not available")
        return ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY)
    }

    override fun query(
        uri: Uri,
        projection: Array<out String>?,
        selection: String?,
        selectionArgs: Array<out String>?,
        sortOrder: String?,
    ): Cursor {
        val columns = projection
            ?: arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE)
        val cursor = MatrixCursor(columns)
        val file = resolveApkFile(uri) ?: return cursor
        cursor.addRow(
            Array<Any?>(columns.size) { index ->
                when (columns[index]) {
                    OpenableColumns.DISPLAY_NAME -> file.name
                    OpenableColumns.SIZE -> file.length()
                    else -> null
                }
            },
        )
        return cursor
    }

    override fun insert(uri: Uri, values: ContentValues?): Uri? {
        throw UnsupportedOperationException("Read-only provider")
    }

    override fun update(
        uri: Uri,
        values: ContentValues?,
        selection: String?,
        selectionArgs: Array<out String>?,
    ): Int {
        throw UnsupportedOperationException("Read-only provider")
    }

    override fun delete(
        uri: Uri,
        selection: String?,
        selectionArgs: Array<out String>?,
    ): Int {
        throw UnsupportedOperationException("Read-only provider")
    }

    private fun resolveApkFile(uri: Uri): File? {
        val providerContext = context ?: return null
        val expectedAuthority = authority(providerContext)
        if (uri.scheme != ContentResolver.SCHEME_CONTENT ||
            uri.authority != expectedAuthority ||
            uri.encodedAuthority != expectedAuthority ||
            uri.query != null ||
            uri.fragment != null
        ) {
            return null
        }
        val segments = uri.pathSegments
        if (segments.size != 1) {
            return null
        }
        val fileName = segments[0]
        if (uri.encodedPath != "/$fileName" || !APK_FILE_NAME.matches(fileName)) {
            return null
        }

        val filesRoot = runCatching { providerContext.filesDir.canonicalFile }.getOrNull()
            ?: return null
        val updatesDirectory = File(filesRoot, UPDATES_DIRECTORY)
        if (isSymlink(updatesDirectory) || !updatesDirectory.isDirectory) {
            return null
        }
        val canonicalUpdates = runCatching { updatesDirectory.canonicalFile }.getOrNull()
            ?: return null
        if (canonicalUpdates != updatesDirectory || canonicalUpdates.parentFile != filesRoot) {
            return null
        }

        val candidate = File(canonicalUpdates, fileName)
        if (isSymlink(candidate)) {
            return null
        }
        val canonicalFile = runCatching { candidate.canonicalFile }.getOrNull()
            ?: return null
        if (canonicalFile != candidate ||
            canonicalFile.parentFile != canonicalUpdates ||
            !canonicalFile.isFile
        ) {
            return null
        }
        return canonicalFile
    }

    private fun isSymlink(file: File): Boolean {
        return try {
            OsConstants.S_ISLNK(Os.lstat(file.path).st_mode)
        } catch (failure: ErrnoException) {
            failure.errno != OsConstants.ENOENT
        } catch (_: Throwable) {
            val canonical = runCatching { file.canonicalFile }.getOrNull() ?: return true
            canonical != file.absoluteFile
        }
    }

    companion object {
        const val MIME_TYPE = "application/vnd.android.package-archive"

        private const val UPDATES_DIRECTORY = "updates"
        private val APK_FILE_NAME = Regex(
            """^DVD-Audio-Maker-v?(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)(?:\.(?:0|[1-9][0-9]*))?-android-arm64\.apk$""",
        )

        fun authority(context: Context): String = "${context.packageName}.update_provider"

        fun uriFor(context: Context, apkFile: File): Uri =
            Uri.parse("content://${authority(context)}/${apkFile.name}")
    }
}
