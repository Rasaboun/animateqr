package io.github.rasaboun.animateqr.reactnative

import com.facebook.react.bridge.ReactApplicationContext

class AnimateqrReactNativeModule(reactContext: ReactApplicationContext) :
  NativeAnimateqrReactNativeSpec(reactContext) {

  override fun multiply(a: Double, b: Double): Double {
    return a * b
  }

  companion object {
    const val NAME = NativeAnimateqrReactNativeSpec.NAME
  }
}
