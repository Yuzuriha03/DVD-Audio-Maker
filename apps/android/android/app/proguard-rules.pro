# Keep app Android entrypoints; Flutter's embedding AAR ships its own consumer R8 rules.
-keep class com.dvda.maker.DvdaApplication { *; }
-keep class com.dvda.maker.MainActivity { *; }

# Flutter embedding optionally references Play Core deferred components which this app does not use.
-dontwarn com.google.android.play.core.**
