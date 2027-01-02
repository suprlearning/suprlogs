package com.ldjx.accountmanager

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
import android.os.PowerManager
import androidx.core.app.NotificationCompat

/**
 * Foreground service selama unduhan pembaruan Suprlogs berjalan (0.8.9).
 *
 * Tanpa service ini Android boleh membekukan/membunuh proses saat
 * pengguna pindah aplikasi atau layar mati, dan unduhan APK gagal di
 * tengah jalan ("error kalau tab-nya pindah", keluhan 0.8.7->0.8.8).
 * Service ini hanya menjaga proses tetap hidup + menampilkan notifikasi
 * progres Bahasa Indonesia; unduhannya sendiri tetap di Rust
 * (download_apk_resumable, resume Range + retry). Service dimulai saat
 * aplikasi masih di depan (pengguna mengetuk tombol update), jadi tidak
 * melanggar batas start foreground service dari latar di Android 12+.
 */
class UpdateDownloadService : Service() {
    private var wakeLock: PowerManager.WakeLock? = null

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val percent = intent?.getIntExtra(EXTRA_PERCENT, -1) ?: -1
        val notification = buildNotification(percent)
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
                startForeground(
                    NOTIFICATION_ID,
                    notification,
                    ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC,
                )
            } else if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                startForeground(
                    NOTIFICATION_ID,
                    notification,
                    ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC,
                )
            } else {
                startForeground(NOTIFICATION_ID, notification)
            }
        } catch (t: Throwable) {
            // Gagal naik foreground (mis. izin ditolak OEM) tidak boleh
            // menggagalkan unduhan: Rust tetap jalan dengan retry/resume.
            stopSelf()
            return START_NOT_STICKY
        }
        acquireWakeLock()
        return START_NOT_STICKY
    }

    override fun onDestroy() {
        try {
            wakeLock?.let { if (it.isHeld) it.release() }
        } catch (_: Throwable) {
        }
        wakeLock = null
        super.onDestroy()
    }

    private fun acquireWakeLock() {
        if (wakeLock?.isHeld == true) return
        try {
            val power = getSystemService(Context.POWER_SERVICE) as PowerManager
            wakeLock = power.newWakeLock(
                PowerManager.PARTIAL_WAKE_LOCK,
                "suprlogs:update-download",
            ).apply {
                setReferenceCounted(false)
                // Batas 30 menit: cukup untuk unduhan besar di jaringan
                // lambat, dan tidak menggantung selamanya bila service
                // lupa dihentikan.
                acquire(30 * 60 * 1000L)
            }
        } catch (_: Throwable) {
        }
    }

    private fun buildNotification(percent: Int): Notification {
        val manager = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val channel = NotificationChannel(
                CHANNEL_ID,
                "Pembaruan Suprlogs",
                NotificationManager.IMPORTANCE_LOW,
            ).apply {
                description = "Progres unduhan pembaruan aplikasi Suprlogs"
                setShowBadge(false)
            }
            manager.createNotificationChannel(channel)
        }
        val launchIntent = packageManager.getLaunchIntentForPackage(packageName)
        val contentIntent = launchIntent?.let {
            PendingIntent.getActivity(
                this,
                0,
                it,
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
            )
        }
        val text = if (percent in 0..100) {
            "Mengunduh pembaruan... $percent%. Boleh pindah aplikasi, unduhan tetap jalan."
        } else {
            "Mengunduh pembaruan... Boleh pindah aplikasi, unduhan tetap jalan."
        }
        val builder = NotificationCompat.Builder(this, CHANNEL_ID)
            .setSmallIcon(android.R.drawable.stat_sys_download)
            .setContentTitle("Pembaruan Suprlogs")
            .setContentText(text)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setPriority(NotificationCompat.PRIORITY_LOW)
            .setCategory(NotificationCompat.CATEGORY_PROGRESS)
        if (percent in 0..100) {
            builder.setProgress(100, percent, false)
        } else {
            builder.setProgress(0, 0, true)
        }
        if (contentIntent != null) {
            builder.setContentIntent(contentIntent)
        }
        return builder.build()
    }

    companion object {
        private const val CHANNEL_ID = "suprlogs_update_download"
        private const val NOTIFICATION_ID = 0x53555052 // "SUPR"
        const val EXTRA_PERCENT = "percent"

        fun start(context: Context, percent: Int) {
            val intent = Intent(context, UpdateDownloadService::class.java)
                .putExtra(EXTRA_PERCENT, percent)
            try {
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                    context.startForegroundService(intent)
                } else {
                    context.startService(intent)
                }
            } catch (_: Throwable) {
                // Best effort: unduhan Rust tetap berjalan tanpa service.
            }
        }

        fun stop(context: Context) {
            try {
                context.stopService(Intent(context, UpdateDownloadService::class.java))
            } catch (_: Throwable) {
            }
        }
    }
}
