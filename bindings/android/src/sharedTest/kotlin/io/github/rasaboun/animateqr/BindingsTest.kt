// The generated Kotlin bindings, exercised from Kotlin. Runs on the JVM
// (src/test) and on Android (src/androidTest); expected bytes come from
// tests/cross_platform_hashes.txt, which the native Rust, WebAssembly and
// Swift builds are checked against too.
package io.github.rasaboun.animateqr

import java.security.MessageDigest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

/** Where the shared test inputs come from: the repo on the JVM, assets on Android. */
interface Fixtures {
    /** A file in tests/fixtures/. */
    fun bytes(name: String): ByteArray

    /** The text of tests/cross_platform_hashes.txt. */
    fun hashes(): String
}

abstract class BindingsTest {
    abstract val fixtures: Fixtures

    private fun sha256(b: ByteArray) =
        MessageDigest.getInstance("SHA-256").digest(b).joinToString("") { "%02x".format(it) }

    private fun gifBuilder(options: Options): ByteArray =
        GifWriter("hello", options).use { w ->
            w.pushFrame(fixtures.bytes("frame0.rgba"), 40u, 30u, 30u)
            w.pushFrame(fixtures.bytes("frame1.rgba"), 40u, 30u, 120u)
            w.finish()
        }

    /** Same inputs and options as `outputs()` in crates/animateqr-wasm/tests/cross_platform.rs. */
    @Test
    fun everyCaseMatchesTheSharedHashes() {
        val picture = fixtures.bytes("picture.png")
        fun art(a: ArtOptions) = Options(art = a.copy(picture = picture))
        fun png(o: Options) = generate("hello", o, Format.Png)
        val built = gifBuilder(Options())
        val outputs = listOf(
            "picture_input" to picture,
            "png_default" to png(Options()),
            "jpeg_default" to generate("hello", Options(), Format.Jpeg(90u)),
            "jpeg_quality_40" to generate("hello", Options(), Format.Jpeg(40u)),
            "svg_default" to generateSvg("hello", Options()).toByteArray(Charsets.UTF_8),
            "ec_level_l" to png(Options(ecLevel = EcLevel.L)),
            "ec_level_q" to png(Options(ecLevel = EcLevel.Q)),
            "ec_level_h" to png(Options(ecLevel = EcLevel.H)),
            "version_3" to png(Options(version = 3u)),
            "module_px_5" to png(Options(modulePx = 5u)),
            "quiet_zone_9" to png(Options(quietZone = 9u)),
            "quiet_zone_0" to png(Options(quietZone = 0u)),
            "dark" to png(Options(dark = Color(32u, 48u, 64u, 255u))),
            "light" to png(Options(light = Color(255u, 255u, 255u, 0u))),
            "module_shape" to png(Options(moduleShape = ModuleShape.ROUND)),
            "finder_shape" to png(Options(finderShape = FinderShape.ROUND)),
            "art_png" to png(art(ArtOptions())),
            "art_fit_cover" to png(art(ArtOptions(fit = Fit.COVER))),
            "art_contrast" to png(art(ArtOptions(contrast = 1.8f))),
            "art_brightness" to png(art(ArtOptions(brightness = 0.6f))),
            "art_color_mono" to png(art(ArtOptions(color = ColorMode.MONO))),
            "art_dot_ratio" to png(art(ArtOptions(dotRatio = 0.25f))),
            "art_module_shape" to png(art(ArtOptions()).copy(moduleShape = ModuleShape.ROUND)),
            "art_finder_shape_rounded" to
                png(art(ArtOptions()).copy(version = 3u, finderShape = FinderShape.ROUNDED)),
            "art_picture_corners" to
                png(art(ArtOptions(fit = Fit.COVER, pictureCorners = PictureCorners.ROUNDED))),
            "art_jpeg" to generate("hello", art(ArtOptions()), Format.Jpeg(75u)),
            "art_svg" to generateSvg("hello", art(ArtOptions())).toByteArray(Charsets.UTF_8),
            "logo_png" to png(Options(logo = Logo(picture, 0.3f, PictureCorners.ROUNDED))),
            "logo_svg" to
                generateSvg("hello", Options(logo = Logo(picture))).toByteArray(Charsets.UTF_8),
            "gif_builder" to built,
            "gif_builder_repeat" to gifBuilder(Options(repeat = 3u)),
            "gif_from_gif" to generateGif("hello", Options(), built),
            "gif_from_gif_mono" to
                generateGif("hello", Options(art = ArtOptions(color = ColorMode.MONO)), built),
        )
        val want = fixtures.hashes().lines()
            .filter { it.isNotBlank() && !it.startsWith("#") }
            .associate { it.substringBefore(' ') to it.substringAfter(' ') }
        assertEquals("case lists differ", want.keys, outputs.map { it.first }.toSet())
        val mismatched = outputs.filter { sha256(it.second) != want[it.first] }.map { it.first }
        assertEquals("Kotlin output differs from the shared hashes", emptyList<String>(), mismatched)
    }

    @Test
    fun errorsAreTyped() {
        assertThrows(AnimateqrException.InvalidOption::class.java) {
            generate("", Options(), Format.Png)
        }
        assertThrows(AnimateqrException.DataTooLong::class.java) {
            generate("a".repeat(3000), Options(), Format.Png)
        }
        val e = assertThrows(AnimateqrException.InvalidOption::class.java) {
            generate("hello", Options(modulePx = 0u), Format.Png)
        }
        assertTrue(e.message!!, e.message!!.contains("module_px"))
    }

    /** Text a C API could not carry (an embedded NUL) and non-ASCII text cross the Kotlin-to-Rust boundary intact. */
    @Test
    fun textWithNulAndUnicodeReadsBack() {
        for (text in listOf("a\u0000b", "é 🎉 漢字")) {
            assertTrue(text, check(generate(text, Options(), Format.Png), text).passed)
        }
    }

    @Test
    fun checkReportsLowContrast() {
        val blue = Options(dark = Color(0x3bu, 0x82u, 0xf6u))
        val faint = check(generate("hello", blue, Format.Png), "hello")
        assertFalse(faint.passed)
        assertTrue(faint.lowContrast)
        val plain = check(generate("hello", Options(), Format.Png), "hello")
        assertTrue(plain.passed)
        assertFalse(plain.lowContrast)
    }

    @Test
    fun gifWriterAfterFinishThrows() {
        val w = GifWriter("hello", Options())
        w.pushFrame(fixtures.bytes("frame0.rgba"), 40u, 30u, 30u)
        w.finish()
        val e = assertThrows(AnimateqrException.InvalidOption::class.java) { w.finish() }
        assertEquals("invalid option: GIF writer is already finished", e.message)
        w.close()
    }
}
