import Foundation

/// The iOS side of the module, over the UniFFI bindings (ios/vendor/Animateqr.swift):
/// options from JavaScript to the library's types, input files read, output files
/// written to the app's Caches directory, and every call on a background queue so
/// the JavaScript thread never waits. Errors reject with the AnimateqrError case
/// name as the code and the library's message.
///
/// The methods are not named after the library's functions (generate, check, …),
/// which a method of the same name would hide.
@objc(AnimateqrImpl)
public final class AnimateqrImpl: NSObject {
  public typealias Resolve = (Any?) -> Void
  public typealias Reject = (String, String) -> Void

  @objc public func image(
    _ text: String, options: NSDictionary, format: String, jpegQuality: Double,
    resolve: @escaping Resolve, reject: @escaping Reject
  ) {
    run(resolve, reject) {
      let format: Format =
        format == "jpeg" ? .jpeg(quality: try whole(jpegQuality, "format.jpeg")) : .png
      let bytes = try generate(text: text, options: try toOptions(options), format: format)
      return try write(bytes, ext: format == .png ? "png" : "jpg")
    }
  }

  @objc public func svg(
    _ text: String, options: NSDictionary, resolve: @escaping Resolve, reject: @escaping Reject
  ) {
    run(resolve, reject) { try generateSvg(text: text, options: try toOptions(options)) }
  }

  @objc public func gif(
    _ text: String, options: NSDictionary, gifUri: String,
    resolve: @escaping Resolve, reject: @escaping Reject
  ) {
    run(resolve, reject) {
      let bytes = try generateGif(text: text, options: try toOptions(options), gif: try read(gifUri))
      return try write(bytes, ext: "gif")
    }
  }

  @objc public func scan(
    _ imageUri: String, expectedText: String, resolve: @escaping Resolve, reject: @escaping Reject
  ) {
    run(resolve, reject) {
      let report = try check(image: try read(imageUri), expectedText: expectedText)
      return [
        "passed": report.passed,
        "decodedText": report.decodedText as Any? ?? NSNull(),
        "lowContrast": report.lowContrast,
      ] as NSDictionary
    }
  }
}

/// An error this file raises itself, with its JavaScript code.
private struct Fail: Error {
  let code: String
  let message: String
}

private func run(_ resolve: @escaping (Any?) -> Void, _ reject: @escaping (String, String) -> Void, _ work: @escaping () throws -> Any) {
  DispatchQueue.global(qos: .userInitiated).async {
    do {
      resolve(try work())
    } catch let error as AnimateqrError {
      switch error {
      case .InvalidOption(let message): reject("InvalidOption", message)
      case .DataTooLong(let message): reject("DataTooLong", message)
      case .LimitExceeded(let message): reject("LimitExceeded", message)
      case .UnreadableImage(let message): reject("UnreadableImage", message)
      case .EncodeFailed(let message): reject("EncodeFailed", message)
      }
    } catch let error as Fail {
      reject(error.code, error.message)
    } catch {
      reject("EncodeFailed", error.localizedDescription)
    }
  }
}

/// A file:// URI (percent-encoded) or an absolute path, as a path.
private func path(_ uri: String) -> String {
  guard uri.hasPrefix("file://") else { return uri }
  let rest = String(uri.dropFirst("file://".count))
  return rest.removingPercentEncoding ?? rest
}

private func read(_ uri: String) throws -> Data {
  let file = path(uri)
  do {
    return try Data(contentsOf: URL(fileURLWithPath: file))
  } catch {
    throw Fail(code: "UnreadableImage", message: "cannot read \(file): \(error.localizedDescription)")
  }
}

private func write(_ bytes: Data, ext: String) throws -> String {
  let caches = FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask)[0]
  let url = caches.appendingPathComponent("animateqr-\(UUID().uuidString).\(ext)")
  do {
    try bytes.write(to: url)
  } catch {
    throw Fail(code: "EncodeFailed", message: "cannot write \(url.path): \(error.localizedDescription)")
  }
  return url.absoluteString
}

