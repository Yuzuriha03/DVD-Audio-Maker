package com.dvda.maker

import android.Manifest
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.system.ErrnoException
import android.system.Os
import android.system.OsConstants
import java.io.BufferedOutputStream
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.lang.ref.WeakReference
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest
import java.security.SecureRandom
import java.util.UUID
import java.util.concurrent.CancellationException
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import javax.net.ssl.HttpsURLConnection

/** Each worker owns its connection and temporary file, even during a retry. */
internal class UpdateDownloader(
    private val appContext: Context,
    val id: Long,
    val request: Request,
) {
    data class Request(
        val url: String,
        val version: String,
        val expectedSha256: String,
        val expectedSize: Long?,
        val notificationTitle: String,
        val verifyingText: String,
        val readyTitle: String,
        val readyText: String,
        val candidateUrls: List<String> = listOf(url),
    ) {
        fun isValid(): Boolean {
            if (!SHA256_HEX.matches(expectedSha256)) return false
            if (expectedSize != null && expectedSize !in 1L..MAX_APK_BYTES) return false
            val primary = validateUpdateUrl(url) ?: return false
            if (primary.version != version) return false
            if (candidateUrls.isEmpty()) return false
            val normalizedFirst = validateUpdateUrl(candidateUrls.first())?.url ?: return false
            if (normalizedFirst != primary.url) return false
            val seen: MutableSet<String> = mutableSetOf()
            for (candidate in candidateUrls) {
                val validated = validateUpdateUrl(candidate) ?: return false
                if (validated.version != primary.version || validated.fileName != primary.fileName) {
                    return false
                }
                if (!seen.add(validated.url)) return false
            }
            return true
        }
    }

    data class ValidatedUrl(
        val url: String,
        val version: String,
        val fileName: String,
    )

    data class CandidateEndpoint(
        val url: String,
        val allowGitHubRedirects: Boolean,
        val connectTimeoutMs: Int,
    )

    private val deadline = SystemClock.elapsedRealtime() + DOWNLOAD_TIMEOUT_MS
    @Volatile private var cancelled = false
    @Volatile private var connection: HttpsURLConnection? = null

    fun start() {
        require(request.isValid())
        val timeout = timer.schedule({
            UpdateCoordinator.failed(id, "Update download timed out")
        }, DOWNLOAD_TIMEOUT_MS, TimeUnit.MILLISECONDS)
        try {
            executor.execute {
                try {
                    executeDownload()
                } finally {
                    timeout.cancel(false)
                }
            }
        } catch (failure: Exception) {
            timeout.cancel(false)
            throw failure
        }
    }

    fun cancel() {
        cancelled = true
        val pending = connection ?: return
        executor.execute { runCatching { pending.disconnect() } }
    }

    private fun executeDownload() {
        var tempFile: File? = null
        try {
            checkActive()
            val validated = validateUpdateUrl(request.url) ?: throw IOException("Invalid update URL")
            val expectedSize = request.expectedSize
            val updatesDirectory = updatesDirectory(appContext, create = true)
                ?: throw IOException("Update cache directory is unavailable or unsafe")
            val target = File(updatesDirectory, validated.fileName)
            if (request.candidateUrls.isEmpty()) {
                throw IOException("Refusing unpinned update endpoint")
            }
            val candidates = request.candidateUrls.map { rawUrl ->
                endpointFor(rawUrl) ?: throw IOException("Refusing unpinned update endpoint")
            }
            var lastFailure: IOException? = null
            var attempted = 0
            for (candidate in candidates) {
                checkActive()
                if (attempted > 0) {
                    UpdateCoordinator.progress(id, "downloading", 0L, expectedSize ?: -1L)
                }
                attempted += 1
                val temporary = File(updatesDirectory, ".tmp-${UUID.randomUUID()}.apk")
                try {
                    if (!temporary.createNewFile()) {
                        throw IOException("Cannot create update temporary file")
                    }
                    tempFile = temporary
                    downloadCandidate(candidate, validated, temporary, expectedSize)
                    checkActive()
                    verifyArchive(temporary)
                    UpdateCoordinator.publish(id, target) {
                        checkActive()
                        Os.rename(temporary.path, target.path)
                        tempFile = null
                        cleanupStaleFiles(updatesDirectory, keep = target)
                    }
                    return
                } catch (failure: IOException) {
                    lastFailure = failure
                    if (tempFile === temporary) {
                        tempFile = null
                        runCatching { temporary.delete() }
                    }
                } catch (failure: Exception) {
                    if (tempFile === temporary) {
                        tempFile = null
                        runCatching { temporary.delete() }
                    }
                    throw failure
                }
            }
            throw lastFailure ?: IOException("Update download failed")
        } catch (_: CancellationException) {
            // The coordinator already emitted cancellation or timeout for this generation.
        } catch (failure: Exception) {
            UpdateCoordinator.failed(id, failure.message ?: "Update download failed")
        } finally {
            runCatching { tempFile?.delete() }
            runCatching { connection?.disconnect() }
            connection = null
        }
    }

    private fun downloadCandidate(
        candidate: CandidateEndpoint,
        validated: ValidatedUrl,
        temporary: File,
        expectedSize: Long?,
    ) {
        val initialUrl = runCatching { URL(candidate.url) }.getOrNull()
            ?: throw IOException("Invalid update endpoint")
        if (initialUrl.protocol != "https" ||
            initialUrl.userInfo != null ||
            (initialUrl.port != -1 && initialUrl.port != 443) ||
            initialUrl.query != null ||
            initialUrl.ref != null
        ) {
            throw IOException("Refusing unpinned update endpoint")
        }
        val endpointPath = initialUrl.path ?: throw IOException("Invalid update endpoint")
        val root = ALLOWED_ROOTS.firstOrNull { pinned ->
            initialUrl.host == pinned.host && endpointPath.startsWith(pinned.pathPrefix)
        } ?: throw IOException("Refusing unpinned update endpoint")
        if (root.allowGitHubRedirects != candidate.allowGitHubRedirects ||
            root.connectTimeoutMs != candidate.connectTimeoutMs
        ) {
            throw IOException("Refusing unpinned update endpoint")
        }
        val validatedEndpoint = validateUpdateUrl(candidate.url)
            ?: throw IOException("Refusing unpinned update endpoint")
        if (validatedEndpoint.version != validated.version ||
            validatedEndpoint.fileName != validated.fileName
        ) {
            throw IOException("Refusing unpinned update endpoint")
        }
        var currentUrl = initialUrl
        val expectedHost = root.host
        var directAttempt = true
        var redirectHops = 0

        while (true) {
            checkActive()
            var https: HttpsURLConnection? = null
            try {
                val opened = (currentUrl.openConnection() as? HttpsURLConnection)
                    ?: throw IOException("Update URL is not HTTPS")
                https = opened
                connection = opened
                checkActive()
                opened.instanceFollowRedirects = false
                opened.connectTimeout = candidate.connectTimeoutMs
                opened.readTimeout = READ_TIMEOUT_MS
                opened.useCaches = false
                opened.requestMethod = "GET"
                opened.setRequestProperty(
                    "User-Agent",
                    "DVD-Audio-Maker-Android/${installedVersion()}",
                )
                opened.setRequestProperty("Accept", "$MIME_TYPE, application/octet-stream")
                opened.setRequestProperty("Accept-Encoding", "identity")

                checkActive()
                val responseCode = opened.responseCode
                if (responseCode in REDIRECT_RESPONSE_CODES) {
                    if (!candidate.allowGitHubRedirects) {
                        throw IOException(
                            "Update server returned HTTP $responseCode; direct HTTP 200 is required",
                        )
                    }
                    if (redirectHops >= MAX_GITHUB_REDIRECT_HOPS) {
                        throw IOException("Update download exceeded the redirect limit")
                    }
                    val location = opened.getHeaderField("Location")
                        ?: throw IOException("Update redirect is missing a Location header")
                    val next = validateGitHubRedirectUrl(location)
                        ?: throw IOException("Refusing unpinned update redirect")
                    if (connection === opened) connection = null
                    runCatching { opened.disconnect() }
                    https = null
                    currentUrl = next
                    directAttempt = false
                    redirectHops += 1
                    continue
                }
                if (responseCode != HttpURLConnection.HTTP_OK) {
                    throw IOException(
                        "Update server returned HTTP $responseCode; direct HTTP 200 is required",
                    )
                }
                verifyConnectionTarget(opened, expectedHost, directAttempt)

                val contentLength = opened.contentLengthLong
                if (contentLength > MAX_APK_BYTES) {
                    throw IOException("Update download exceeds the 256 MiB limit")
                }
                if (expectedSize != null && contentLength >= 0L && contentLength != expectedSize) {
                    throw IOException(
                        "Update size mismatch: server reports $contentLength bytes, expected $expectedSize",
                    )
                }
                val total = when {
                    contentLength >= 0L -> contentLength
                    expectedSize != null -> expectedSize
                    else -> -1L
                }
                UpdateCoordinator.progress(id, "downloading", 0L, total)

                val digest = MessageDigest.getInstance("SHA-256")
                val zipPrefix = ByteArray(4)
                var zipPrefixLength = 0
                var downloaded = 0L
                var lastReportAt = SystemClock.elapsedRealtime()
                checkActive()
                opened.inputStream.use { input ->
                    FileOutputStream(temporary).use { fileOutput ->
                        BufferedOutputStream(fileOutput, BUFFER_BYTES).use { output ->
                            val buffer = ByteArray(BUFFER_BYTES)
                            while (true) {
                                checkActive()
                                val read = input.read(buffer)
                                if (read < 0) break
                                checkActive()
                                if (read == 0) continue

                                val nextDownloaded = downloaded + read.toLong()
                                if (nextDownloaded > MAX_APK_BYTES) {
                                    throw IOException("Update download exceeds the 256 MiB limit")
                                }
                                if (expectedSize != null && nextDownloaded > expectedSize) {
                                    throw IOException(
                                        "Downloaded update exceeds expected size of $expectedSize bytes",
                                    )
                                }
                                if (zipPrefixLength < zipPrefix.size) {
                                    val copyCount = minOf(zipPrefix.size - zipPrefixLength, read)
                                    System.arraycopy(buffer, 0, zipPrefix, zipPrefixLength, copyCount)
                                    zipPrefixLength += copyCount
                                }
                                output.write(buffer, 0, read)
                                digest.update(buffer, 0, read)
                                downloaded = nextDownloaded
                                val now = SystemClock.elapsedRealtime()
                                if (now - lastReportAt >= PROGRESS_INTERVAL_MS) {
                                    lastReportAt = now
                                    UpdateCoordinator.progress(id, "downloading", downloaded, total)
                                }
                            }
                            output.flush()
                        }
                    }
                }

                checkActive()
                UpdateCoordinator.progress(id, "verifying", downloaded, total)

                if (expectedSize != null && downloaded != expectedSize) {
                    throw IOException(
                        "Downloaded update size mismatch: got $downloaded bytes, expected $expectedSize",
                    )
                }
                if (contentLength >= 0L && downloaded != contentLength) {
                    throw IOException(
                        "Downloaded update size mismatch: got $downloaded bytes, " +
                            "expected $contentLength from the server",
                    )
                }
                if (zipPrefixLength < zipPrefix.size ||
                    zipPrefix[0] != 0x50.toByte() ||
                    zipPrefix[1] != 0x4B.toByte() ||
                    zipPrefix[2] != 0x03.toByte() ||
                    zipPrefix[3] != 0x04.toByte()
                ) {
                    throw IOException("Downloaded update is not a valid APK (missing ZIP signature)")
                }

                if (!constantTimeEquals(toHex(digest.digest()), request.expectedSha256.lowercase())) {
                    throw IOException("SHA-256 mismatch for update ${request.version}")
                }
                return
            } finally {
                val pending = https
                if (pending != null) {
                    if (connection === pending) connection = null
                    runCatching { pending.disconnect() }
                }
            }
        }
    }

    private fun verifyConnectionTarget(
        connection: HttpsURLConnection,
        expectedHost: String,
        directAttempt: Boolean,
    ) {
        val url = connection.url
        if (url.protocol != "https" || url.userInfo != null || url.ref != null) {
            throw IOException("Refusing unpinned update connection")
        }
        val port = url.port
        if (port != -1 && port != 443) {
            throw IOException("Refusing unpinned update connection")
        }
        val host = url.host ?: throw IOException("Refusing unpinned update connection")
        val allowedHost = if (directAttempt) {
            host == expectedHost
        } else {
            host == GITHUB_RELEASE_ASSET_HOST || host == GITHUB_OBJECTS_HOST
        }
        if (!allowedHost) {
            throw IOException("Refusing unpinned update connection")
        }
        if (directAttempt && url.query != null) {
            throw IOException("Refusing unpinned update connection")
        }
    }

    @Suppress("DEPRECATION")
    private fun verifyArchive(tmpFile: File) {
        val flags = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            PackageManager.GET_SIGNING_CERTIFICATES
        } else {
            PackageManager.GET_SIGNATURES
        }
        val archiveInfo = appContext.packageManager.getPackageArchiveInfo(tmpFile.path, flags)
        if (archiveInfo == null || archiveInfo.packageName != appContext.packageName) {
            throw IOException("Invalid update APK or unexpected package name")
        }
    }

    private fun checkActive() {
        if (cancelled) throw CancellationException()
        if (SystemClock.elapsedRealtime() >= deadline) throw IOException("Update download timed out")
    }

    private fun installedVersion(): String = runCatching {
        @Suppress("DEPRECATION")
        val info = appContext.packageManager.getPackageInfo(appContext.packageName, 0)
        info.versionName?.trim()?.takeIf { it.isNotEmpty() } ?: "unknown"
    }.getOrDefault("unknown").replace('\r', ' ').replace('\n', ' ')

    companion object {
        const val UPDATES_DIRECTORY = "updates"
        const val MIME_TYPE = "application/vnd.android.package-archive"
        const val MAX_APK_BYTES = 256L * 1024L * 1024L

        private const val GITHUB_RELEASE_ASSET_HOST = "release-assets.githubusercontent.com"
        private const val GITHUB_OBJECTS_HOST = "objects.githubusercontent.com"
        private const val MAX_GITHUB_REDIRECT_HOPS = 2
        private const val READ_TIMEOUT_MS = 30_000
        private val REDIRECT_RESPONSE_CODES = setOf(301, 302, 303, 307, 308)

        private data class PinnedRoot(
            val host: String,
            val pathPrefix: String,
            val allowGitHubRedirects: Boolean,
            val connectTimeoutMs: Int,
        )

        private val ALLOWED_ROOTS = listOf(
            PinnedRoot(
                host = "github.com",
                pathPrefix = "/Yuzuriha03/DVD-Audio-Maker/releases/download/",
                allowGitHubRedirects = true,
                connectTimeoutMs = 8_000,
            ),
            PinnedRoot(
                host = "gh-proxy.com",
                pathPrefix = "/https://github.com/Yuzuriha03/DVD-Audio-Maker/releases/download/",
                allowGitHubRedirects = false,
                connectTimeoutMs = 10_000,
            ),
            PinnedRoot(
                host = "gh-proxy.org",
                pathPrefix = "/https://github.com/Yuzuriha03/DVD-Audio-Maker/releases/download/",
                allowGitHubRedirects = false,
                connectTimeoutMs = 10_000,
            ),
            PinnedRoot(
                host = "dvda.maphymistry.com",
                pathPrefix = "/releases/download/",
                allowGitHubRedirects = false,
                connectTimeoutMs = 15_000,
            ),
        )

        private const val DOWNLOAD_TIMEOUT_MS = 15L * 60L * 1000L
        private val executor = Executors.newCachedThreadPool()
        private val timer = Executors.newSingleThreadScheduledExecutor()
        private const val BUFFER_BYTES = 64 * 1024
        private const val PROGRESS_INTERVAL_MS = 200L

        private val VERSION_TAG = Regex(
            """^v?(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)(?:\.(?:0|[1-9][0-9]*))?$""",
        )
        private val SHA256_HEX = Regex("^[0-9a-fA-F]{64}$")

        fun validateUpdateUrl(raw: String): ValidatedUrl? {
            if (raw.isEmpty() || hasForbiddenUrlChars(raw)) return null
            val uri = runCatching { Uri.parse(raw) }.getOrNull() ?: return null
            if (uri.scheme != "https") return null
            val root = ALLOWED_ROOTS.firstOrNull { it.host == uri.host } ?: return null
            val authority = uri.encodedAuthority ?: return null
            if (authority != root.host && authority != "${root.host}:443") return null
            if (uri.userInfo != null || uri.query != null || uri.fragment != null) return null
            val port = uri.port
            if (port != -1 && port != 443) return null
            val path = uri.path ?: return null
            if (uri.encodedPath != path || !path.startsWith(root.pathPrefix)) return null
            val remainder = path.removePrefix(root.pathPrefix)
            val separator = remainder.indexOf('/')
            if (separator <= 0 || separator != remainder.lastIndexOf('/')) return null
            val tag = remainder.substring(0, separator)
            val fileName = remainder.substring(separator + 1)
            if (!VERSION_TAG.matches(tag)) return null
            if (fileName != "DVD-Audio-Maker-$tag-android-arm64.apk") return null
            return ValidatedUrl(
                url = uri.toString(),
                version = tag,
                fileName = fileName,
            )
        }

        fun endpointFor(rawUrl: String): CandidateEndpoint? {
            val validated = validateUpdateUrl(rawUrl) ?: return null
            val uri = runCatching { Uri.parse(validated.url) }.getOrNull() ?: return null
            val root = ALLOWED_ROOTS.firstOrNull { it.host == uri.host } ?: return null
            val path = uri.path ?: return null
            if (!path.startsWith(root.pathPrefix)) return null
            return CandidateEndpoint(
                url = validated.url,
                allowGitHubRedirects = root.allowGitHubRedirects,
                connectTimeoutMs = root.connectTimeoutMs,
            )
        }

        fun validateGitHubRedirectUrl(location: String): URL? {
            if (location.isEmpty() || location.contains('#') || hasForbiddenUrlChars(location)) {
                return null
            }
            val uri = runCatching { Uri.parse(location) }.getOrNull() ?: return null
            if (uri.scheme != "https") return null
            val host = uri.host ?: return null
            if (host != GITHUB_RELEASE_ASSET_HOST && host != GITHUB_OBJECTS_HOST) return null
            val authority = uri.encodedAuthority ?: return null
            if (authority != host && authority != "$host:443") return null
            if (uri.userInfo != null || authority.contains('@')) return null
            val port = uri.port
            if (port != -1 && port != 443) return null
            val path = uri.path ?: return null
            if (path.isEmpty() || !path.startsWith("/")) return null
            val url = runCatching { URL(location) }.getOrNull() ?: return null
            if (url.protocol != "https" ||
                url.userInfo != null ||
                url.host != host ||
                (url.port != -1 && url.port != 443) ||
                url.ref != null ||
                url.path.isNullOrEmpty()
            ) {
                return null
            }
            return url
        }

        private fun hasForbiddenUrlChars(raw: String): Boolean =
            raw.any { it == '\\' || it.isWhitespace() || it < ' ' || it in '\u007f'..'\u009f' }

        fun cleanupStaleTemps(context: Context) {
            val updatesDirectory = updatesDirectory(context, create = false) ?: return
            val entries = runCatching { updatesDirectory.listFiles() }.getOrNull() ?: return
            for (entry in entries) {
                if (!entry.name.startsWith(".tmp-")) continue
                if (isSymlink(entry) || entry.isFile) {
                    runCatching { entry.delete() }
                }
            }
        }

        fun clearUpdatesDir(context: Context) {
            val filesRoot = runCatching { context.filesDir.canonicalFile }.getOrNull() ?: return
            val updatesDirectory = File(filesRoot, UPDATES_DIRECTORY)
            if (!updatesDirectory.exists() && !isSymlink(updatesDirectory)) return
            if (isSymlink(updatesDirectory)) {
                updatesDirectory.delete()
                return
            }
            val canonical = runCatching { updatesDirectory.canonicalFile }.getOrNull()
                ?: return
            if (canonical != updatesDirectory || canonical.parentFile != filesRoot) return
            deleteTree(canonical)
        }

        private fun updatesDirectory(context: Context, create: Boolean): File? {
            val filesRoot = runCatching { context.filesDir.canonicalFile }.getOrNull()
                ?: return null
            val directory = File(filesRoot, UPDATES_DIRECTORY)
            if (isSymlink(directory)) return null
            if (!directory.exists()) {
                if (!create) return null
                if (!directory.mkdirs() && !directory.isDirectory) return null
            }
            if (!directory.isDirectory) return null
            val canonical = runCatching { directory.canonicalFile }.getOrNull() ?: return null
            if (canonical != directory || canonical.parentFile != filesRoot || isSymlink(directory)) {
                return null
            }
            return canonical
        }

        private fun cleanupStaleFiles(directory: File, keep: File) {
            val entries = runCatching { directory.listFiles() }.getOrNull() ?: return
            for (entry in entries) {
                if (entry.name == keep.name) continue
                val name = entry.name
                if (name.startsWith(".tmp-") || !name.endsWith(".apk")) continue
                if (isSymlink(entry) || entry.isFile) {
                    runCatching { entry.delete() }
                }
            }
        }

        private fun deleteTree(file: File) {
            val symlink = isSymlink(file)
            if (!symlink && file.isDirectory) {
                file.listFiles()?.forEach(::deleteTree)
            }
            if ((symlink || file.exists()) && !file.delete()) {
                throw IOException("Cannot delete update cache path: $file")
            }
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

        private fun constantTimeEquals(left: String, right: String): Boolean =
            MessageDigest.isEqual(
                left.toByteArray(Charsets.US_ASCII),
                right.toByteArray(Charsets.US_ASCII),
            )

        fun toHex(bytes: ByteArray): String = buildString(bytes.size * 2) {
            for (byte in bytes) {
                append(HEX_DIGITS[(byte.toInt() ushr 4) and 0x0f])
                append(HEX_DIGITS[byte.toInt() and 0x0f])
            }
        }

        private const val HEX_DIGITS = "0123456789abcdef"
    }
}

