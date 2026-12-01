package io.github.rasaboun.animateqr

import java.io.File

/** Reads the shared inputs from the repo (Gradle runs tests in bindings/android). */
object JvmFixtures : Fixtures {
    private val root: File = generateSequence(File("").absoluteFile) { it.parentFile }
        .first { File(it, "tests/cross_platform_hashes.txt").isFile }

    override fun bytes(name: String) = File(root, "tests/fixtures/$name").readBytes()

    override fun hashes() = File(root, "tests/cross_platform_hashes.txt").readText()
}

/** The shared tests on the JVM, against the host build of the native library. */
class JvmBindingsTest : BindingsTest() {
    override val fixtures: Fixtures = JvmFixtures
}
