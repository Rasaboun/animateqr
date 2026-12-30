// swift-tools-version:5.9
// animateqr for Swift (iOS, macOS): add https://github.com/Rasaboun/animateqr in Xcode.
// On main the binary target is the local build from crates/animateqr-ffi/scripts/build-apple.sh.
// Each release tag's commit (scripts/swift-release.sh) points it at that release's
// animateqrFFI.xcframework.zip instead, and holds the generated Animateqr.swift.
// Tests and the standalone local package live in bindings/apple.
import PackageDescription

let package = Package(
    name: "Animateqr",
    platforms: [.iOS(.v15), .macOS(.v12)],
    products: [.library(name: "Animateqr", targets: ["Animateqr"])],
    targets: [
        .binaryTarget(name: "animateqrFFI", url: "https://github.com/Rasaboun/animateqr/releases/download/v0.5.0/animateqrFFI.xcframework.zip", checksum: "d3c7879efbd08afb1e88a4c2cd77430b2a109721e0b0cb7a990379e9c93f2be3"),
        .target(
            name: "Animateqr", dependencies: ["animateqrFFI"], path: "bindings/apple/Sources/Animateqr",
            resources: [.process("PrivacyInfo.xcprivacy")]),
    ]
)
