package com.dvda.maker

import android.app.Application
import android.util.Log

class DvdaApplication : Application() {
    override fun attachBaseContext(base: android.content.Context) {
        super.attachBaseContext(base)
        Log.i(TAG, "application attachBaseContext")
    }

    override fun onCreate() {
        super.onCreate()
        runCatching {
            android.system.Os.setenv("DVDA_ANDROID_PRIVATE_DIR", filesDir.absolutePath, true)
        }.onFailure { error ->
            Log.w(TAG, "failed to set DVDA_ANDROID_PRIVATE_DIR", error)
        }
        Log.i(TAG, "application onCreate")
    }

    companion object {
        private const val TAG = "DvdaMaker"
    }
}