// Lifecycle, channel calls and notification actions run on the main thread.
// Cache cleanup and worker publication share this object's monitor with state transitions.
internal object UpdateCoordinator {
    private const val UPDATE_CHANNEL_ID = "dvda-app-update"
    private const val UPDATE_NOTIFICATION_ID = 1203
    private const val NOTIFICATION_INTERVAL_MS = 500L

    private val main = Handler(Looper.getMainLooper())
    private val random = SecureRandom()
    private lateinit var app: Context
    private var activity = WeakReference<MainActivity>(null)
    private var resumed = false
    private var generation = 0L
    private var active: UpdateDownloader? = null
    private var lastRequest: UpdateDownloader.Request? = null
    @Volatile private var verifiedApk: File? = null
    private var pendingPermissionFlow = false
    private var awaitingUnknownSourcesResult = false
    private var unknownSourcesReturned = false
    private var pendingInstall = false

    private var offer: UpdateDownloader.Request? = null
    private var actionToken: String? = null
    private var state = "idle"
    private var downloaded = 0L
    private var total = -1L
    private var error = ""

    @Synchronized
    fun attach(owner: MainActivity) {
        if (!::app.isInitialized) {
            app = owner.applicationContext
            // Notifications left by a previous process no longer have a valid token.
            cancelNotification()
            UpdateDownloader.cleanupStaleTemps(app)
        }
        activity = WeakReference(owner)
        resumed = false
    }