// TypeScript (src/wire.ts) has already checked names and types; these
// conversions still refuse anything that does not fit instead of trapping.

private func invalid(_ message: String) -> Fail { Fail(code: "InvalidOption", message: message) }

private func whole<T: FixedWidthInteger>(_ value: Any?, _ name: String) throws -> T {
  guard let number = value as? NSNumber, let result = T(exactly: number.doubleValue) else {
    throw invalid("\(name) must be a whole number from \(T.min) to \(T.max)")
  }
  return result
}

private func real(_ value: Any?, _ name: String) throws -> Float {
  guard let number = value as? NSNumber else { throw invalid("\(name) must be a number") }
  return number.floatValue
}

private func color(_ value: Any?, _ name: String) throws -> Color {
  guard let c = value as? [Any], c.count == 4 else { throw invalid("\(name) must be [r, g, b, a]") }
  return Color(r: try whole(c[0], name), g: try whole(c[1], name), b: try whole(c[2], name), a: try whole(c[3], name))
}

private func choice<T>(_ value: Any?, _ name: String, _ choices: [String: T]) throws -> T {
  guard let key = value as? String, let result = choices[key] else {
    throw invalid("\(name) must be one of \(choices.keys.sorted().joined(separator: ", "))")
  }
  return result
}

private func toOptions(_ d: NSDictionary) throws -> Options {
  var o = Options()
  if let v = d["ecLevel"] { o.ecLevel = try choice(v, "ecLevel", ["L": .l, "M": .m, "Q": .q, "H": .h]) }
  if let v = d["version"] { o.version = try whole(v, "version") }
  if let v = d["modulePx"] { o.modulePx = try whole(v, "modulePx") }
  if let v = d["quietZone"] { o.quietZone = try whole(v, "quietZone") }
  if let v = d["dark"] { o.dark = try color(v, "dark") }
  if let v = d["light"] { o.light = try color(v, "light") }
  if let v = d["moduleShape"] { o.moduleShape = try choice(v, "moduleShape", ["square": .square, "round": .round]) }
  if let v = d["finderShape"] {
    o.finderShape = try choice(v, "finderShape", ["square": .square, "round": .round, "rounded": .rounded])
  }
  if let v = d["repeat"] { o.repeat = try whole(v, "repeat") }
  if let a = d["art"] as? NSDictionary {
    var art = ArtOptions()
    if let v = a["picture"] as? String { art.picture = try read(v) }
    if let v = a["fit"] { art.fit = try choice(v, "art.fit", ["contain": .contain, "cover": .cover]) }
    if let v = a["color"] { art.color = try choice(v, "art.color", ["color": .color, "mono": .mono]) }
    if let v = a["contrast"] { art.contrast = try real(v, "art.contrast") }
    if let v = a["brightness"] { art.brightness = try real(v, "art.brightness") }
    if let v = a["dotRatio"] { art.dotRatio = try real(v, "art.dotRatio") }
    if let v = a["pictureCorners"] {
      art.pictureCorners = try choice(v, "art.pictureCorners", ["square": .square, "rounded": .rounded])
    }
    o.art = art
  }
  if let l = d["logo"] as? NSDictionary {
    guard let picture = l["picture"] as? String else { throw invalid("logo.picture is missing") }
    var logo = Logo(picture: try read(picture))
    if let v = l["size"] { logo.size = try real(v, "logo.size") }
    if let v = l["corners"] {
      logo.corners = try choice(v, "logo.corners", ["square": .square, "rounded": .rounded])
    }
    o.logo = logo
  }
  if let l = d["limits"] as? NSDictionary {
    var limits = Limits()
    if let v = l["maxWidth"] { limits.maxWidth = try whole(v, "limits.maxWidth") }
    if let v = l["maxHeight"] { limits.maxHeight = try whole(v, "limits.maxHeight") }
    if let v = l["maxFrames"] { limits.maxFrames = try whole(v, "limits.maxFrames") }
    if let v = l["maxTotalPixels"] { limits.maxTotalPixels = try whole(v, "limits.maxTotalPixels") }
    o.limits = limits
  }
  return o
}
