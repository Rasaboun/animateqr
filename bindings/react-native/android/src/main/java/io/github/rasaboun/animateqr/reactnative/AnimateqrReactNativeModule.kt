package io.github.rasaboun.animateqr.reactnative

import android.net.Uri
import com.facebook.react.bridge.Arguments
import com.facebook.react.bridge.Promise
import com.facebook.react.bridge.ReactApplicationContext
import com.facebook.react.bridge.ReadableMap
import com.facebook.react.bridge.ReadableType
import io.github.rasaboun.animateqr.AnimateqrException
import io.github.rasaboun.animateqr.ArtOptions
import io.github.rasaboun.animateqr.Color
import io.github.rasaboun.animateqr.ColorMode
import io.github.rasaboun.animateqr.EcLevel
import io.github.rasaboun.animateqr.FinderShape
import io.github.rasaboun.animateqr.Fit
import io.github.rasaboun.animateqr.Format
import io.github.rasaboun.animateqr.Limits
import io.github.rasaboun.animateqr.Logo
import io.github.rasaboun.animateqr.ModuleShape
import io.github.rasaboun.animateqr.Options
import io.github.rasaboun.animateqr.PictureCorners
import java.io.File
import java.util.UUID
import java.util.concurrent.Executors
import java.util.concurrent.RejectedExecutionException

/**
 * The Android side of the module, over the UniFFI Kotlin bindings (android/libs):
 * options from JavaScript to the library's types, input files read, output files
 * written to the app's cache directory, and every call on a background thread so
 * the JavaScript thread never waits. Errors reject with the AnimateqrException
 * case name as the code and the library's message.
 *
 * The library's functions are called by their full names: this class's own
 * generate, check, … would hide them.
 */
