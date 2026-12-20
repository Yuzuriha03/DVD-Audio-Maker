package com.dvda.maker

import android.Manifest
import android.app.NotificationManager
import android.content.ContentResolver
import android.content.Intent
import android.content.pm.PackageManager
import android.content.res.Configuration
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.CancellationSignal
import android.os.Environment
import android.os.OperationCanceledException
import android.os.StatFs
import android.os.SystemClock
import android.provider.DocumentsContract
import android.provider.OpenableColumns
import android.provider.Settings
import android.system.ErrnoException
import android.system.Os
import android.system.OsConstants
import android.util.AtomicFile
import android.view.Surface
import android.view.SurfaceHolder
import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.android.FlutterSurfaceView
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.plugin.common.MethodCall
import io.flutter.plugin.common.MethodChannel
import java.io.BufferedOutputStream
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.InputStream
import java.io.OutputStream
import java.net.URLConnection
import java.security.DigestOutputStream
import java.security.MessageDigest
import java.util.UUID
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicLong
import java.util.concurrent.atomic.AtomicReference
import org.json.JSONArray
import org.json.JSONObject

/// One clean failure of the SAF export transaction; exported files are named
/// by the code so the Dart layer only localizes the generic message.
private class ExportFailure(val code: String, val file: String) : Exception(code)

/// The app-private verification mirror would not fit in the free space.
private class InsufficientSpaceException(
    val requiredBytes: Long,
    val availableBytes: Long,
) : Exception(
    "Not enough app-private space for the operation: "
        + "required $requiredBytes bytes, available $availableBytes bytes",
)

/**
 * Android shell for the Flutter application.
 *
 * All user files are reached through the Storage Access Framework. The shell
 * never asks for broad storage permissions and never resolves a filesystem path
 * outside the app sandbox. For native readers it mirrors a granted SAF tree
 * under `filesDir/saf-mirror` by streaming every document through
 * `ContentResolver.openInputStream` into regular private files. The mirror
 * preserves the directory layout and never creates symlinks or platform
 * reparse points.
 */
