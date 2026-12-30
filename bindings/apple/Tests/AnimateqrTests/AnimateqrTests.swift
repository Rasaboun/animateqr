// The generated Swift bindings, exercised from Swift. Expected bytes come
// from tests/cross_platform_hashes.txt, which the native Rust build and the
// WebAssembly build are checked against too; GIF frames are read back with
// Apple's ImageIO, a GIF reader independent of animateqr.
import Animateqr
import CryptoKit
import Foundation
import ImageIO
import XCTest

/// The repo root, found by walking up from this file (works on macOS and on
/// the iOS simulator, which shares the Mac's file system).
private let repoRoot: URL = {
    var dir = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
    while !FileManager.default.fileExists(
        atPath: dir.appendingPathComponent("tests/cross_platform_hashes.txt").path)
    {
        // fail at once rather than loop forever (a hang burns CI's time limit)
        precondition(dir.path != "/", "tests/cross_platform_hashes.txt not found above \(#filePath)")
        dir.deleteLastPathComponent()
    }
    return dir
}()

private func fixture(_ name: String) throws -> Data {
    try Data(contentsOf: repoRoot.appendingPathComponent("tests/fixtures/\(name)"))
}

private func sha256(_ data: Data) -> String {
    SHA256.hash(data: data).map { String(format: "%02x", $0) }.joined()
}

/// `case -> hash` from the shared file.
private func sharedHashes() throws -> [String: String] {
    let text = try String(
        contentsOf: repoRoot.appendingPathComponent("tests/cross_platform_hashes.txt"),
        encoding: .utf8)
    var out: [String: String] = [:]
    for line in text.split(separator: "\n") where !line.hasPrefix("#") {
        let parts = line.split(separator: " ")
        out[String(parts[0])] = String(parts[1])
    }
    return out
}

private func gifBuilder(_ options: Options) throws -> Data {
    let w = try GifWriter(text: "hello", options: options)
    try w.pushFrame(rgba: fixture("frame0.rgba"), width: 40, height: 30, delayMs: 30)
    try w.pushFrame(rgba: fixture("frame1.rgba"), width: 40, height: 30, delayMs: 120)
    return try w.finish()
}

final class AnimateqrTests: XCTestCase {
    /// Same inputs and options as `outputs()` in
    /// crates/animateqr-wasm/tests/cross_platform.rs.
    func testEveryCaseMatchesTheSharedHashes() throws {
        let picture = try fixture("picture.png")
        let art = { (a: ArtOptions) -> Options in
            var a = a
            a.picture = picture
            return Options(art: a)
        }
        let png = { (o: Options) in try generate(text: "hello", options: o, format: .png) }
        let built = try gifBuilder(Options())
        let outputs: [(String, Data)] = [
            ("picture_input", picture),
            ("png_default", try png(Options())),
            ("jpeg_default", try generate(text: "hello", options: Options(), format: .jpeg(quality: 90))),
            ("jpeg_quality_40", try generate(text: "hello", options: Options(), format: .jpeg(quality: 40))),
            ("svg_default", Data(try generateSvg(text: "hello", options: Options()).utf8)),
            ("ec_level_l", try png(Options(ecLevel: .l))),
            ("ec_level_q", try png(Options(ecLevel: .q))),
            ("ec_level_h", try png(Options(ecLevel: .h))),
            ("version_3", try png(Options(version: 3))),
            ("module_px_5", try png(Options(modulePx: 5))),
            ("quiet_zone_9", try png(Options(quietZone: 9))),
            ("quiet_zone_0", try png(Options(quietZone: 0))),
            ("dark", try png(Options(dark: Color(r: 32, g: 48, b: 64, a: 255)))),
            ("light", try png(Options(light: Color(r: 255, g: 255, b: 255, a: 0)))),
            ("module_shape", try png(Options(moduleShape: .round))),
            ("finder_shape", try png(Options(finderShape: .round))),
            ("art_png", try png(art(ArtOptions()))),
            ("art_fit_cover", try png(art(ArtOptions(fit: .cover)))),
            ("art_contrast", try png(art(ArtOptions(contrast: 1.8)))),
            ("art_brightness", try png(art(ArtOptions(brightness: 0.6)))),
            ("art_color_mono", try png(art(ArtOptions(color: .mono)))),
            ("art_dot_ratio", try png(art(ArtOptions(dotRatio: 0.25)))),
            ("art_module_shape", try png(Options(art: ArtOptions(picture: picture), moduleShape: .round))),
            ("art_finder_shape_rounded", try png(Options(version: 3, art: ArtOptions(picture: picture), finderShape: .rounded))),
            ("art_picture_corners", try png(art(ArtOptions(fit: .cover, pictureCorners: .rounded)))),
            ("art_jpeg", try generate(text: "hello", options: art(ArtOptions()), format: .jpeg(quality: 75))),
            ("art_svg", Data(try generateSvg(text: "hello", options: art(ArtOptions())).utf8)),
            ("logo_png", try png(Options(logo: Logo(picture: picture, size: 0.3, corners: .rounded)))),
            ("logo_svg", Data(try generateSvg(text: "hello", options: Options(logo: Logo(picture: picture))).utf8)),
            ("gif_builder", built),
            ("gif_builder_repeat", try gifBuilder(Options(repeat: 3))),
            ("gif_from_gif", try generateGif(text: "hello", options: Options(), gif: built)),
            ("gif_from_gif_mono", try generateGif(
                text: "hello", options: Options(art: ArtOptions(color: .mono)), gif: built)),
        ]
        let want = try sharedHashes()
        XCTAssertEqual(Set(outputs.map { $0.0 }), Set(want.keys), "case lists differ")
        let mismatched = outputs.filter { sha256($0.1) != want[$0.0] }.map { $0.0 }
        XCTAssertEqual(mismatched, [], "Swift output differs from the shared hashes")
    }