    fun detach(owner: MainActivity) {
        if (activity.get() === owner) {
            activity.clear()
            resumed = false
        }
    }

    fun onPause(owner: MainActivity) {
        if (activity.get() === owner) resumed = false
    }

    fun onResume(owner: MainActivity) {
        activity = WeakReference(owner)
        resumed = true
        if (awaitingUnknownSourcesResult) {
            if (!unknownSourcesReturned) return
            awaitingUnknownSourcesResult = false
            unknownSourcesReturned = false
            if (!canInstall()) return
            pendingInstall = true
        }
        if (pendingPermissionFlow || pendingInstall) {
            pendingPermissionFlow = false
            pendingInstall = false
            installDownloadedUpdate()
        }
    }

    fun onUnknownSourcesResult() {
        if (awaitingUnknownSourcesResult) unknownSourcesReturned = true
    }

    @Synchronized
    fun cleanupIfIdle(cleanup: () -> Unit) {
        if (active == null && verifiedApk == null) cleanup()
    }

    fun snapshot(): Map<String, Any> = mapOf(
        "state" to state,
        "version" to lastRequest?.version.orEmpty(),
        "downloaded" to downloaded,
        "total" to total,
        "error" to error,
        "canRetry" to (lastRequest != null && state in listOf("failed", "cancelled")),
    )

