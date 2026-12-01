# R8/ProGuard keep rules shipped inside the AAR and applied to every app
# that uses animateqr. The generated Kotlin reaches the native library
# through JNA, which looks up classes, methods and fields by name while the
# app runs; if a release build shrinks or renames them, the first call crashes.
-dontwarn java.awt.**
# Kotlin's string concatenation; app builds desugar it for older Android
-dontwarn java.lang.invoke.StringConcatFactory
-keep class com.sun.jna.** { *; }
-keep class * extends com.sun.jna.** { *; }
-keep class * implements com.sun.jna.** { *; }
-keep class io.github.rasaboun.animateqr.** { *; }
