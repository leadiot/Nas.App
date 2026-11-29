# Add project specific ProGuard rules here.
# You can control the set of applied configuration files using the
# proguardFiles setting in build.gradle.
#
# For more details, see
#   http://developer.android.com/guide/developing/tools/proguard.html

# If your project uses WebView with JS, uncomment the following
# and specify the fully qualified class name to the JavaScript interface
# class:
#-keepclassmembers class fqcn.of.javascript.interface.for.webview {
#   public *;
#}

# Uncomment this to preserve the line number information for
# debugging stack traces.
#-keepattributes SourceFile,LineNumberTable

# If you keep the line number information, uncomment this to
# hide the original source file name.
#-renamesourcefileattribute SourceFile

# MediaPlugin 由 Tauri 通过反射实例化（identifier + 类名），R8 看不到显式引用，
# release 混淆时必须保留类本体、内部类以及 @InvokeArg 参数类的字段名。
-keep class com.nas.app.MediaPlugin { *; }
-keep class com.nas.app.MediaPlugin$* { *; }
-keep class com.nas.app.*Args { *; }

# @TauriPlugin / @Command / @Permission / @InvokeArg 在运行时被反射读取。
-keepattributes *Annotation*