    private fun emit(next: String, message: String = "") {
        state = next
        error = message
        runCatching { activity.get()?.emitUpdateProgress(snapshot()) }
    }

    private enum class StartOutcome { STARTED, ALREADY_RUNNING, BUSY }

    fun startDownload(request: UpdateDownloader.Request): Boolean {
        if (!request.isValid()) return false
        return startValidated(request) != StartOutcome.BUSY
    }

    @Synchronized
    private fun startValidated(request: UpdateDownloader.Request): StartOutcome {
        val current = active?.request
        if (current != null) {
            return if (current.url == request.url &&
                current.candidateUrls == request.candidateUrls &&
                current.expectedSha256.equals(request.expectedSha256, ignoreCase = true) &&
                current.expectedSize == request.expectedSize
            ) {
                StartOutcome.ALREADY_RUNNING
            } else {
                StartOutcome.BUSY
            }
        }
        if (verifiedApk != null) return StartOutcome.BUSY
        cancelNotification()
        lastRequest = request
        downloaded = 0L
        total = request.expectedSize ?: -1L
        val task = UpdateDownloader(app, ++generation, request)
        active = task
        try {
            task.start()
        } catch (failure: Exception) {
            active = null
            emit("failed", failure.message ?: "Cannot schedule update")
            return StartOutcome.BUSY
        }
        emit("downloading")
        scheduleNotification()
        return StartOutcome.STARTED
    }

