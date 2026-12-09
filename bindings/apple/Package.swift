// swift-tools-version:5.9
// animateqr for Swift (iOS and macOS), as a local package with its tests.
// Sources/Animateqr/Animateqr.swift and animateqrFFI.xcframework are generated
// by crates/animateqr-ffi/scripts/build-apple.sh; they are not committed.
import PackageDescription

let package = Package(
    name: "Animateqr",
    platforms: [.iOS(.v15), .macOS(.v12)],
    products: [.library(name: "Animateqr", targets: ["Animateqr"])],
    targets: [
        .binaryTarget(name: "animateqrFFI", path: "animateqrFFI.xcframework"),
        .target(
            name: "Animateqr", dependencies: ["animateqrFFI"],
            resources: [.process("PrivacyInfo.xcprivacy")]),
        .testTarget(name: "AnimateqrTests", dependencies: ["Animateqr"]),
    ]
)
