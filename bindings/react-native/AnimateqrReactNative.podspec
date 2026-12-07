require "json"

package = JSON.parse(File.read(File.join(__dir__, "package.json")))

Pod::Spec.new do |s|
  s.name         = "AnimateqrReactNative"
  s.version      = package["version"]
  s.summary      = package["description"]
  s.homepage     = package["homepage"]
  s.license      = package["license"]
  s.authors      = package["author"]

  s.platforms    = { :ios => "15.1" }
  s.source       = { :git => "https://github.com/Rasaboun/animateqr.git", :tag => "v#{s.version}" }

  # ios/vendor is unpacked from the release by scripts/vendor-ios.sh: the
  # library as a static framework, and the UniFFI Swift bindings built with it.
  s.source_files = "ios/*.{h,mm,swift}", "ios/vendor/Animateqr.swift"
  s.private_header_files = "ios/*.h"
  s.vendored_frameworks = "ios/vendor/animateqrFFI.xcframework"
  s.swift_version = "5.9"

  install_modules_dependencies(s)
end