    fun retryUpdateDownload(): Boolean {
        val request = lastRequest ?: return false
        return startDownload(request)
    }

    @Synchronized
    fun cancelUpdateDownload() {
        val task = active ?: return
        // Publication may have finished while its main-thread callback is queued.
        verifiedApk = null
        active = null
        task.cancel()
        cancelNotification()
        emit("cancelled")
    }

    @Synchronized
    fun clearUpdateDownloadState() {
        if (active != null) return
        if (verifiedApk != null) cancelNotification()
        verifiedApk = null
        lastRequest = null
        pendingInstall = false
        pendingPermissionFlow = false
        awaitingUnknownSourcesResult = false
        unknownSourcesReturned = false
        downloaded = 0L
        total = -1L
        emit("idle")
    }

    fun progress(id: Long, phase: String, bytes: Long, length: Long) {
        main.post {
            if (active?.id != id) return@post
            downloaded = bytes
            total = length
            emit(phase)
            scheduleNotification()
        }
    }

    fun failed(id: Long, message: String) {
        main.post {
            synchronized(this) {
                val task = active ?: return@post
                if (task.id != id || verifiedApk != null) return@post
                active = null
                task.cancel()
                cancelNotification()
                emit("failed", message)
            }
        }
    }

    @Synchronized
    fun publish(id: Long, file: File, finalizeFile: () -> Unit) {
        if (active?.id != id) throw CancellationException()
        finalizeFile()
        verifiedApk = file
        main.post {
            synchronized(this) {
                if (active?.id != id) return@post
                active = null
                downloaded = file.length()
                total = downloaded
                installDownloadedUpdate()
            }
        }
    }