    func testErrorsAreTyped() {
        XCTAssertThrowsError(try generate(text: "", options: Options(), format: .png)) { e in
            guard case AnimateqrError.InvalidOption = e else { return XCTFail("\(e)") }
        }
        let long = String(repeating: "a", count: 3000)
        XCTAssertThrowsError(try generate(text: long, options: Options(), format: .png)) { e in
            guard case AnimateqrError.DataTooLong = e else { return XCTFail("\(e)") }
        }
        XCTAssertThrowsError(try generate(text: "hello", options: Options(modulePx: 0), format: .png)) { e in
            guard case AnimateqrError.InvalidOption(let message) = e else { return XCTFail("\(e)") }
            XCTAssertTrue(message.contains("module_px"), message)
        }
    }

    // Text a C API could not carry (an embedded NUL) and non-ASCII text cross
    // the Swift-to-Rust boundary intact and read back exactly.
    func testTextWithNulAndUnicodeReadsBack() throws {
        for text in ["a\u{0}b", "é 🎉 漢字"] {
            let png = try generate(text: text, options: Options(), format: .png)
            XCTAssertTrue(try check(image: png, expectedText: text).passed, text)
        }
    }

    func testCheckReportsLowContrast() throws {
        let blue = Options(dark: Color(r: 0x3b, g: 0x82, b: 0xf6))
        let faint = try check(
            image: try generate(text: "hello", options: blue, format: .png), expectedText: "hello")
        XCTAssertFalse(faint.passed)
        XCTAssertTrue(faint.lowContrast)
        let plain = try check(
            image: try generate(text: "hello", options: Options(), format: .png), expectedText: "hello")
        XCTAssertTrue(plain.passed)
        XCTAssertFalse(plain.lowContrast)
    }

    func testGifReadsBackWithImageIO() throws {
        let gif = try gifBuilder(Options())
        let source = try XCTUnwrap(CGImageSourceCreateWithData(gif as CFData, nil))
        XCTAssertEqual(CGImageSourceGetCount(source), 2)
        // 30 and 120 ms round to 3 and 12 hundredths of a second
        for (i, delay) in [0.03, 0.12].enumerated() {
            let props = try XCTUnwrap(
                CGImageSourceCopyPropertiesAtIndex(source, i, nil) as? [CFString: Any])
            // "hello" is version 1: 21 modules + 2 x 4 margin, 8 px each
            XCTAssertEqual(props[kCGImagePropertyPixelWidth] as? Int, 232)
            XCTAssertEqual(props[kCGImagePropertyPixelHeight] as? Int, 232)
            let gifProps = try XCTUnwrap(props[kCGImagePropertyGIFDictionary] as? [CFString: Any])
            let got = try XCTUnwrap(gifProps[kCGImagePropertyGIFUnclampedDelayTime] as? Double)
            XCTAssertEqual(got, delay, accuracy: 0.0001, "frame \(i)")
        }
    }

    func testGifWriterAfterFinishThrows() throws {
        let w = try GifWriter(text: "hello", options: Options())
        try w.pushFrame(rgba: fixture("frame0.rgba"), width: 40, height: 30, delayMs: 30)
        _ = try w.finish()
        XCTAssertThrowsError(try w.finish()) { e in
            XCTAssertEqual(
                e as? AnimateqrError,
                .InvalidOption(message: "invalid option: GIF writer is already finished"))
        }
    }
}