class MainActivity : FlutterActivity() {
    private var directoryResult: MethodChannel.Result? = null
    private var directoryLinkForNative = false
    private var openProfileResult: MethodChannel.Result? = null
    private val pendingTextSaves = mutableMapOf<Int, PendingTextSave>()
    private var pickFontResult: MethodChannel.Result? = null
    private var flutterSurfaceView: FlutterSurfaceView? = null
    private var pendingNotification: NotificationPayload? = null
    private var notificationPermissionRequested = false
    private var methodChannel: MethodChannel? = null
    private val activeIoCancellation = AtomicReference<CancellationSignal?>(null)
    override fun getFlutterEngineFlags(): List<String> {
        val flags = super.getFlutterEngineFlags()
        // On WSA, Impeller GLES can leave the rail and page body black after
        // a cold start. Select Skia before the first Flutter engine starts.
        if (Build.MANUFACTURER != "Microsoft Corporation" || Build.DEVICE != "windows_x86_64") {
            return flags
        }
        return flags.filterNot { it.startsWith("--enable-impeller=") } + "--enable-impeller=false"
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        UpdateCoordinator.attach(this)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            createNotificationChannel()
        }
        handleUpdateIntent(intent)
    }

    override fun onRequestPermissionsResult(
        requestCode: Int,
        permissions: Array<out String>,
        grantResults: IntArray,
    ) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        if (requestCode == REQUEST_NOTIFICATIONS) {
            val payload = pendingNotification
            pendingNotification = null
            if (grantResults.firstOrNull() == PackageManager.PERMISSION_GRANTED) {
                payload?.let { postStatusNotification(it) }
            }
        }
    }

    override fun onFlutterSurfaceViewCreated(flutterSurfaceView: FlutterSurfaceView) {
        super.onFlutterSurfaceViewCreated(flutterSurfaceView)
        this.flutterSurfaceView = flutterSurfaceView
        flutterSurfaceView.holder.addCallback(object : SurfaceHolder.Callback {
            override fun surfaceCreated(holder: SurfaceHolder) = applyAdaptiveFrameRate()
            override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {}
            override fun surfaceDestroyed(holder: SurfaceHolder) {}
        })
        applyAdaptiveFrameRate()
    }

    override fun onResume() {
        super.onResume()
        applyAdaptiveFrameRate()
        notifySystemPaletteChanged()
        UpdateCoordinator.onResume(this)
    }

    override fun onPause() {
        UpdateCoordinator.onPause(this)
        super.onPause()
    }

    override fun onDestroy() {
        UpdateCoordinator.detach(this)
        super.onDestroy()
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        handleUpdateIntent(intent)
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        applyAdaptiveFrameRate()
        notifySystemPaletteChanged()
    }

    /**
     * LTPO: advertise the panel's peak rate with default compatibility and
     * seamless-only switching. The system can still downshift for static UI.
     */
    private fun applyAdaptiveFrameRate() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R) {
            return
        }
        val surface = flutterSurfaceView?.holder?.surface ?: return
        if (!surface.isValid) return
        val modes = display?.supportedModes ?: return
        val peak = modes.maxOfOrNull { it.refreshRate } ?: return
        runCatching {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                surface.setFrameRate(
                    peak,
                    Surface.FRAME_RATE_COMPATIBILITY_DEFAULT,
                    Surface.CHANGE_FRAME_RATE_ONLY_IF_SEAMLESS,
                )
            } else {
                surface.setFrameRate(peak, Surface.FRAME_RATE_COMPATIBILITY_DEFAULT)
            }
        }
    }

    private data class PendingTextSave(val result: MethodChannel.Result, val content: String)

    private class SafMirrorState(val cancellation: CancellationSignal) {
        var entries: Int = 0
        var truncated: Boolean = false
        var failure: String? = null
    }

    private data class SafChild(val uri: Uri, val name: String, val isDirectory: Boolean)

    private data class NotificationPayload(
        val title: String,
        val text: String,
        val progress: Double?,
        val ongoing: Boolean,
    )

    override fun configureFlutterEngine(flutterEngine: FlutterEngine) {
        super.configureFlutterEngine(flutterEngine)
        // Cache cleanup is not retried on the next launch: the export adapter
        // releases the caches of the task it delivered, and the explicit
        // "clean internal caches" entry removes leftovers from older versions.
        val channel = MethodChannel(flutterEngine.dartExecutor.binaryMessenger, CHANNEL)
        methodChannel = channel
        channel.setMethodCallHandler { call, result -> handleCall(call, result) }
    }

    private fun handleCall(call: MethodCall, result: MethodChannel.Result) {
        val arguments = call.arguments as? Map<*, *>
        when (call.method) {
            "pickDirectory" -> pickDirectory(call, result)
            "appPaths" -> {
                runCatching {
                    val files = filesDir.canonicalFile
                    if (!files.isDirectory || !files.canRead() || !files.canWrite()) {
                        error("App files directory is not readable/writable: $files")
                    }
                    val build = privateChildDirectory(files, "build")
                    // The task product is published into the task-owned
                    // workspace and exported to SAF; no app-private output
                    // directory is created (matches Windows publication).
                    result.success(
                        mapOf(
                            "filesDir" to files.path,
                            "buildDir" to build.path,
                        ),
                    )
                }.getOrElse {
                    result.error("APP_PATHS", it.message ?: "Cannot prepare app directories", null)
                }
            }
            "validatePrivateDirectory" -> {
                val path = arguments?.get("path") as? String
                    ?: return result.error("INVALID_ARGUMENTS", "path must be a string", null)
                val directory = if (path.isEmpty()) null else privateSource(path)
                result.success(directory != null && directory.isDirectory && directory.canRead())
            }
            "linkDirectory", "ensureSourceLink" -> {
                val rebuild = call.method == "linkDirectory"
                val treeUri = arguments?.get("treeUri") as? String
                    ?: return result.error("INVALID_ARGUMENTS", "treeUri must be a string", null)
                val role = normalizeMirrorRole(arguments?.get("role") as? String)
                val cancellation = CancellationSignal()
                if (!activeIoCancellation.compareAndSet(null, cancellation)) {
                    return result.error("SAF_BUSY", "Another SAF operation is pending", null)
                }
                safExecutor.execute {
                    val selection = runCatching {
                        try {
                            cancellation.throwIfCanceled()
                            if (treeUri.isEmpty()) null else linkDirectory(treeUri, rebuild, role, cancellation)
                        } finally {
                            activeIoCancellation.compareAndSet(cancellation, null)
                        }
                    }.getOrElse {
                        when (it) {
                            is OperationCanceledException -> result.error("SAF_CANCELLED", it.message, null)
                            is InsufficientSpaceException -> result.error(
                                "SAF_NO_SPACE",
                                it.message ?: "Not enough app-private space for the folder mirror",
                                null,
                            )
                            else -> result.error(
                                "SAF_MIRROR",
                                it.message ?: "Cannot read the selected folder",
                                null,
                            )
                        }
                        return@execute
                    }
                    result.success(selection)
                }
            }
            "exportDirectory" -> {
                val sourcePath = arguments?.get("sourcePath") as? String
                    ?: return result.error("INVALID_ARGUMENTS", "sourcePath must be a string", null)
                val treeUri = arguments?.get("treeUri") as? String
                    ?: return result.error("INVALID_ARGUMENTS", "treeUri must be a string", null)
                val paths = arguments?.get("cachePaths")
                if (paths != null && (paths !is List<*> || paths.any { it !is String })) {
                    return result.error("INVALID_ARGUMENTS", "cachePaths must be a list of strings", null)
                }
                val cachePaths = (paths as? List<*>)?.filterIsInstance<String>().orEmpty()
                val cancellation = CancellationSignal()
                if (!activeIoCancellation.compareAndSet(null, cancellation)) {
                    return result.error("EXPORT_BUSY", "An export is already pending", null)
                }
                safExecutor.execute {
                    val exported = try {
                        if (cancellation.isCanceled) {
                            exportCancelledResult()
                        } else if (sourcePath.isEmpty() || treeUri.isEmpty()) {
                            exportFailure("SOURCE_MISSING", "")
                        } else {
                            exportDirectory(sourcePath, treeUri, cachePaths, cancellation)
                        }
                    } finally {
                        activeIoCancellation.compareAndSet(cancellation, null)
                    }
                    result.success(exported)
                }
            }
            "cancelExport" -> {
                activeIoCancellation.get()?.cancel()
                result.success(null)
            }
            "ensureRuntimeFonts" -> {
                safExecutor.execute { result.success(ensureRuntimeFonts()) }
            }
            "cleanupInternalCaches" -> {
                safExecutor.execute { result.success(cleanupInternalCaches()) }
            }
            "openOutput" -> {
                val treeUri = arguments?.get("treeUri") as? String
                    ?: return result.error("INVALID_ARGUMENTS", "treeUri must be a string", null)
                result.success(openOutput(treeUri))
            }
            "openProfile" -> pickProfile(result)
            "saveProfile", "saveTextFile" -> saveTextDocument(call, result)
            "pickFont" -> pickFont(result)
            "appVersion" -> appVersion(result)
            "startUpdateDownload" -> startUpdateDownloadCall(call, result)
            "cancelUpdateDownload" -> {
                UpdateCoordinator.cancelUpdateDownload()
                result.success(null)
            }
            "getUpdateDownloadState" -> result.success(UpdateCoordinator.snapshot())
            "retryUpdateDownload" -> result.success(UpdateCoordinator.retryUpdateDownload())
            "clearUpdateDownloadState" -> {
                UpdateCoordinator.clearUpdateDownloadState()
                result.success(null)
            }
            "installDownloadedUpdate" -> result.success(UpdateCoordinator.installDownloadedUpdate())
            "showUpdateNotification" -> showUpdateNotification(call, result)
            "clearUpdateNotification" -> {
                UpdateCoordinator.clearOffer()
                result.success(null)
            }
            "openUpdateUrl" -> {
                if (arguments?.get("url") !is String) {
                    return result.error("INVALID_ARGUMENTS", "url must be a string", null)
                }
                openUpdateUrl(call, result)
            }
            "systemAccentColor" -> result.success(systemAccentColor())
            "systemDynamicPalette" -> result.success(systemDynamicPalette())
            "openProjectHome" -> result.success(
                runCatching {
                    startActivity(
                        Intent(Intent.ACTION_VIEW, Uri.parse(PROJECT_HOME_URL))
                            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
                    )
                }.isSuccess,
            )
            "updateStatusNotification" -> {
                val title = arguments?.get("title")
                val text = arguments?.get("text")
                val progress = arguments?.get("progress")
                val ongoing = arguments?.get("ongoing")
                if (title !is String || text !is String || ongoing !is Boolean ||
                    (progress != null && progress !is Double)
                ) {
                    return result.error("INVALID_ARGUMENTS", "Invalid status notification arguments", null)
                }
                val payload = NotificationPayload(
                    title = title,
                    text = text,
                    progress = progress as? Double,
                    ongoing = ongoing,
                )
                updateStatusNotification(payload)
                result.success(null)
            }
            "clearStatusNotification" -> {
                pendingNotification = null
                BuildForegroundService.stopAndClear(this)
                result.success(null)
            }
            else -> result.notImplemented()
        }
    }

    private fun pickDirectory(call: MethodCall, result: MethodChannel.Result) {
        val arguments = call.arguments as? Map<*, *>
        val initial = arguments?.get("initial")
        val linkForNative = arguments?.get("linkForNative")
        if ((call.arguments != null && arguments == null) ||
            (initial != null && initial !is String) || (linkForNative != null && linkForNative !is Boolean)
        ) {
            return result.error("INVALID_ARGUMENTS", "initial must be a string and linkForNative a boolean", null)
        }
        if (rejectBusyPicker(result)) return
        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT_TREE).apply {
            addFlags(
                Intent.FLAG_GRANT_READ_URI_PERMISSION or
                    Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION or
                    if (linkForNative == true) 0 else Intent.FLAG_GRANT_WRITE_URI_PERMISSION,
            )
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                treeUriForPath(initial as? String)?.let { uri ->
                    putExtra(DocumentsContract.EXTRA_INITIAL_URI, uri)
                }
            }
        }
        directoryResult = result
        directoryLinkForNative = linkForNative == true
        runCatching {
            startActivityForResult(intent, REQUEST_DIRECTORY)
        }.onFailure {
            directoryResult = null
            directoryLinkForNative = false
            result.error("SAF_PICKER", it.message ?: "Cannot open the folder picker", null)
        }
    }

    private fun pickProfile(result: MethodChannel.Result) {
        if (rejectBusyPicker(result)) return
        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
            addCategory(Intent.CATEGORY_OPENABLE)
            type = "application/json"
        }
        openProfileResult = result
        runCatching {
            startActivityForResult(intent, REQUEST_OPEN_PROFILE)
        }.onFailure {
            openProfileResult = null
            result.error("SAF_PICKER", it.message ?: "Cannot open the profile picker", null)
        }
    }

    private fun pickFont(result: MethodChannel.Result) {
        if (rejectBusyPicker(result)) return
        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
            addCategory(Intent.CATEGORY_OPENABLE)
            type = "*/*"
            putExtra(Intent.EXTRA_MIME_TYPES, FONT_MIME_TYPES)
        }
        pickFontResult = result
        runCatching {
            startActivityForResult(intent, REQUEST_PICK_FONT)
        }.onFailure {
            pickFontResult = null
            result.error("SAF_PICKER", it.message ?: "Cannot open the font picker", null)
        }
    }

    private fun saveTextDocument(call: MethodCall, result: MethodChannel.Result) {
        val arguments = call.arguments as? Map<*, *>
        val content = arguments?.get("content")
        val suggestedName = arguments?.get("suggestedName")
        val mimeType = arguments?.get("mimeType")
        if (content !is String || (suggestedName != null && suggestedName !is String) ||
            (mimeType != null && mimeType !is String)
        ) {
            return result.error("INVALID_ARGUMENTS", "content, suggestedName, and mimeType must be strings", null)
        }
        if (rejectBusyPicker(result)) return
        val profile = call.method == "saveProfile"
        val requestCode = if (profile) REQUEST_SAVE_PROFILE else REQUEST_SAVE_TEXT
        val requested = (suggestedName as? String)?.trim()
        val defaultName = if (profile) DEFAULT_PROFILE_NAME else DEFAULT_TEXT_NAME
        val requestedMime = if (profile) "application/json" else (mimeType as? String)?.trim()
        val intent = Intent(Intent.ACTION_CREATE_DOCUMENT).apply {
            addCategory(Intent.CATEGORY_OPENABLE)
            type = if (requestedMime.isNullOrEmpty()) DEFAULT_TEXT_MIME else requestedMime
            putExtra(Intent.EXTRA_TITLE, if (requested.isNullOrEmpty()) defaultName else requested)
        }
        pendingTextSaves[requestCode] = PendingTextSave(result, content)
        runCatching {
            startActivityForResult(intent, requestCode)
        }.onFailure {
            pendingTextSaves.remove(requestCode)
            result.error("SAF_PICKER", it.message ?: "Cannot open the save picker", null)
        }
    }

    private fun rejectBusyPicker(result: MethodChannel.Result): Boolean {
        if (directoryResult == null && openProfileResult == null &&
            pickFontResult == null && pendingTextSaves.isEmpty()
        ) {
            return false
        }
        result.error("PICKER_BUSY", "A document or folder picker is already open", null)
        return true
    }

    private fun openOutput(treeUriText: String): Boolean {
        if (treeUriText.isBlank()) {
            return false
        }
        val uri = contentUri(treeUriText) ?: return false
        val document = runCatching {
            DocumentsContract.buildDocumentUriUsingTree(
                uri,
                DocumentsContract.getTreeDocumentId(uri),
            )
        }.getOrDefault(uri)
        return viewDirectory(document)
    }

    private fun viewDirectory(uri: Uri): Boolean = runCatching {
        startActivity(
            Intent(Intent.ACTION_VIEW)
                .setDataAndType(uri, DocumentsContract.Document.MIME_TYPE_DIR)
                .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION),
        )
    }.isSuccess

    private fun persistTreePermission(uri: Uri, write: Boolean = false) {
        runCatching {
            contentResolver.takePersistableUriPermission(
                uri,
                Intent.FLAG_GRANT_READ_URI_PERMISSION,
            )
        }
        if (write) {
            runCatching {
                contentResolver.takePersistableUriPermission(
                    uri,
                    Intent.FLAG_GRANT_WRITE_URI_PERMISSION,
                )
            }
        }
    }

    private fun contentUri(value: String): Uri? =
        runCatching { Uri.parse(value) }.getOrNull()
            ?.takeIf { it.scheme == ContentResolver.SCHEME_CONTENT }

    private fun selectionOf(uri: Uri, nativePath: String = ""): Map<String, String> = mapOf(
        "displayPath" to (treeDisplayPath(uri) ?: uri.toString()),
        "nativePath" to nativePath,
        "treeUri" to uri.toString(),
    )

    private fun mirrorMarker(key: String): File =
        File(File(filesDir, SAF_MIRROR_DIRECTORY), "$key.complete")

    private fun normalizeMirrorRole(role: String?): String = when (role?.trim()?.lowercase()) {
        "source" -> "source"
        "external" -> "external"
        else -> "all"
    }

    private fun mirrorKey(uri: Uri, role: String): String {
        val base = treeKey(uri)
        return if (role == "all") base else "$base-$role"
    }

    private fun isRelevantForMirrorRole(name: String, role: String): Boolean {
        if (role == "all") return true
        val lower = name.lowercase()
        return when (role) {
            "source" -> lower.endsWith(".flac") ||
                lower.endsWith(".m4a") ||
                lower == "cover.jpg" ||
                lower == "cover.jpeg" ||
                lower == "cover.png" ||
                lower == "cover.webp"
            "external" -> lower.endsWith(".mlp") || lower == "mlp-cache.json"
            else -> true
        }
    }

    private fun linkDirectory(
        treeUriText: String,
        rebuild: Boolean,
        role: String,
        cancellation: CancellationSignal,
    ): Map<String, String>? {
        val uri = contentUri(treeUriText) ?: return null
        val key = mirrorKey(uri, role)
        val mirrorDirectory = privateChildDirectory(filesDir.canonicalFile, SAF_MIRROR_DIRECTORY)
        val root = File(mirrorDirectory, key)
        val marker = mirrorMarker(key)
        if (!rebuild && !isSymlink(root) && root.isDirectory && marker.isFile &&
            runCatching { marker.readText().trim() }.getOrNull() == "v2:$role"
        ) {
            return selectionOf(uri, root.canonicalPath)
        }
        persistTreePermission(uri)
        return selectionOf(uri, mirrorTree(uri, root, key, role, cancellation))
    }

    private fun mirrorTree(
        treeUri: Uri,
        root: File,
        key: String,
        role: String,
        cancellation: CancellationSignal,
    ): String {
        cancellation.throwIfCanceled()
        deleteTree(mirrorMarker(key))
        deleteTree(root)
        if (!root.mkdirs() && !root.isDirectory) {
            error("Cannot create the app-private folder mirror: $root")
        }
        val staging = privateChildDirectory(filesDir.canonicalFile, MIRROR_STAGING_DIRECTORY)
        val state = SafMirrorState(cancellation)
        try {
            val rootId = DocumentsContract.getTreeDocumentId(treeUri)
            if (!walkTree(treeUri, rootId, root, 0, staging, state, role)) {
                error(state.failure ?: "Cannot read the selected folder")
            }
            if (state.truncated) {
                error(state.failure ?: "The selected folder is too large to mirror")
            }
            cancellation.throwIfCanceled()
            mirrorMarker(key).writeText("v2:$role")
            return root.canonicalPath
        } catch (failure: Throwable) {
            deleteTree(root)
            throw failure
        }
    }

    private fun walkTree(
        treeUri: Uri,
        documentId: String,
        directory: File,
        depth: Int,
        staging: File,
        state: SafMirrorState,
        role: String,
    ): Boolean {
        state.cancellation.throwIfCanceled()
        if (depth > MAX_SAF_DEPTH) {
            state.truncated = true
            state.failure = "The selected folder is nested deeper than $MAX_SAF_DEPTH levels"
            return false
        }
        val childrenUri = DocumentsContract.buildChildDocumentsUriUsingTree(treeUri, documentId)
        val cursor = contentResolver.query(
            childrenUri,
            arrayOf(
                DocumentsContract.Document.COLUMN_DOCUMENT_ID,
                DocumentsContract.Document.COLUMN_DISPLAY_NAME,
                DocumentsContract.Document.COLUMN_MIME_TYPE,
                DocumentsContract.Document.COLUMN_SIZE,
            ),
            null,
            null,
            null,
            state.cancellation,
        )
        if (cursor == null) {
            state.truncated = true
            state.failure = "Cannot list the folder ${directory.name}"
            return false
        }
        cursor.use {
            while (it.moveToNext()) {
                state.cancellation.throwIfCanceled()
                if (state.entries >= MAX_SAF_ENTRIES) {
                    state.truncated = true
                    state.failure =
                        "The selected folder has more than $MAX_SAF_ENTRIES entries"
                    return false
                }
                state.entries++
                val childId = it.getString(0)
                if (childId != null) {
                    val name = safeSafDocumentName(it.getString(1), ENTRY_FALLBACK_NAME)
                    val mimeType = it.getString(2)
                    val reportedSize = if (it.isNull(3)) null else it.getLong(3)
                    if (mimeType == DocumentsContract.Document.MIME_TYPE_DIR) {
                        val target = uniqueChild(directory, name)
                        if (target.mkdirs() || target.isDirectory) {
                            if (!walkTree(treeUri, childId, target, depth + 1, staging, state, role)) {
                                return false
                            }
                            // Prune folders that contain no mirrored files.
                            if (target.listFiles()?.isEmpty() == true) {
                                target.delete()
                            }
                        } else {
                            state.truncated = true
                            state.failure = "Cannot create the folder ${target.name}"
                            return false
                        }
                    } else if (isRelevantForMirrorRole(name, role)) {
                        val childUri = DocumentsContract.buildDocumentUriUsingTree(treeUri, childId)
                        val target = uniqueChild(directory, name)
                        if (!copyDocument(childUri, target, staging, reportedSize, state.cancellation)) {
                            state.truncated = true
                            state.failure = "Cannot read the file ${target.name}"
                            return false
                        }
                    }
                }
            }
        }
        return true
    }

    private fun ensureMirrorSpace(uri: Uri, knownSize: Long? = null) {
        val available = StatFs(filesDir.path).availableBytes
        val required = knownSize ?: documentSize(uri)
        if (required != null && required > 0L) {
            if (available < MIRROR_SPACE_MARGIN_BYTES ||
                available - MIRROR_SPACE_MARGIN_BYTES < required
            ) {
                throw InsufficientSpaceException(required, available)
            }
            return
        }
        // The provider does not report a size: still refuse to start a copy when
        // the device is already inside the safety margin.
        if (available < MIRROR_SPACE_MARGIN_BYTES) {
            throw InsufficientSpaceException(0L, available)
        }
    }

    private fun isNoSpaceFailure(failure: Throwable): Boolean {
        var current: Throwable? = failure
        while (current != null) {
            if (current is ErrnoException && current.errno == OsConstants.ENOSPC) {
                return true
            }
            if (current.message?.contains("ENOSPC", ignoreCase = true) == true ||
                current.message?.contains("No space left on device", ignoreCase = true) == true
            ) {
                return true
            }
            current = current.cause
        }
        return false
    }

    private fun copyDocument(
        uri: Uri,
        target: File,
        staging: File,
        knownSize: Long?,
        cancellation: CancellationSignal,
    ): Boolean {
        // Keep the app-private space margin before copying each mirror file.
        ensureMirrorSpace(uri, knownSize)
        return runCatching {
            var temporary: File
            do {
                temporary = File(staging, UUID.randomUUID().toString())
            } while (!temporary.createNewFile())
            try {
                val asset = contentResolver.openAssetFileDescriptor(uri, "r", cancellation)
                    ?: return@runCatching false
                asset.use {
                    it.createInputStream().use { source ->
                        temporary.outputStream().use { sink ->
                            readChunks(source, cancellation) { buffer, size -> sink.write(buffer, 0, size) }
                        }
                    }
                }
                cancellation.throwIfCanceled()
                temporary.renameTo(target)
            } finally {
                deleteTree(temporary)
            }
        }.getOrElse { failure ->
            if (failure is OperationCanceledException || failure is InsufficientSpaceException) throw failure
            if (isNoSpaceFailure(failure)) {
                val available = runCatching { StatFs(filesDir.path).availableBytes }.getOrDefault(0L)
                throw InsufficientSpaceException(knownSize ?: documentSize(uri) ?: 0L, available)
            }
            false
        }
    }

    private fun isSymlink(file: File): Boolean = try {
        OsConstants.S_ISLNK(Os.lstat(file.path).st_mode)
    } catch (failure: ErrnoException) {
        if (failure.errno != OsConstants.ENOENT) throw failure
        false
    }

    private fun deleteTree(file: File) {
        val symlink = isSymlink(file)
        if (!symlink && file.isDirectory) {
            val children = file.listFiles() ?: error("Cannot list cache directory: $file")
            children.forEach(::deleteTree)
        }
        if ((symlink || file.exists()) && !file.delete()) error("Cannot delete cache path: $file")
    }

    private fun treeKey(uri: Uri): String {
        val digest = MessageDigest.getInstance("SHA-256")
            .digest(uri.toString().toByteArray(Charsets.UTF_8))
        return digest.take(TREE_KEY_BYTES).joinToString("") {
            "%02x".format(it.toInt() and 0xff)
        }
    }

    private fun uniqueChild(directory: File, name: String): File {
        var candidate = File(directory, name)
        var index = 1
        while (candidate.exists()) {
            candidate = File(directory, withSuffix(name, index))
            index++
        }
        return candidate
    }

    private fun withSuffix(name: String, index: Int): String {
        val dot = name.lastIndexOf('.')
        return if (dot > 0) {
            "${name.substring(0, dot)} ($index)${name.substring(dot)}"
        } else {
            "$name ($index)"
        }
    }

    private fun privateChildDirectory(parent: File, name: String): File {
        val child = File(parent, name)
        if ((!child.isDirectory && !child.mkdirs()) || !child.canRead() || !child.canWrite()) {
            error("App directory is not readable/writable: $child")
        }
        val canonical = child.canonicalFile
        if (canonical != child || isSymlink(child)) {
            error("App directory escapes filesDir: $canonical")
        }
        return canonical
    }

    private fun privateSource(sourcePath: String): File? {
        val filesRoot = runCatching { filesDir.canonicalFile }.getOrNull() ?: return null
        val direct = runCatching { File(sourcePath).canonicalFile }.getOrNull()
        if (direct != null &&
            (direct == filesRoot || direct.path.startsWith(filesRoot.path + File.separator))
        ) {
            return direct
        }
        // The caller may carry a path captured under a different user/data alias.
        val marker = "/${packageName}/files/"
        val markerIndex = sourcePath.indexOf(marker)
        if (markerIndex < 0) {
            return null
        }
        val relative = sourcePath.substring(markerIndex + marker.length)
        if (relative.isEmpty()) {
            return null
        }
        val candidate = runCatching { File(filesRoot, relative).canonicalFile }.getOrNull()
            ?: return null
        if (!candidate.path.startsWith(filesRoot.path + File.separator)) {
            return null
        }
        return candidate
    }

    private class ExportEntry(
        val name: String,
        var productId: String? = null,
        var backupId: String? = null,
        var originalName: String? = null,
        var pendingRenameId: String? = null,
    )

    private class ExportJournal(
        private val file: AtomicFile,
        val treeUri: Uri,
        val entries: List<ExportEntry>,
        var committed: Boolean = false,
    ) {
        fun save() {
            val items = JSONArray()
            for (entry in entries) {
                items.put(JSONObject()
                    .put("name", entry.name)
                    .put("productId", entry.productId)
                    .put("backupId", entry.backupId)
                    .put("originalName", entry.originalName)
                    .put("pendingRenameId", entry.pendingRenameId))
            }
            val bytes = JSONObject()
                .put("tree", treeUri.toString())
                .put("committed", committed)
                .put("entries", items)
                .toString().toByteArray(Charsets.UTF_8)
            val output = file.startWrite()
            try {
                output.write(bytes)
                output.fd.sync()
            } catch (failure: Throwable) {
                file.failWrite(output)
                throw failure
            }
            file.finishWrite(output)
            check(file.readFully().contentEquals(bytes)) { "Cannot persist the export journal" }
        }

        fun remove() {
            // AtomicFile.delete() does not return a status.
            file.delete()
            check(!file.baseFile.exists()) { "Cannot remove the export journal" }
        }
    }

    private fun loadExportJournal(file: AtomicFile, treeUri: Uri): ExportJournal? {
        val contents = try {
            file.readFully()
        } catch (failure: java.io.FileNotFoundException) {
            if (file.baseFile.exists()) throw failure
            return null
        }
        val data = JSONObject(contents.toString(Charsets.UTF_8))
        check(data.getString("tree") == treeUri.toString())
        val items = data.getJSONArray("entries")
        val entries = (0 until items.length()).map { index ->
            val item = items.getJSONObject(index)
            ExportEntry(
                item.getString("name"),
                if (!item.isNull("productId")) item.optString("productId") else null,
                if (!item.isNull("backupId")) item.optString("backupId") else null,
                if (!item.isNull("originalName")) item.optString("originalName") else null,
                if (!item.isNull("pendingRenameId")) item.optString("pendingRenameId") else null,
            )
        }
        return ExportJournal(file, treeUri, entries, data.getBoolean("committed"))
    }

    private fun exportDirectory(
        sourcePath: String,
        treeUriText: String,
        cachePaths: List<String>,
        cancellation: CancellationSignal,
    ): Map<String, Any?> {
        val source = privateSource(sourcePath) ?: return exportFailure("SOURCE_MISSING", "")
        if (!source.isDirectory) return exportFailure("SOURCE_MISSING", "")
        val treeUri = contentUri(treeUriText) ?: return exportFailure("TREE_URI_INVALID", "")
        persistTreePermission(treeUri, write = true)
        // Only the published ISO set is the product (same set Windows publication
        // moves); unrelated or stale files in the transport folder are ignored.
        val children = source.listFiles()
            ?.filter { it.isFile && it.name.endsWith(".iso", ignoreCase = true) }
            ?.sortedBy { it.name }
            ?: emptyList()
        if (children.isEmpty()) return exportFailure("NO_PRODUCT_FILES", "")
        // Product names must reach the user folder unchanged apart from unsafe
        // characters; SAF documents may exceed the local mirror name bound.
        val names = children.map { safeSafDocumentName(it.name, ENTRY_FALLBACK_NAME) }
        if (names.map { it.lowercase() }.toSet().size != names.size) {
            return exportFailure("DUPLICATE_NAMES", "")
        }
        val parent = runCatching {
            DocumentsContract.buildDocumentUriUsingTree(
                treeUri,
                DocumentsContract.getTreeDocumentId(treeUri),
            )
        }.getOrNull() ?: return exportFailure("TREE_URI_INVALID", "")
        val journalFile = try {
            val directory = privateChildDirectory(filesDir.canonicalFile, EXPORT_JOURNAL_DIRECTORY)
            AtomicFile(File(directory, "${treeKey(treeUri)}.json"))
        } catch (_: Exception) {
            return exportFailure("EXPORT_FAILED", "")
        }
        try {
            loadExportJournal(journalFile, treeUri)?.let { recoverExport(it, parent) }
        } catch (failure: Exception) {
            return recoveryFailure(failure)
        }

        val token = exportToken()
        val journal = ExportJournal(journalFile, treeUri, names.map { ExportEntry(it) })
        return try {
            val existing = childEntries(treeUri, parent).groupBy { it.name.lowercase() }
            val previous = names.map { name ->
                val matches = existing[name.lowercase()].orEmpty()
                if (matches.size > 1) throw ExportFailure("AMBIGUOUS_TARGET", name)
                matches.singleOrNull()?.also {
                    if (it.isDirectory) throw ExportFailure("TARGET_IS_FOLDER", name)
                }
            }
            journal.save()
            // Each ISO is written once and then read back to verify its digest.
            val totalBytes = children.sumOf { it.length() } * 2L
            var bytesDone = 0L
            var lastProgressAt = 0L
            // Report every phase boundary, even for a file smaller than one chunk.
            fun reportProgress(index: Int, kind: String, bytes: Int = 0) {
                bytesDone += bytes
                val now = SystemClock.elapsedRealtime()
                if (bytes > 0 && now - lastProgressAt < PROGRESS_INTERVAL_MS && bytesDone < totalBytes) return
                lastProgressAt = now
                postIoProgress(
                    "exportProgress",
                    mapOf(
                        "kind" to kind,
                        "done" to index + 1,
                        "total" to children.size,
                        "name" to names[index],
                        "bytesDone" to bytesDone,
                        "totalBytes" to totalBytes,
                    ),
                )
            }

            for ((index, entry) in journal.entries.withIndex()) {
                cancellation.throwIfCanceled()
                reportProgress(index, "export")
                val temporaryName = exportTemporaryName(entry.name, token, index)
                val temporary = createDocument(parent, mimeTypeFor(temporaryName), temporaryName)
                    ?: throw ExportFailure("CREATE_TEMPORARY", entry.name)
                entry.productId = DocumentsContract.getDocumentId(temporary)
                journal.save()
                copyExportTemporary(children[index], entry.name, temporary, cancellation) { kind, size ->
                    reportProgress(index, kind, size)
                }
            }
            reportProgress(names.lastIndex, "finalize")
            for ((index, entry) in journal.entries.withIndex()) {
                cancellation.throwIfCanceled()
                previous[index]?.let { old ->
                    entry.originalName = old.name
                    entry.backupId = DocumentsContract.getDocumentId(old.uri)
                    renameExportDocument(
                        journal, entry, backup = true,
                        name = exportBackupName(entry.name, token, index),
                        failureCode = "RENAME_BACKUP",
                    )
                }
                renameExportDocument(
                    journal, entry, backup = false, name = entry.name, failureCode = "RENAME_FINAL",
                )
            }
            journal.committed = true
            journal.save()
            recoverExport(journal, parent)
            runCatching { releaseTaskCaches(cachePaths) }
            exportSuccess(names)
        } catch (failure: Throwable) {
            // Reload the durable marker. A failed marker write can leave either version.
            try {
                val saved = loadExportJournal(journalFile, treeUri)
                if (saved != null) {
                    recoverExport(saved, parent)
                    if (saved.committed) {
                        runCatching { releaseTaskCaches(cachePaths) }
                        return exportSuccess(names)
                    }
                }
            } catch (recovery: Exception) {
                return recoveryFailure(recovery)
            }
            when (failure) {
                is OperationCanceledException -> exportCancelledResult()
                is ExportFailure -> exportFailure(failure.code, failure.file)
                else -> exportFailure("EXPORT_FAILED", "")
            }
        }
    }

    private fun recoveryFailure(failure: Exception): Map<String, Any?> =
        if (failure is ExportFailure) exportFailure(failure.code, failure.file)
        else exportFailure("ROLLBACK_FAILED", "")

    private inline fun readChunks(
        input: InputStream,
        cancellation: CancellationSignal,
        consume: (ByteArray, Int) -> Unit,
    ) {
        val buffer = ByteArray(COPY_BUFFER_BYTES)
        while (true) {
            cancellation.throwIfCanceled()
            val size = input.read(buffer)
            if (size < 0) return
            cancellation.throwIfCanceled()
            consume(buffer, size)
        }
    }

    private fun copyExportTemporary(
        source: File,
        name: String,
        temporary: Uri,
        cancellation: CancellationSignal,
        onProgress: (String, Int) -> Unit,
    ) {
        val expectedSize = source.length()
        val digest = MessageDigest.getInstance("SHA-256")
        var written = 0L
        val stream = contentResolver.openOutputStream(temporary, "w")
            ?: contentResolver.openOutputStream(temporary, "wt")
            ?: throw ExportFailure("OPEN_TEMPORARY", name)
        DigestOutputStream(BufferedOutputStream(stream, COPY_BUFFER_BYTES), digest).use { output ->
            source.inputStream().use { input ->
                readChunks(input, cancellation) { buffer, size ->
                    output.write(buffer, 0, size)
                    written += size
                    onProgress("export", size)
                }
            }
        }
        onProgress("verify", 0)
        if (written != expectedSize) throw ExportFailure("SHORT_WRITE", name)
        val reportedSize = documentSize(temporary)
        if (reportedSize != null && reportedSize != expectedSize) {
            throw ExportFailure("SIZE_MISMATCH", name)
        }
        val stored = documentDigest(temporary, cancellation) { size -> onProgress("verify", size) }
        if (stored == null || !stored.contentEquals(digest.digest())) {
            throw ExportFailure("HASH_MISMATCH", name)
        }
    }

    private fun journalDocument(journal: ExportJournal, id: String): Uri =
        DocumentsContract.buildDocumentUriUsingTree(journal.treeUri, id)

    private fun renameExportDocument(
        journal: ExportJournal,
        entry: ExportEntry,
        backup: Boolean,
        name: String,
        failureCode: String,
    ) {
        val id = checkNotNull(if (backup) entry.backupId else entry.productId)
        entry.pendingRenameId = id
        journal.save()
        val renamed = renameDocument(journalDocument(journal, id), name)
            ?: throw ExportFailure(failureCode, entry.name)
        val renamedId = DocumentsContract.getDocumentId(renamed)
        if (backup) entry.backupId = renamedId else entry.productId = renamedId
        entry.pendingRenameId = null
        journal.save()
        if (displayName(journalDocument(journal, renamedId)) != name) {
            throw ExportFailure(failureCode, entry.name)
        }
    }

    private fun recoverExport(journal: ExportJournal, parent: Uri) {
        val children = childEntries(journal.treeUri, parent)
            .associateBy { DocumentsContract.getDocumentId(it.uri) }
        val failureCode = if (journal.committed) "EXPORT_CLEANUP_FAILED" else "ROLLBACK_FAILED"
        for (entry in journal.entries.asReversed()) {
            // Some providers assign a new ID on rename. If a crash lost the
            // returned ID, there is no safe way to infer it from a filename.
            val pendingId = entry.pendingRenameId
            if (pendingId != null && pendingId !in children) {
                throw ExportFailure(failureCode, entry.name)
            }
            if (journal.committed) {
                deleteExportDocument(entry.backupId?.let { children[it] }, failureCode, entry.name)
                continue
            }
            deleteExportDocument(entry.productId?.let { children[it] }, failureCode, entry.name)
            entry.productId = null
            entry.pendingRenameId = null
            val backupId = entry.backupId
            if (backupId != null) {
                val backup = children[backupId] ?: throw ExportFailure(failureCode, entry.name)
                val originalName = checkNotNull(entry.originalName)
                if (backup.name != originalName) {
                    renameExportDocument(journal, entry, backup = true, name = originalName, failureCode = failureCode)
                }
                entry.backupId = null
            }
            journal.save()
        }
        journal.remove()
    }

    private fun deleteExportDocument(child: SafChild?, code: String, name: String) {
        if (child == null) return
        if (child.isDirectory || !runCatching {
                DocumentsContract.deleteDocument(contentResolver, child.uri)
            }.getOrDefault(false)
        ) {
            throw ExportFailure(code, name)
        }
    }

    private fun releaseTaskCaches(cachePaths: List<String>) {
        val filesRoot = filesDir.canonicalFile
        val roots = setOf(File(filesRoot, SAF_MIRROR_DIRECTORY), File(filesRoot, LEGACY_LINK_DIRECTORY))
        for (path in cachePaths) {
            val requested = File(path)
            val parent = requested.parentFile ?: continue
            val root = parent.canonicalFile
            if (root !in roots || isSymlink(root)) continue
            val directory = File(root, requested.name)
            if (directory.name == "." || directory.name == "..") continue
            if (!isSymlink(directory) && directory.canonicalFile.parentFile != root) continue
            deleteTree(directory)
            deleteTree(File(root, directory.name + ".complete"))
        }
    }

    private fun exportToken(): String = "%x-%x-%x".format(
        android.os.Process.myPid(),
        System.nanoTime(),
        EXPORT_SEQUENCE.incrementAndGet(),
    )

    private fun exportTemporaryName(name: String, token: String, index: Int): String =
        exportDerivedName(name, ".publishing-$index-$token")

    private fun exportBackupName(name: String, token: String, index: Int): String =
        exportDerivedName(name, ".backup-$index-$token")

    private fun truncateUtf8(text: String, maxBytes: Int): String {
        if (maxBytes <= 0 || text.isEmpty()) return ""
        val result = StringBuilder()
        var used = 0
        var offset = 0
        while (offset < text.length) {
            val codePoint = text.codePointAt(offset)
            val charCount = Character.charCount(codePoint)
            val piece = text.substring(offset, offset + charCount)
            val pieceBytes = piece.toByteArray(Charsets.UTF_8).size
            if (used + pieceBytes > maxBytes) break
            result.append(piece)
            used += pieceBytes
            offset += charCount
        }
        return result.toString()
    }

    private fun capUtf8DocumentName(name: String, maxBytes: Int, fallback: String): String {
        if (name.toByteArray(Charsets.UTF_8).size <= maxBytes) {
            return name
        }
        val dot = name.lastIndexOf('.')
        if (dot > 0 && dot < name.length - 1) {
            val ext = name.substring(dot)
            val extBytes = ext.toByteArray(Charsets.UTF_8).size
            if (extBytes < maxBytes) {
                val stem = truncateUtf8(name.substring(0, dot), maxBytes - extBytes)
                    .trimEnd(' ', '.')
                if (stem.isNotEmpty()) {
                    return stem + ext
                }
            }
        }
        return truncateUtf8(name, maxBytes).trimEnd(' ', '.').ifEmpty { fallback }
    }

    /// Keeps the transaction suffix inside the SAF display-name bound even when
    /// the product name is long; the committed document is renamed back to the
    /// exact product name.
    private fun exportDerivedName(name: String, suffix: String): String {
        val cleanName = safeSafDocumentName(name, ENTRY_FALLBACK_NAME)
        val cleanSuffix = suffix
            .filterNot { it in FAT_INVALID_CHARS || it.code < 0x20 || it.code == 0x7f }
        val suffixBytes = cleanSuffix.toByteArray(Charsets.UTF_8).size
        val stemBudget = (MAX_SAF_NAME_BYTES - suffixBytes).coerceAtLeast(1)
        val stem = truncateUtf8(cleanName, stemBudget).trimEnd(' ', '.').ifEmpty { ENTRY_FALLBACK_NAME }
        return capUtf8DocumentName(stem + cleanSuffix, MAX_SAF_NAME_BYTES, ENTRY_FALLBACK_NAME)
    }

    /// SAF display-name sanitizer for the user-visible product name.
    ///
    /// Unlike local mirror names it preserves the full product name within SAF byte limits.
    private fun safeSafDocumentName(raw: String?, fallback: String): String {
        val cleaned = raw.orEmpty()
            .map { character ->
                if (character in FAT_INVALID_CHARS ||
                    character.code < 0x20 || character.code == 0x7f
                ) {
                    '_'
                } else {
                    character
                }
            }
            .joinToString("")
            .trim()
            .trim('.')
        val valid = when {
            cleaned.isEmpty() -> fallback
            cleaned == "." || cleaned == ".." -> fallback
            else -> cleaned
        }
        return capUtf8DocumentName(valid, MAX_SAF_NAME_BYTES, fallback)
    }

    private fun exportFailure(code: String, file: String): Map<String, Any?> = mapOf(
        "ok" to false,
        "cancelled" to false,
        "failureCode" to code,
        "failureFile" to file,
        "exported" to emptyList<String>(),
        "freedBytes" to 0L,
    )

    private fun exportCancelledResult(): Map<String, Any?> = mapOf(
        "ok" to false,
        "cancelled" to true,
        "failureCode" to "CANCELLED",
        "failureFile" to "",
        "exported" to emptyList<String>(),
        "freedBytes" to 0L,
    )

    private fun exportSuccess(names: List<String>): Map<String, Any?> = mapOf(
        "ok" to true,
        "cancelled" to false,
        "failureCode" to "",
        "failureFile" to "",
        "exported" to names,
        "freedBytes" to 0L,
    )

    private fun renameDocument(uri: Uri, name: String): Uri? =
        runCatching { DocumentsContract.renameDocument(contentResolver, uri, name) }.getOrNull()

    private fun documentSize(uri: Uri): Long? = runCatching {
        contentResolver.query(
            uri,
            arrayOf(DocumentsContract.Document.COLUMN_SIZE),
            null,
            null,
            null,
        )?.use { cursor ->
            if (!cursor.moveToFirst() || cursor.isNull(0)) null else cursor.getLong(0)
        }
    }.getOrNull()

    private fun documentDigest(uri: Uri, cancellation: CancellationSignal, onBytes: (Int) -> Unit): ByteArray? {
        val digest = MessageDigest.getInstance("SHA-256")
        val input = runCatching { contentResolver.openInputStream(uri) }.getOrNull()
            ?: return null
        try {
            input.use { stream ->
                readChunks(stream, cancellation) { buffer, size ->
                    digest.update(buffer, 0, size)
                    onBytes(size)
                }
            }
        } catch (failure: OperationCanceledException) {
            throw failure
        } catch (_: Throwable) {
            return null
        }
        return digest.digest()
    }

    // Only the Android shell can open APK assets. Rust verifies and installs the TTC.
    private fun ensureRuntimeFonts(): Map<String, Any?> = runCatching {
        val files = filesDir.canonicalFile
        val directory = File(File(files, RUNTIME_DIRECTORY), FONT_DIRECTORY)
        val target = File(directory, RUNTIME_FONT_NAME)
        val marker = File(directory, "." + RUNTIME_FONT_NAME + ".sha256")
        val packageStamp = packageUpdateStamp()
        val markerStamp = runCatching { marker.readText().substringBefore(':') }.getOrDefault("")
        if (target.isFile && target.length() > 0L && markerStamp == packageStamp) {
            return@runCatching mapOf("path" to target.canonicalPath, "installed" to false)
        }
        val asset = assets.open(FONT_ASSET).use { it.readBytes() }
        mapOf("filesDir" to files.path, "packageStamp" to packageStamp, "asset" to asset)
    }.getOrElse { failure ->
        mapOf(
            "path" to null,
            "installed" to false,
            "error" to (failure.message ?: "Cannot install the bundled menu font"),
        )
    }


    /// Explicit user-confirmed recovery for caches left by older versions.
    ///
    /// Only known rebuildable app-private copies (SAF mirrors, legacy link trees
    /// and the old output folder) are removed. User-granted SAF folders, the
    /// unfinished task workspace and exported ISOs are never touched, and this
    /// entry never replaces the shared finish of the current task.
    private fun packageUpdateStamp(): String = runCatching {
        packageManager.getPackageInfo(packageName, 0).lastUpdateTime.toString()
    }.getOrDefault("unknown")

    private fun cleanupInternalCaches(): Map<String, Any?> = runCatching {
        var freed = 0L
        val deleted = mutableListOf<String>()
        val filesRoot = filesDir.canonicalFile
        for (name in INTERNAL_CACHE_DIRECTORIES) {
            val directory = File(filesRoot, name)
            if (!isSymlink(directory)) {
                if (!directory.exists()) continue
                check(directory.canonicalFile == directory) { "Cache path escapes filesDir: $directory" }
            }
            freed += treeBytes(directory)
            deleteTree(directory)
            deleted.add(name)
        }
        UpdateCoordinator.cleanupIfIdle {
            val updatesDirectory = File(filesRoot, UpdateDownloader.UPDATES_DIRECTORY)
            if (updatesDirectory.exists() || isSymlink(updatesDirectory)) {
                freed += treeBytes(updatesDirectory)
                UpdateDownloader.clearUpdatesDir(applicationContext)
                deleted.add(UpdateDownloader.UPDATES_DIRECTORY)
            }
        }
        val buildUnfinished = File(File(filesRoot, "build"), "unfinished-task").exists()
        if (activeIoCancellation.get() == null && !buildUnfinished) {
            val journals = File(filesRoot, EXPORT_JOURNAL_DIRECTORY)
            if (isSymlink(journals)) {
                deleteTree(journals)
                deleted.add(EXPORT_JOURNAL_DIRECTORY)
            } else if (journals.exists()) {
                check(journals.canonicalFile == journals) { "Cache path escapes filesDir: $journals" }
                freed += treeBytes(journals)
                deleteTree(journals)
                deleted.add(EXPORT_JOURNAL_DIRECTORY)
            }
        }
        mapOf("ok" to true, "freedBytes" to freed, "deleted" to deleted)
    }.getOrElse { failure ->
        mapOf(
            "ok" to false,
            "freedBytes" to 0L,
            "deleted" to emptyList<String>(),
            "error" to (failure.message ?: "Cannot clean the internal caches"),
        )
    }

    private fun treeBytes(file: File): Long {
        if (isSymlink(file)) return 0L
        if (!file.isDirectory) {
            return if (file.isFile) file.length() else 0L
        }
        return file.listFiles()?.sumOf(::treeBytes) ?: 0L
    }

    private fun postIoProgress(method: String, payload: Map<String, Any?>) {
        val channel = methodChannel ?: return
        runOnUiThread {
            runCatching { channel.invokeMethod(method, payload) }
        }
    }

    private fun childEntries(treeUri: Uri, parent: Uri): List<SafChild> {
        val parentId = DocumentsContract.getDocumentId(parent)
        val childrenUri = DocumentsContract.buildChildDocumentsUriUsingTree(treeUri, parentId)
        val entries = mutableListOf<SafChild>()
        val cursor = contentResolver.query(
            childrenUri,
            arrayOf(
                DocumentsContract.Document.COLUMN_DOCUMENT_ID,
                DocumentsContract.Document.COLUMN_DISPLAY_NAME,
                DocumentsContract.Document.COLUMN_MIME_TYPE,
            ),
            null,
            null,
            null,
        ) ?: error("Cannot query the granted output directory")
        cursor.use {
            while (cursor.moveToNext()) {
                val documentId = cursor.getString(0)
                val displayName = cursor.getString(1)
                if (documentId != null && displayName != null) {
                    val uri = DocumentsContract.buildDocumentUriUsingTree(treeUri, documentId)
                    entries.add(SafChild(
                        uri,
                        displayName,
                        cursor.getString(2) == DocumentsContract.Document.MIME_TYPE_DIR,
                    ))
                }
            }
        }
        return entries
    }

    private fun createDocument(parent: Uri, mimeType: String, name: String): Uri? =
        runCatching {
            DocumentsContract.createDocument(contentResolver, parent, mimeType, name)
        }.getOrNull()

    private fun mimeTypeFor(name: String): String {
        URLConnection.guessContentTypeFromName(name)?.let { return it }
        return when (name.substringAfterLast('.', "").lowercase()) {
            "flac" -> "audio/flac"
            "xml" -> "application/xml"
            "png" -> "image/png"
            "jpg", "jpeg" -> "image/jpeg"
            else -> "application/octet-stream"
        }
    }

    private fun displayName(uri: Uri): String? = runCatching {
        contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
            ?.use { cursor ->
                if (cursor.moveToFirst()) cursor.getString(0) else null
            }
    }.getOrNull()

    private fun safeFontName(raw: String?): String? {
        val name = raw?.substringAfterLast('/')?.substringAfterLast('\\')?.trim().orEmpty()
        if (name.isEmpty()) {
            return null
        }
        val extension = name.substringAfterLast('.', "").lowercase()
        if (extension !in FONT_EXTENSIONS) {
            return null
        }
        val stem = name.substringBeforeLast('.')
            .replace(Regex("[^A-Za-z0-9._-]"), "_")
            .trim('_', '.')
            .take(MAX_FONT_STEM)
        return "${stem.ifEmpty { "font" }}.$extension"
    }

    private fun uniqueFontFile(directory: File, name: String): File {
        val stem = name.substringBeforeLast('.')
        val extension = name.substringAfterLast('.')
        var candidate = File(directory, name)
        var index = 1
        while (candidate.exists()) {
            candidate = File(directory, "$stem-$index.$extension")
            index++
        }
        return candidate
    }

    private fun copyWithinByteLimit(input: InputStream, output: OutputStream, maxBytes: Int): Boolean {
        val buffer = ByteArray(64 * 1024)
        var remaining = maxBytes
        while (true) {
            val size = input.read(buffer, 0, minOf(buffer.size, remaining + 1))
            if (size == -1) return true
            if (size > remaining) return false
            output.write(buffer, 0, size)
            remaining -= size
        }
    }

    private fun importFont(uri: Uri): String? {
        val fallbackName = runCatching {
            uri.lastPathSegment?.let { Uri.decode(it) }
        }.getOrNull()
        val safeName = safeFontName(displayName(uri) ?: fallbackName) ?: return null
        val directory = File(filesDir, FONT_DIRECTORY)
        if (!directory.isDirectory && !directory.mkdirs()) {
            return null
        }
        val target = uniqueFontFile(directory, safeName)
        val temporary = File(directory, "${target.name}.part")
        val copied = runCatching {
            contentResolver.openInputStream(uri)?.use { input ->
                temporary.outputStream().use { output ->
                    copyWithinByteLimit(input, output, MAX_FONT_BYTES)
                }
            } == true
        }.getOrDefault(false)
        if (!copied || temporary.length() == 0L) {
            temporary.delete()
            return null
        }
        if (!temporary.renameTo(target)) {
            temporary.delete()
            return null
        }
        return target.absolutePath
    }

    @Suppress("DEPRECATION")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        when (requestCode) {
            REQUEST_DIRECTORY -> {
                val result = directoryResult ?: return
                directoryResult = null
                val linkForNative = directoryLinkForNative
                directoryLinkForNative = false
                val uri = data?.data
                if (resultCode != RESULT_OK || uri == null) {
                    result.success(null)
                    return
                }
                persistTreePermission(uri, write = !linkForNative)
                // Return the selection immediately. Copying the tree into the
                // app-private mirror happens when a task starts, so picking a
                // large folder never looks like an ignored selection.
                result.success(selectionOf(uri))
            }
            REQUEST_OPEN_PROFILE -> {
                val result = openProfileResult ?: return
                openProfileResult = null
                val uri = data?.data
                if (resultCode != RESULT_OK || uri == null) {
                    result.success(null)
                    return
                }
                safExecutor.execute {
                    val text = runCatching {
                        contentResolver.openInputStream(uri)?.use { input ->
                            val bytes = ByteArrayOutputStream()
                            if (!copyWithinByteLimit(input, bytes, MAX_PROFILE_BYTES)) return@use null
                            bytes.toString(Charsets.UTF_8.name())
                        }
                    }.getOrNull()
                    runOnUiThread { result.success(text) }
                }
            }
            REQUEST_SAVE_PROFILE, REQUEST_SAVE_TEXT -> {
                val pending = pendingTextSaves.remove(requestCode) ?: return
                val uri = data?.data
                if (resultCode != RESULT_OK || uri == null) {
                    pending.result.success(false)
                    return
                }
                safExecutor.execute {
                    val saved = runCatching {
                        val stream = runCatching {
                            contentResolver.openOutputStream(uri, "wt")
                        }.getOrNull()
                            ?: runCatching { contentResolver.openOutputStream(uri, "w") }.getOrNull()
                            ?: contentResolver.openOutputStream(uri)
                        stream?.use { output ->
                            if (output is java.io.FileOutputStream) {
                                runCatching { output.channel.truncate(0L) }
                            }
                            output.write(pending.content.toByteArray(Charsets.UTF_8))
                            output.flush()
                        } != null
                    }.getOrDefault(false)
                    runOnUiThread { pending.result.success(saved) }
                }
            }
            REQUEST_PICK_FONT -> {
                val result = pickFontResult ?: return
                pickFontResult = null
                val uri = data?.data
                if (resultCode != RESULT_OK || uri == null) {
                    result.success(null)
                    return
                }
                safExecutor.execute {
                    val imported = runCatching { importFont(uri) }.getOrNull()
                    runOnUiThread { result.success(imported) }
                }
            }
            REQUEST_INSTALL_UNKNOWN_SOURCES -> UpdateCoordinator.onUnknownSourcesResult()
        }
    }

    @Suppress("DEPRECATION")
    private fun treeUriForPath(path: String?): Uri? {
        val value = path?.trim().orEmpty()
        if (value.isEmpty()) {
            return null
        }
        val root = Environment.getExternalStorageDirectory().absolutePath.trimEnd('/')
        val document = when {
            value == root -> "primary:"
            value.startsWith("$root/") -> "primary:" + value.removePrefix("$root/")
            value.startsWith("/storage/") -> {
                val parts = value.removePrefix("/storage/").split("/", limit = 2)
                val volume = parts[0]
                if (volume.isEmpty() || volume == "emulated") {
                    return null
                }
                if (parts.size < 2 || parts[1].isEmpty()) "$volume:" else "$volume:" + parts[1]
            }
            else -> return null
        }
        return runCatching {
            DocumentsContract.buildTreeDocumentUri(EXTERNAL_STORAGE_AUTHORITY, document)
        }.getOrNull()
    }

    @Suppress("DEPRECATION")
    private fun treeDisplayPath(uri: Uri): String? = runCatching {
        val document = DocumentsContract.getTreeDocumentId(uri)
        val parts = document.split(":", limit = 2)
        val base = when (parts[0]) {
            "primary", "home" -> Environment.getExternalStorageDirectory().absolutePath
            else -> "/storage/" + parts[0]
        }
        if (parts.size < 2 || parts[1].isEmpty()) base else "$base/" + parts[1]
    }.getOrNull()

    private fun appVersion(result: MethodChannel.Result) {
        runCatching {
            val info = packageManager.getPackageInfo(packageName, 0)
            @Suppress("DEPRECATION")
            val code = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
                info.longVersionCode
            } else {
                info.versionCode.toLong()
            }
            result.success(
                mapOf(
                    "versionName" to (info.versionName ?: ""),
                    "versionCode" to code,
                ),
            )
        }.getOrElse {
            result.error("APP_VERSION", it.message ?: "Cannot read the package version", null)
        }
    }

    private fun handleUpdateIntent(intent: Intent?) {
        val action = intent?.action ?: return
        if (action != ACTION_START_UPDATE_DOWNLOAD && action != ACTION_INSTALL_UPDATE_APK) return
        intent.action = null
        val token = runCatching { intent.getStringExtra(EXTRA_ACTION_TOKEN) }.getOrNull() ?: return
        UpdateCoordinator.consumeAction(action, token)
    }

    private fun startUpdateDownloadCall(call: MethodCall, result: MethodChannel.Result) {
        val args = call.arguments as? Map<*, *>
        val url = args?.get("url") as? String
        val request = parseUpdateRequest(args, url)
        result.success(request != null && UpdateCoordinator.startDownload(request))
    }

    private fun showUpdateNotification(call: MethodCall, result: MethodChannel.Result) {
        val args = call.arguments as? Map<*, *>
        val title = args?.get("title")
        val text = args?.get("text")
        val url = args?.get("downloadUrl")
        if (title !is String || text !is String || url !is String) {
            return result.error("INVALID_ARGUMENTS", "title, text, and downloadUrl must be strings", null)
        }
        val request = parseUpdateRequest(args, url)
        result.success(
            request != null && UpdateCoordinator.showUpdateNotification(request, title, text),
        )
    }

    private fun parseUpdateRequest(args: Map<*, *>?, url: String?): UpdateDownloader.Request? {
        if (args == null || url == null) return null
        val validated = UpdateDownloader.validateUpdateUrl(url) ?: return null
        val version = args["version"]
        if (version != null && version != validated.version) return null
        val hash = args["expectedSha256"] as? String ?: return null
        val size = args["expectedSize"]
        if (size != null && size !is Int && size !is Long) return null
        for (key in listOf("notificationTitle", "verifyingText", "readyTitle", "readyText")) {
            val value = args[key]
            if (value != null && value !is String) return null
        }
        val candidateUrlsArg = args["candidateUrls"]
        val candidateUrls = if (candidateUrlsArg == null) {
            listOf(validated.url)
        } else {
            val entries = candidateUrlsArg as? List<*> ?: return null
            val unique = linkedSetOf<String>()
            for (entry in entries) {
                if (entry !is String) return null
                val candidate = UpdateDownloader.validateUpdateUrl(entry) ?: return null
                if (candidate.version != validated.version ||
                    candidate.fileName != validated.fileName
                ) {
                    return null
                }
                unique.add(candidate.url)
            }
            if (unique.isEmpty()) return null
            val deduped = unique.toList()
            if (deduped.first() != validated.url) return null
            deduped
        }
        return UpdateDownloader.Request(
            url = validated.url,
            version = validated.version,
            expectedSha256 = hash.lowercase(),
            expectedSize = (size as? Number)?.toLong(),
            notificationTitle = (args["notificationTitle"] as? String).orEmpty(),
            verifyingText = (args["verifyingText"] as? String).orEmpty(),
            readyTitle = (args["readyTitle"] as? String).orEmpty(),
            readyText = (args["readyText"] as? String).orEmpty(),
            candidateUrls = candidateUrls,
        ).takeIf { it.isValid() }
    }

    internal fun emitUpdateProgress(payload: Map<String, Any>) {
        methodChannel?.invokeMethod("updateDownloadProgress", payload)
    }

    internal fun openUnknownSourcesSettings() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val intent = Intent(
                Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                Uri.parse("package:$packageName"),
            )
            startActivityForResult(intent, REQUEST_INSTALL_UNKNOWN_SOURCES)
        }
    }

    internal fun launchPackageInstaller(apk: File) {
        val intent = Intent(Intent.ACTION_VIEW)
            .setDataAndType(UpdateApkProvider.uriFor(this, apk), UpdateApkProvider.MIME_TYPE)
            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        startActivity(intent)
    }

    /**
     * Material You seed: the wallpaper-derived accent tone 500 on Android 12+.
     * Older systems have no dynamic palette and keep the app's brand colors.
     */
    private fun systemAccentColor(): Int? {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S) {
            return null
        }
        return runCatching { getColor(android.R.color.system_accent1_500) }.getOrNull()
    }

    /**
     * Full 5-palette Material You seeds (Android 12+) so primary, secondary,
     * tertiary, neutral and neutralVariant tones follow the user's wallpaper.
     */
    private fun systemDynamicPalette(): Map<String, Any>? {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S) {
            return null
        }
        return runCatching {
            val palette = mutableMapOf<String, Any>(
                "primary" to getColor(android.R.color.system_accent1_500),
                "secondary" to getColor(android.R.color.system_accent2_500),
                "tertiary" to getColor(android.R.color.system_accent3_500),
                "neutral" to getColor(android.R.color.system_neutral1_500),
                "neutralVariant" to getColor(android.R.color.system_neutral2_500),
            )
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
                val lightRoles = linkedMapOf<String, Int>()
                val darkRoles = linkedMapOf<String, Int>()

                fun addRole(
                    role: String,
                    resourceName: String,
                    light: Boolean = true,
                    dark: Boolean = true,
                ) {
                    val resourceId = resources.getIdentifier(resourceName, "color", "android")
                    if (resourceId == 0) {
                        return
                    }
                    val color = runCatching { getColor(resourceId) }.getOrNull() ?: return
                    if (light) {
                        lightRoles[role] = color
                    }
                    if (dark) {
                        darkRoles[role] = color
                    }
                }

                val adaptiveRoles = linkedMapOf(
                    "primary" to "primary",
                    "onPrimary" to "on_primary",
                    "primaryContainer" to "primary_container",
                    "onPrimaryContainer" to "on_primary_container",
                    "secondary" to "secondary",
                    "onSecondary" to "on_secondary",
                    "secondaryContainer" to "secondary_container",
                    "onSecondaryContainer" to "on_secondary_container",
                    "tertiary" to "tertiary",
                    "onTertiary" to "on_tertiary",
                    "tertiaryContainer" to "tertiary_container",
                    "onTertiaryContainer" to "on_tertiary_container",
                    "error" to "error",
                    "onError" to "on_error",
                    "errorContainer" to "error_container",
                    "onErrorContainer" to "on_error_container",
                    "surface" to "surface",
                    "onSurface" to "on_surface",
                    "surfaceDim" to "surface_dim",
                    "surfaceBright" to "surface_bright",
                    "surfaceContainerLowest" to "surface_container_lowest",
                    "surfaceContainerLow" to "surface_container_low",
                    "surfaceContainer" to "surface_container",
                    "surfaceContainerHigh" to "surface_container_high",
                    "surfaceContainerHighest" to "surface_container_highest",
                    "onSurfaceVariant" to "on_surface_variant",
                    "outline" to "outline",
                    "outlineVariant" to "outline_variant",
                    "inverseSurface" to "inverse_surface",
                    "onInverseSurface" to "inverse_on_surface",
                    "inversePrimary" to "inverse_primary",
                )
                for ((role, token) in adaptiveRoles) {
                    addRole(role, "system_${token}_light", light = true, dark = false)
                    addRole(role, "system_${token}_dark", light = false, dark = true)
                }

                val fixedRoles = linkedMapOf(
                    "primaryFixed" to "system_primary_fixed",
                    "primaryFixedDim" to "system_primary_fixed_dim",
                    "onPrimaryFixed" to "system_on_primary_fixed",
                    "onPrimaryFixedVariant" to "system_on_primary_fixed_variant",
                    "secondaryFixed" to "system_secondary_fixed",
                    "secondaryFixedDim" to "system_secondary_fixed_dim",
                    "onSecondaryFixed" to "system_on_secondary_fixed",
                    "onSecondaryFixedVariant" to "system_on_secondary_fixed_variant",
                    "tertiaryFixed" to "system_tertiary_fixed",
                    "tertiaryFixedDim" to "system_tertiary_fixed_dim",
                    "onTertiaryFixed" to "system_on_tertiary_fixed",
                    "onTertiaryFixedVariant" to "system_on_tertiary_fixed_variant",
                )
                for ((role, resourceName) in fixedRoles) {
                    addRole(role, resourceName)
                }

                if (lightRoles.isNotEmpty()) {
                    palette["roles"] = linkedMapOf(
                        "light" to lightRoles,
                        "dark" to darkRoles,
                    )
                }
            }
            palette
        }.getOrNull()
    }

    private fun notifySystemPaletteChanged() {
        runCatching {
            methodChannel?.invokeMethod("systemPaletteChanged", systemDynamicPalette())
        }
    }

    private fun openUpdateUrl(call: MethodCall, result: MethodChannel.Result) {
        val url = call.argument<String>("url").orEmpty()
        val target = updateDownloadUri(url)
        if (target == null) {
            result.success(false)
            return
        }
        result.success(
            runCatching {
                startActivity(
                    Intent(Intent.ACTION_VIEW, target)
                        .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
                )
            }.isSuccess,
        )
    }

    /**
     * Only pinned Android ARM64 release assets from the allowlist shared with
     * [UpdateDownloader] are accepted:
     * - https://github.com/Yuzuriha03/DVD-Audio-Maker/releases/download/<tag>/DVD-Audio-Maker-<tag>-android-arm64.apk
     * - https://gh-proxy.com/https://github.com/Yuzuriha03/DVD-Audio-Maker/releases/download/<tag>/...
     * - https://gh-proxy.org/https://github.com/Yuzuriha03/DVD-Audio-Maker/releases/download/<tag>/...
     * - https://dvda.maphymistry.com/releases/download/<tag>/DVD-Audio-Maker-<tag>-android-arm64.apk
     * Candidate URL generation and ordering come from the Rust update core;
     * Kotlin enforces this pinned security allowlist for every candidate. Each
     * URL must use a numeric tag, no query/fragment/userinfo and no encoded
     * path differences. Everything else is rejected so update actions can
     * never open an arbitrary URL.
     */
    private fun updateDownloadUri(raw: String): Uri? {
        return UpdateDownloader.validateUpdateUrl(raw)?.let { validated ->
            runCatching { Uri.parse(validated.url) }.getOrNull()
        }
    }

    private fun createNotificationChannel() {
        BuildForegroundService.ensureNotificationChannel(this)
    }

    private fun updateStatusNotification(payload: NotificationPayload) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
            checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
        ) {
            pendingNotification = payload
            if (!notificationPermissionRequested) {
                notificationPermissionRequested = true
                requestPermissions(
                    arrayOf(Manifest.permission.POST_NOTIFICATIONS),
                    REQUEST_NOTIFICATIONS,
                )
            }
            return
        }
        postStatusNotification(payload)
    }

    private fun postStatusNotification(payload: NotificationPayload) {
        if (payload.ongoing) {
            val started = runCatching {
                BuildForegroundService.startOrUpdate(
                    context = this,
                    title = payload.title,
                    text = payload.text,
                    progress = payload.progress,
                )
            }
            if (started.isFailure) {
                val notification = BuildForegroundService.buildNotification(
                    context = this,
                    title = payload.title,
                    text = payload.text,
                    progress = payload.progress,
                    ongoing = true,
                )
                runCatching {
                    getSystemService(NotificationManager::class.java)
                        ?.notify(BuildForegroundService.NOTIFICATION_ID, notification)
                }
            }
        } else {
            BuildForegroundService.complete(
                context = this,
                title = payload.title,
                text = payload.text,
                progress = payload.progress,
            )
        }
    }

    companion object {
        private const val CHANNEL = "dvda/platform"
        private const val PROJECT_HOME_URL = "https://github.com/Yuzuriha03/DVD-Audio-Maker"
        const val ACTION_START_UPDATE_DOWNLOAD = "com.dvda.maker.action.START_UPDATE_DOWNLOAD"
        const val ACTION_INSTALL_UPDATE_APK = "com.dvda.maker.action.INSTALL_UPDATE_APK"
        const val EXTRA_ACTION_TOKEN = "actionToken"
        private const val REQUEST_INSTALL_UNKNOWN_SOURCES = 45
        private const val REQUEST_NOTIFICATIONS = 16
        private const val DEFAULT_PROFILE_NAME = "dvda-profile.json"
        private const val MAX_PROFILE_BYTES = 2 * 1024 * 1024
        private const val DEFAULT_TEXT_NAME = "dvda-log.txt"
        private const val DEFAULT_TEXT_MIME = "text/plain"
        private const val EXTERNAL_STORAGE_AUTHORITY = "com.android.externalstorage.documents"
        private const val REQUEST_DIRECTORY = 11
        private const val REQUEST_SAVE_PROFILE = 12
        private const val REQUEST_OPEN_PROFILE = 13
        private const val REQUEST_SAVE_TEXT = 14
        private const val REQUEST_PICK_FONT = 15
        private const val FONT_DIRECTORY = "fonts"
        private const val MAX_FONT_STEM = 64
        private const val MAX_FONT_BYTES = 32 * 1024 * 1024
        private const val SAF_MIRROR_DIRECTORY = "saf-mirror"
        private const val LEGACY_LINK_DIRECTORY = "saf-links"
        private const val TREE_KEY_BYTES = 12
        private const val MAX_SAF_DEPTH = 32
        private const val MAX_SAF_ENTRIES = 4096
        private const val MAX_SAF_NAME_BYTES = 255
        private const val ENTRY_FALLBACK_NAME = "item"
        private const val RUNTIME_DIRECTORY = "runtime"
        private const val FONT_ASSET = "fonts/DvdaNotoCJK-Regular.ttc.xz"
        private const val RUNTIME_FONT_NAME = "DvdaNotoCJK-Regular.ttc"
        private const val COPY_BUFFER_BYTES = 512 * 1024
        private const val PROGRESS_INTERVAL_MS = 150L
        private const val MIRROR_SPACE_MARGIN_BYTES = 64L * 1024 * 1024
        private const val EXPORT_JOURNAL_DIRECTORY = "saf-export-journals"
        private const val MIRROR_STAGING_DIRECTORY = "saf-mirror-staging"
        private val FAT_INVALID_CHARS = setOf('<', '>', ':', '"', '/', '\\', '|', '?', '*')
        private val INTERNAL_CACHE_DIRECTORIES = listOf(
            SAF_MIRROR_DIRECTORY,
            LEGACY_LINK_DIRECTORY,
            MIRROR_STAGING_DIRECTORY,
            "output",
        )
        private val FONT_EXTENSIONS = setOf("ttf", "otf", "ttc")
        private val FONT_MIME_TYPES = arrayOf(
            "font/ttf",
            "font/otf",
            "font/ttc",
            "font/collection",
            "application/x-font-ttf",
            "application/x-font-opentype",
            "application/x-font-truetype",
            "application/vnd.ms-opentype",
            "application/font-sfnt",
            "application/octet-stream",
        )
        private val safExecutor = Executors.newSingleThreadExecutor()
        private val EXPORT_SEQUENCE = AtomicLong(0)
    }
}
