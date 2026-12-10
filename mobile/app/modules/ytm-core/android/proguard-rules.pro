# Kept in a release app's shrinking (R8), for apps that use this module.

# JNA, which UniFFI's bindings call the Rust core through: it finds its classes and their
# fields by reflection, and its desktop-only window handle names AWT, which Android lacks.
-dontwarn java.awt.*
-keep class com.sun.jna.** { *; }
-keepclassmembers class * extends com.sun.jna.** { public *; }

# The bindings themselves: JNA reads their structures' fields and callbacks by name.
-keep class uniffi.** { *; }

# React Native's sideways scroll view's way to stop its coasting, which a shelf's snap
# (ShelfSnap) finds by name.
-keepclassmembers class com.facebook.react.views.scroll.ReactHorizontalScrollView {
  public void abortAnimation();
}