    private fun canInstall(): Boolean =
        Build.VERSION.SDK_INT < Build.VERSION_CODES.O || app.packageManager.canRequestPackageInstalls()

    @Synchronized
    fun installDownloadedUpdate(): Boolean {
        if (active != null) return false
        val file = verifiedApk?.takeIf { it.isFile } ?: return false
        if (awaitingUnknownSourcesResult) return true
        pendingPermissionFlow = false
        pendingInstall = false
        val owner = activity.get()?.takeIf { resumed && !it.isFinishing && !it.isDestroyed }
        if (!canInstall()) {
            pendingPermissionFlow = owner == null
            emit("permission_required")
            scheduleNotification()
            if (owner == null) return true
            awaitingUnknownSourcesResult = true
            unknownSourcesReturned = false
            return runCatching { owner.openUnknownSourcesSettings() }
                .onFailure { awaitingUnknownSourcesResult = false }.isSuccess
        }
        if (owner == null) {
            pendingInstall = true
            emit("ready")
            scheduleNotification()
            return true
        }
        val launched = runCatching { owner.launchPackageInstaller(file) }.isSuccess
        if (launched) {
            cancelNotification()
            emit("installing")
        } else {
            emit("ready", "Cannot launch the Android package installer")
            scheduleNotification()
        }
        return launched
    }

