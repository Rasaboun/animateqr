package io.github.rasaboun.animateqr

import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.runner.RunWith

/** Reads the shared inputs from the test APK's assets (the repo's tests/ dir). */
object AndroidFixtures : Fixtures {
    private val assets get() = InstrumentationRegistry.getInstrumentation().context.assets

    override fun bytes(name: String) = assets.open("fixtures/$name").use { it.readBytes() }

    override fun hashes() =
        assets.open("cross_platform_hashes.txt").use { it.readBytes().toString(Charsets.UTF_8) }
}

/** The shared tests on an Android device or emulator, against the AAR's .so. */
@RunWith(AndroidJUnit4::class)
class BindingsInstrumentedTest : BindingsTest() {
    override val fixtures: Fixtures = AndroidFixtures
}
