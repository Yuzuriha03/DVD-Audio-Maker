# Keep Android entrypoints and Flutter plugin wiring intact under R8 minification.
-keep class com.dvda.maker.DvdaApplication { *; }
-keep class com.dvda.maker.MainActivity { *; }
-keep class io.flutter.app.** { *; }
-keep class io.flutter.plugin.** { *; }
-keep class io.flutter.util.** { *; }
-keep class io.flutter.view.** { *; }
-keep class io.flutter.embedding.** { *; }