    fun consumeAction(action: String, token: String) {
        if (token != actionToken) return
        when (action) {
            MainActivity.ACTION_START_UPDATE_DOWNLOAD -> {
                val request = offer ?: return
                actionToken = null
                offer = null
                startDownload(request)
            }
            MainActivity.ACTION_INSTALL_UPDATE_APK -> {
                if (offer != null || verifiedApk == null) return
                actionToken = null
                installDownloadedUpdate()
            }
        }
    }

    fun clearOffer() {
        if (active == null && verifiedApk == null) cancelNotification()
    }

    @Synchronized
    fun showUpdateNotification(request: UpdateDownloader.Request, title: String, text: String): Boolean {
        if (active != null || verifiedApk != null || !request.isValid()) return false
        val posted = postNotification(
            title.ifEmpty { "DVD-Audio Maker" },
            text,
            MainActivity.ACTION_START_UPDATE_DOWNLOAD,
        )
        if (posted) offer = request
        return posted
    }

    private var lastNotificationAt = -NOTIFICATION_INTERVAL_MS
    private val refreshNotification = Runnable {
        val request = lastRequest ?: return@Runnable
        when (state) {
            "ready", "permission_required" -> postNotification(
                request.readyTitle.ifBlank { "Update ready" },
                request.readyText.ifBlank { "Tap to install ${request.version}" },
                MainActivity.ACTION_INSTALL_UPDATE_APK,
            )
            "downloading", "verifying" -> {
                val title = request.notificationTitle.ifBlank { "Downloading update ${request.version}" }
                val percent = if (total > 0L) (downloaded * 100L / total).toInt() else 0
                val text = when {
                    state == "verifying" -> request.verifyingText.ifBlank { title }
                    total <= 0L -> title
                    else -> "$percent%"
                }
                postNotification(title, text, progress = percent)
            }
        }
    }

