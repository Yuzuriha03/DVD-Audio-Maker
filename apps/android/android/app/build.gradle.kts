import java.io.File
import java.util.Properties

plugins {
    id("com.android.application")
    // The Flutter Gradle Plugin must be applied after the Android and Kotlin Gradle plugins.
    id("dev.flutter.flutter-gradle-plugin")
}

private data class ReleaseSigningConfig(
    val storeFile: File,
    val storePassword: String,
    val keyAlias: String,
    val keyPassword: String,
)

private fun resolveReleaseSigning(rootDir: File): ReleaseSigningConfig? {
    val envPath = System.getenv("DVDA_KEYSTORE_PATH")
    val envStorePassword = System.getenv("DVDA_KEYSTORE_PASSWORD")
    val envKeyAlias = System.getenv("DVDA_KEY_ALIAS")
    val envKeyPassword = System.getenv("DVDA_KEY_PASSWORD")
    val hasAnyEnv = listOf(envPath, envStorePassword, envKeyAlias, envKeyPassword)
        .any { !it.isNullOrBlank() }

    val sourceLabel: String
    val rawStoreFile: String?
    val rawStorePassword: String?
    val rawKeyAlias: String?
    val rawKeyPassword: String?

    if (hasAnyEnv) {
        sourceLabel = "DVDA_KEYSTORE_* environment variables"
        rawStoreFile = envPath?.trim()
        rawStorePassword = envStorePassword
        rawKeyAlias = envKeyAlias?.trim()
        rawKeyPassword = envKeyPassword
    } else {
        val propertiesFile = File(rootDir, "key.properties")
        if (!propertiesFile.isFile) {
            return null
        }
        val properties = Properties()
        propertiesFile.inputStream().use { properties.load(it) }
        sourceLabel = propertiesFile.path
        rawStoreFile = properties.getProperty("storeFile")?.trim()
        rawStorePassword = properties.getProperty("storePassword")
        rawKeyAlias = properties.getProperty("keyAlias")?.trim()
        rawKeyPassword = properties.getProperty("keyPassword")
    }

    if (rawStoreFile.isNullOrBlank()) {
        throw GradleException("Release signing storeFile is missing in $sourceLabel.")
    }
    if (rawStorePassword.isNullOrBlank()) {
        throw GradleException("Release signing storePassword is missing in $sourceLabel.")
    }
    if (rawKeyAlias.isNullOrBlank()) {
        throw GradleException("Release signing keyAlias is missing in $sourceLabel.")
    }
    val keystoreFile = File(rawStoreFile).let { file ->
        if (file.isAbsolute) file else File(rootDir, rawStoreFile)
    }
    if (!keystoreFile.isFile) {
        throw GradleException("Release keystore file not found: ${keystoreFile.path}")
    }
    val resolvedKeyPassword = if (rawKeyPassword.isNullOrBlank()) {
        rawStorePassword
    } else {
        rawKeyPassword
    }
    return ReleaseSigningConfig(
        storeFile = keystoreFile,
        storePassword = rawStorePassword,
        keyAlias = rawKeyAlias,
        keyPassword = resolvedKeyPassword,
    )
}

private val releaseSigning = resolveReleaseSigning(rootProject.projectDir)
private val allowDebugSigning = System.getenv("DVDA_ALLOW_DEBUG_SIGNING") == "1"

val localNdk = System.getenv("DVDA_ANDROID_NDK")
val localNdkVersion = localNdk?.let { path ->
    file("$path/source.properties").readLines()
        .firstOrNull { it.startsWith("Pkg.Revision") }
        ?.substringAfter('=')
        ?.trim()
}

extensions.configure<com.android.build.api.dsl.ApplicationExtension> {
    namespace = "com.dvda.maker"
    compileSdk = 37
    if (!localNdk.isNullOrBlank()) {
        ndkPath = localNdk
        // Match the actual installed revision. ndkPath keeps AGP on this local
        // installation, so this consistency setting cannot request a download.
        ndkVersion = requireNotNull(localNdkVersion)
    } else {
        ndkVersion = flutter.ndkVersion
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    packaging {
        jniLibs {
            // Keep native libraries uncompressed so the package supports 16 KiB
            // page alignment required by current Google Play device requirements.
            useLegacyPackaging = false
            excludes += setOf(
                "armeabi-v7a/**", "x86/**", "x86_64/**",
                "lib/armeabi-v7a/**", "lib/x86/**", "lib/x86_64/**",
            )
        }
    }

    defaultConfig {
        applicationId = "com.dvda.maker"
        minSdk = 24
        targetSdk = 37
        // Uses the version code from pubspec.yaml.
        versionCode = flutter.versionCode
        versionName = flutter.versionName
        ndk {
            abiFilters += listOf("arm64-v8a")
        }
    }

    if (releaseSigning != null) {
        signingConfigs {
            create("release") {
                storeFile = releaseSigning.storeFile
                storePassword = releaseSigning.storePassword
                keyAlias = releaseSigning.keyAlias
                keyPassword = releaseSigning.keyPassword
                enableV1Signing = true
                enableV2Signing = true
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro",
            )
            signingConfig = when {
                releaseSigning != null -> signingConfigs.getByName("release")
                allowDebugSigning -> signingConfigs.getByName("debug").apply {
                    enableV1Signing = true
                    enableV2Signing = true
                }
                else -> null
            }
        }
    }
}

kotlin {
    compilerOptions {
        jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17
    }
}

flutter {
    source = "../.."
}

val stripReleaseNativeSymbols = tasks.register("stripReleaseNativeSymbols") {
    dependsOn("mergeReleaseJniLibFolders", "stripReleaseDebugSymbols")
    onlyIf { !localNdk.isNullOrBlank() }
    val mergedDirs = listOf(
        "intermediates/merged_jni_libs/release/mergeReleaseJniLibFolders",
        "intermediates/stripped_native_libs/release/stripReleaseDebugSymbols",
    ).map { layout.buildDirectory.dir(it) }
    outputs.upToDateWhen { false }
    doLast {
        val osName = System.getProperty("os.name").lowercase()
        val (prebuiltHost, stripExe) = when {
            osName.contains("win") -> "windows-x86_64" to "llvm-strip.exe"
            osName.contains("mac") -> "darwin-x86_64" to "llvm-strip"
            else -> "linux-x86_64" to "llvm-strip"
        }
        val strip = file("$localNdk/toolchains/llvm/prebuilt/$prebuiltHost/bin/$stripExe")
        if (!strip.isFile) {
            throw GradleException("llvm-strip not found: $strip")
        }
        val existingDirs = mergedDirs.map { it.get().asFile }.filter { it.isDirectory }
        if (existingDirs.isEmpty()) {
            throw GradleException("No merged JNI directories found")
        }
        existingDirs.forEach { directory ->
            directory.walkTopDown()
            .filter { it.isFile && it.extension == "so" }
            .forEach { library ->
                library.setWritable(true)
                val process = ProcessBuilder(
                    strip.absolutePath,
                    "--strip-unneeded",
                    library.absolutePath,
                ).redirectErrorStream(true).start()
                val output = process.inputStream.bufferedReader().readText()
                if (process.waitFor() != 0) {
                    throw GradleException("llvm-strip failed for $library: $output")
                }
            }
        }
    }
}

tasks.matching { it.name == "packageRelease" }.configureEach {
    dependsOn(stripReleaseNativeSymbols)
}