class AnimateqrReactNativeModule(reactContext: ReactApplicationContext) :
  NativeAnimateqrReactNativeSpec(reactContext) {

  private val executor = Executors.newCachedThreadPool()

  override fun generate(text: String, options: ReadableMap, format: String, jpegQuality: Double, promise: Promise) =
    perform(promise) {
      val jpeg = format == "jpeg"
      val fmt = if (jpeg) Format.Jpeg(whole(jpegQuality, "format.jpeg", 255.0).toUByte()) else Format.Png
      write(io.github.rasaboun.animateqr.generate(text, toOptions(options), fmt), if (jpeg) "jpg" else "png")
    }

  override fun generateSvg(text: String, options: ReadableMap, promise: Promise) =
    perform(promise) { io.github.rasaboun.animateqr.generateSvg(text, toOptions(options)) }

  override fun generateGif(text: String, options: ReadableMap, gifUri: String, promise: Promise) =
    perform(promise) {
      write(io.github.rasaboun.animateqr.generateGif(text, toOptions(options), read(gifUri)), "gif")
    }

  override fun check(imageUri: String, expectedText: String, promise: Promise) =
    perform(promise) {
      val report = io.github.rasaboun.animateqr.check(read(imageUri), expectedText)
      Arguments.createMap().apply {
        putBoolean("passed", report.passed)
        report.decodedText?.let { putString("decodedText", it) } ?: putNull("decodedText")
        putBoolean("lowContrast", report.lowContrast)
      }
    }

  override fun invalidate() {
    executor.shutdown()
    super.invalidate()
  }

  /** An error this file raises itself, with its JavaScript code. */
  private class Fail(val code: String, override val message: String) : Exception(message)

  private fun perform(promise: Promise, work: () -> Any?) {
    try {
      executor.execute {
        try {
          promise.resolve(work())
        } catch (e: AnimateqrException) {
          promise.reject(codeOf(e), e.message ?: "")
        } catch (e: Fail) {
          promise.reject(e.code, e.message)
        } catch (e: Exception) {
          promise.reject("EncodeFailed", e.message ?: e.toString())
        }
      }
    } catch (e: RejectedExecutionException) {
      promise.reject("EncodeFailed", "the module has been shut down")
    }
  }

  private fun codeOf(e: AnimateqrException) = when (e) {
    is AnimateqrException.InvalidOption -> "InvalidOption"
    is AnimateqrException.DataTooLong -> "DataTooLong"
    is AnimateqrException.LimitExceeded -> "LimitExceeded"
    is AnimateqrException.UnreadableImage -> "UnreadableImage"
    is AnimateqrException.EncodeFailed -> "EncodeFailed"
  }

  /** A file:// URI (percent-encoded) or an absolute path, as a path. */
  private fun path(uri: String) = if (uri.startsWith("file://")) Uri.parse(uri).path ?: uri else uri

  private fun read(uri: String): ByteArray {
    val file = path(uri)
    return try {
      File(file).readBytes()
    } catch (e: Exception) {
      throw Fail("UnreadableImage", "cannot read $file: ${e.message}")
    }
  }

  private fun write(bytes: ByteArray, ext: String): String {
    val file = File(reactApplicationContext.cacheDir, "animateqr-${UUID.randomUUID()}.$ext")
    try {
      file.writeBytes(bytes)
    } catch (e: Exception) {
      throw Fail("EncodeFailed", "cannot write ${file.path}: ${e.message}")
    }
    return Uri.fromFile(file).toString()
  }

  // TypeScript (src/wire.ts) has already checked names and types; these
  // conversions still refuse anything that does not fit.

  private fun invalid(message: String) = Fail("InvalidOption", message)

  private fun whole(value: Double, name: String, max: Double): Long {
    if (value % 1.0 != 0.0 || value < 0 || value > max) {
      throw invalid("$name must be a whole number from 0 to ${max.toLong()}")
    }
    return value.toLong()
  }

  private fun ReadableMap.present(key: String) = hasKey(key) && !isNull(key)

  private fun ReadableMap.number(key: String, name: String): Double? {
    if (!present(key)) return null
    if (getType(key) != ReadableType.Number) throw invalid("$name must be a number")
    return getDouble(key)
  }

  private fun ReadableMap.whole(key: String, name: String, max: Double) = number(key, name)?.let { whole(it, name, max) }

  private fun ReadableMap.real(key: String, name: String) = number(key, name)?.toFloat()

  private fun <T> ReadableMap.choice(key: String, name: String, choices: Map<String, T>): T? {
    if (!present(key)) return null
    val value = if (getType(key) == ReadableType.String) getString(key) else null
    return choices[value] ?: throw invalid("$name must be one of ${choices.keys.joinToString(", ")}")
  }

  private fun ReadableMap.color(key: String, name: String): Color? {
    if (!present(key)) return null
    val c = if (getType(key) == ReadableType.Array) getArray(key) else null
    if (c == null || c.size() != 4) throw invalid("$name must be [r, g, b, a]")
    val part = { i: Int -> whole(c.getDouble(i), name, 255.0).toUByte() }
    return Color(part(0), part(1), part(2), part(3))
  }

  private fun ReadableMap.map(key: String) = if (present(key)) getMap(key) else null

  private fun toOptions(m: ReadableMap): Options {
    val u32 = 4294967295.0
    val corners = mapOf("square" to PictureCorners.SQUARE, "rounded" to PictureCorners.ROUNDED)
    val art = m.map("art")?.let { a ->
      ArtOptions(
        picture = if (a.present("picture")) read(a.getString("picture")!!) else null,
        fit = a.choice("fit", "art.fit", mapOf("contain" to Fit.CONTAIN, "cover" to Fit.COVER)),
        color = a.choice("color", "art.color", mapOf("color" to ColorMode.COLOR, "mono" to ColorMode.MONO)),
        contrast = a.real("contrast", "art.contrast"),
        brightness = a.real("brightness", "art.brightness"),
        dotRatio = a.real("dotRatio", "art.dotRatio"),
        pictureCorners = a.choice("pictureCorners", "art.pictureCorners", corners),
      )
    }
    val logo = m.map("logo")?.let { l ->
      if (!l.present("picture")) throw invalid("logo.picture is missing")
      Logo(
        picture = read(l.getString("picture")!!),
        size = l.real("size", "logo.size"),
        corners = l.choice("corners", "logo.corners", corners),
      )
    }
    val limits = m.map("limits")?.let { l ->
      Limits(
        maxWidth = l.whole("maxWidth", "limits.maxWidth", u32)?.toUInt(),
        maxHeight = l.whole("maxHeight", "limits.maxHeight", u32)?.toUInt(),
        maxFrames = l.whole("maxFrames", "limits.maxFrames", u32)?.toUInt(),
        maxTotalPixels = l.whole("maxTotalPixels", "limits.maxTotalPixels", 9007199254740991.0)?.toULong(),
      )
    }
    val moduleShapes = mapOf("square" to ModuleShape.SQUARE, "round" to ModuleShape.ROUND)
    val finderShapes =
      mapOf("square" to FinderShape.SQUARE, "round" to FinderShape.ROUND, "rounded" to FinderShape.ROUNDED)
    return Options(
      ecLevel = m.choice("ecLevel", "ecLevel", mapOf("L" to EcLevel.L, "M" to EcLevel.M, "Q" to EcLevel.Q, "H" to EcLevel.H)),
      version = m.whole("version", "version", 255.0)?.toUByte(),
      modulePx = m.whole("modulePx", "modulePx", u32)?.toUInt(),
      quietZone = m.whole("quietZone", "quietZone", u32)?.toUInt(),
      dark = m.color("dark", "dark"),
      light = m.color("light", "light"),
      art = art,
      limits = limits,
      repeat = m.whole("repeat", "repeat", 65535.0)?.toUShort(),
      moduleShape = m.choice("moduleShape", "moduleShape", moduleShapes),
      finderShape = m.choice("finderShape", "finderShape", finderShapes),
      logo = logo,
    )
  }

  companion object {
    const val NAME = NativeAnimateqrReactNativeSpec.NAME
  }
}