    private fun scheduleNotification() {
        main.removeCallbacks(refreshNotification)
        val elapsed = SystemClock.elapsedRealtime() - lastNotificationAt
        if (elapsed >= NOTIFICATION_INTERVAL_MS) {
            refreshNotification.run()
        } else {
            main.postDelayed(refreshNotification, NOTIFICATION_INTERVAL_MS - elapsed)
        }
    }

    private fun cancelNotification() {
        main.removeCallbacks(refreshNotification)
        actionToken = null
        offer = null
        runCatching {
            app.getSystemService(NotificationManager::class.java)?.cancel(UPDATE_NOTIFICATION_ID)
        }
    }

    @Suppress("DEPRECATION")
    private fun postNotification(
        title: String,
        text: String,
        action: String? = null,
        progress: Int? = null,
    ): Boolean = runCatching {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
            app.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
        ) return false
        val manager = app.getSystemService(NotificationManager::class.java) ?: return false
        if (!manager.areNotificationsEnabled()) return false
        val builder = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            if (manager.getNotificationChannel(UPDATE_CHANNEL_ID) == null) {
                val channel = NotificationChannel(
                    UPDATE_CHANNEL_ID,
                    "App updates",
                    NotificationManager.IMPORTANCE_DEFAULT,
                )
                channel.description = "Available application updates"
                manager.createNotificationChannel(channel)
            }
            val current = manager.getNotificationChannel(UPDATE_CHANNEL_ID) ?: return false
            if (current.importance == NotificationManager.IMPORTANCE_NONE) return false
            Notification.Builder(app, UPDATE_CHANNEL_ID)
        } else {
            Notification.Builder(app)
        }
        val intent = Intent(app, MainActivity::class.java)
            .addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP)
        val token = action?.let {
            val value = UpdateDownloader.toHex(ByteArray(32).also(random::nextBytes))
            intent.action = it
            intent.putExtra(MainActivity.EXTRA_ACTION_TOKEN, value)
            value
        }
        val contentIntent = PendingIntent.getActivity(
            app,
            UPDATE_NOTIFICATION_ID,
            intent,
            PendingIntent.FLAG_CANCEL_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        builder.setSmallIcon(R.drawable.ic_stat_dvda)
            .setContentTitle(title)
            .setContentText(text)
            .setContentIntent(contentIntent)
            .setOngoing(progress != null)
            .setAutoCancel(progress == null)
            .setOnlyAlertOnce(true)
            .setVisibility(Notification.VISIBILITY_PUBLIC)
        if (progress != null) {
            builder.setCategory(Notification.CATEGORY_PROGRESS)
                .setProgress(100, progress, state == "verifying" || total <= 0L)
        } else {
            builder.setCategory(Notification.CATEGORY_EVENT)
        }
        manager.notify(UPDATE_NOTIFICATION_ID, builder.build())
        lastNotificationAt = SystemClock.elapsedRealtime()
        actionToken = token
        true
    }.getOrDefault(false)
}
