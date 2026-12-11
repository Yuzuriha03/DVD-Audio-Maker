package com.dvda.maker

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import java.lang.ref.WeakReference

/**
 * Keeps long-running DVD-Audio authoring builds alive as a typed `dataSync`
 * foreground service and owns the shared ongoing progress notification.
 */
class BuildForegroundService : Service() {
    @Volatile
    private var isForeground: Boolean = false

    override fun onCreate() {
        super.onCreate()
        synchronized(stateLock) {
            activeInstance = WeakReference(this)
        }
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        ensureNotificationChannel(this)

        if (intent?.action == ACTION_STOP) {
            val remove = synchronized(stateLock) {
                intent.getBooleanExtra(EXTRA_REMOVE_NOTIFICATION, removeOnStop)
            }
            if (!isForeground) {
                val minimal = buildNotification(this, "", "", null, ongoing = false)
                if (runCatching { promoteForeground(minimal) }.isSuccess) {
                    isForeground = true
                }
            }
            demoteForeground(remove)
            stopSelf(startId)
            return START_NOT_STICKY
        }

        val ongoing: Boolean
        val remove: Boolean
        val terminal: Notification?
        synchronized(stateLock) {
            ongoing = desiredOngoing
            remove = removeOnStop
            terminal = pendingTerminalNotification
        }

        if (!ongoing) {
            val fallback = terminal ?: buildNotification(this, "", "", null, ongoing = false)
            if (!isForeground && runCatching { promoteForeground(fallback) }.isSuccess) {
                isForeground = true
            }
            demoteForeground(remove)
            stopSelf(startId)
            if (!remove && terminal != null) {
                runCatching {
                    getSystemService(NotificationManager::class.java)?.notify(NOTIFICATION_ID, terminal)
                }
            }
            return START_NOT_STICKY
        }

        val title = intent?.getStringExtra(EXTRA_TITLE).orEmpty()
        val text = intent?.getStringExtra(EXTRA_TEXT).orEmpty()
        val hasProgress = intent?.getBooleanExtra(EXTRA_HAS_PROGRESS, false) ?: false
        val progress = if (hasProgress) intent?.getDoubleExtra(EXTRA_PROGRESS, 0.0) else null
        val notification = buildNotification(this, title, text, progress, ongoing = true)

        if (!isForeground) {
            val promoted = runCatching { promoteForeground(notification) }.isSuccess
            if (promoted) {
                isForeground = true
            } else {
                runCatching {
                    getSystemService(NotificationManager::class.java)?.notify(NOTIFICATION_ID, notification)
                }
                stopSelf(startId)
            }
        } else {
            runCatching {
                getSystemService(NotificationManager::class.java)?.notify(NOTIFICATION_ID, notification)
            }
        }
        return START_NOT_STICKY
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onTimeout(startId: Int) {
        handleTimeout(startId)
    }

    override fun onTimeout(startId: Int, fgsType: Int) {
        handleTimeout(startId)
    }

    override fun onDestroy() {
        val pendingDetach = synchronized(stateLock) {
            if (activeInstance?.get() === this) {
                activeInstance = null
            }
            val remove = removeOnStop
            demoteForeground(remove)
            val terminal = pendingTerminalNotification
            if (!remove && !desiredOngoing) terminal else null
        }
        if (pendingDetach != null) {
            runCatching {
                getSystemService(NotificationManager::class.java)?.notify(NOTIFICATION_ID, pendingDetach)
            }
        }
        super.onDestroy()
    }

    private fun handleTimeout(startId: Int) {
        demoteForeground(removeNotification = false)
        stopSelf(startId)
    }

    @Suppress("DEPRECATION")
    private fun promoteForeground(notification: Notification) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            startForeground(
                NOTIFICATION_ID,
                notification,
                ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC,
            )
        } else {
            startForeground(NOTIFICATION_ID, notification)
        }
    }

    private fun demoteForeground(removeNotification: Boolean) {
        if (isForeground) {
            stopForeground(if (removeNotification) STOP_FOREGROUND_REMOVE else STOP_FOREGROUND_DETACH)
            isForeground = false
        }
    }

    companion object {
        const val ACTION_UPDATE = "com.dvda.maker.action.BUILD_STATUS_UPDATE"
        const val ACTION_STOP = "com.dvda.maker.action.BUILD_STATUS_STOP"
        const val EXTRA_TITLE = "title"
        const val EXTRA_TEXT = "text"
        const val EXTRA_PROGRESS = "progress"
        const val EXTRA_HAS_PROGRESS = "has_progress"
        const val EXTRA_REMOVE_NOTIFICATION = "remove_notification"
        const val NOTIFICATION_CHANNEL_ID = "dvda-build-status"
        const val NOTIFICATION_ID = 1202

        private val stateLock = Any()
        private var desiredOngoing: Boolean = false
        private var removeOnStop: Boolean = false
        private var pendingTerminalNotification: Notification? = null
        private var activeInstance: WeakReference<BuildForegroundService>? = null
        @Volatile
        private var channelCreated: Boolean = false

        fun startOrUpdate(
            context: Context,
            title: String,
            text: String,
            progress: Double?,
        ) {
            ensureNotificationChannel(context)
            val notification = buildNotification(context, title, text, progress, ongoing = true)
            val alreadyForeground = synchronized(stateLock) {
                desiredOngoing = true
                removeOnStop = false
                pendingTerminalNotification = null
                activeInstance?.get()?.isForeground == true
            }
            if (alreadyForeground) {
                runCatching {
                    context.getSystemService(NotificationManager::class.java)
                        ?.notify(NOTIFICATION_ID, notification)
                }
                return
            }
            val intent = Intent(context, BuildForegroundService::class.java).apply {
                action = ACTION_UPDATE
                putExtra(EXTRA_TITLE, title)
                putExtra(EXTRA_TEXT, text)
                putExtra(EXTRA_HAS_PROGRESS, progress != null)
                if (progress != null) {
                    putExtra(EXTRA_PROGRESS, progress)
                }
            }
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                context.startForegroundService(intent)
            } else {
                context.startService(intent)
            }
        }

        fun complete(
            context: Context,
            title: String,
            text: String,
            progress: Double?,
        ) {
            ensureNotificationChannel(context)
            val notification = buildNotification(context, title, text, progress, ongoing = false)
            val service = synchronized(stateLock) {
                desiredOngoing = false
                removeOnStop = false
                pendingTerminalNotification = notification
                activeInstance?.get()
            }
            if (service != null) {
                service.demoteForeground(removeNotification = false)
                service.stopSelf()
            }
            runCatching {
                context.getSystemService(NotificationManager::class.java)
                    ?.notify(NOTIFICATION_ID, notification)
            }
        }

        fun stopAndClear(context: Context) {
            val service = synchronized(stateLock) {
                desiredOngoing = false
                removeOnStop = true
                pendingTerminalNotification = null
                activeInstance?.get()
            }
            if (service != null) {
                service.demoteForeground(removeNotification = true)
                service.stopSelf()
            }
            runCatching {
                context.getSystemService(NotificationManager::class.java)?.cancel(NOTIFICATION_ID)
            }
        }

        fun ensureNotificationChannel(context: Context) {
            if (channelCreated || Build.VERSION.SDK_INT < Build.VERSION_CODES.O) {
                return
            }
            val manager = context.getSystemService(NotificationManager::class.java) ?: return
            val channel = NotificationChannel(
                NOTIFICATION_CHANNEL_ID,
                "Build progress",
                NotificationManager.IMPORTANCE_DEFAULT,
            ).apply {
                description = "DVD-Audio Maker build progress"
                setShowBadge(false)
                setSound(null, null)
                enableVibration(false)
            }
            manager.createNotificationChannel(channel)
            channelCreated = true
        }

        @Suppress("DEPRECATION")
        fun buildNotification(
            context: Context,
            title: String,
            text: String,
            progress: Double?,
            ongoing: Boolean,
        ): Notification {
            val percent = progress?.coerceIn(0.0, 1.0)?.times(100)?.toInt()
            val indeterminate = percent == null
            val contentIntent = PendingIntent.getActivity(
                context,
                0,
                Intent(context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP),
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
            )
            // Notification channels exist from API 26; older releases use the
            // channel-less builder so minSdk 24 devices keep working.
            val builder = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                Notification.Builder(context, NOTIFICATION_CHANNEL_ID)
            } else {
                Notification.Builder(context)
            }
            builder
                .setSmallIcon(R.drawable.ic_stat_dvda)
                .setContentTitle(title.ifEmpty { "DVD-Audio Maker" })
                .setContentText(text)
                .setContentIntent(contentIntent)
                .setOngoing(ongoing)
                .setAutoCancel(!ongoing)
                .setOnlyAlertOnce(true)
                .setCategory(Notification.CATEGORY_PROGRESS)
                .setVisibility(Notification.VISIBILITY_PUBLIC)
                .setProgress(100, percent ?: 0, indeterminate)
            if (ongoing && Build.VERSION.SDK_INT >= 36) {
                runCatching {
                    val style = Notification.ProgressStyle()
                    if (indeterminate) style.setProgressIndeterminate(true) else style.setProgress(percent ?: 0)
                    builder.setStyle(style)
                    builder.setShortCriticalText(text.take(7))
                    builder.setRequestPromotedOngoing(true)
                }
            }
            return builder.build()
        }
    }
}
