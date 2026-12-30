# animateqr-react-native

<p align="center">
  <img src="https://raw.githubusercontent.com/Rasaboun/animateqr/main/docs/readme/banner.webp" width="760" alt="Three QR codes for https://animateqr.com fanned out like cards: a laughing face, a frog that moves, and an egg frying in a pan">
</p>

QR codes that **scan**, **look good**, and **come out the same on every platform**, for React
Native apps, with Expo or without. It wraps the [animateqr](https://github.com/Rasaboun/animateqr)
Rust library through its Swift and Kotlin bindings, and writes the same bytes as every other
animateqr package.

- **Basic codes** as PNG, JPEG or SVG.
- **Art codes:** a picture blended into the code.
- **Video codes:** every frame of a GIF blended into the code, written as an animated GIF.
- **`check()`:** decodes a finished image and tells you whether it reads back as your text.

## Requirements

- React Native 0.80 or later (Expo SDK 54 or later), with the New Architecture. Tested on 0.88
  and Expo SDK 58.
- iOS 15.1 or later, Android 7.0 (API 24) or later.
- Expo apps need a development build; **Expo Go can't load it**, as with any library that has
  native code.

## Install

**Expo:**

```sh
npx expo install animateqr-react-native
npx expo run:ios      # or run:android, or an EAS build
```

**React Native without Expo:**

```sh
npm install animateqr-react-native
cd ios && bundle exec pod install
```

## Use

```tsx
import { useState } from 'react';
import { Button, Image } from 'react-native';
import * as ImagePicker from 'expo-image-picker';
import { check, generate } from 'animateqr-react-native';

export function ArtCode() {
  const [uri, setUri] = useState<string>();
  async function make() {
    const picked = await ImagePicker.launchImageLibraryAsync({ mediaTypes: ['images'] });
    if (picked.canceled) return;
    const code = await generate('https://example.com', {
      art: { picture: picked.assets[0].uri },
      dark: [58, 32, 8, 255],
    });
    const report = await check(code, 'https://example.com');
    if (!report.passed) console.warn('This code may not scan: try a darker colour or bigger dots.');
    setUri(code);
  }
  return (
    <>
      <Button title="Make an art code" onPress={make} />
      {uri && <Image source={{ uri }} style={{ width: 296, height: 296 }} />}
    </>
  );
}
```

Any image picker works: pickers that return `file://` URIs can pass them straight in.

## API

Every call returns a Promise and runs on a background thread, so the app stays responsive while a
GIF is drawn.

| Call | Resolves to |
|---|---|
| `generate(text, options?, format?)` | the `file://` URI of a PNG (default) or JPEG: `format` is `'png'`, `'jpeg'` (quality 90) or `{ jpeg: quality }` |
| `generateSvg(text, options?)` | SVG markup |
| `generateGif(text, options, gif)` | the `file://` URI of an animated GIF, from the GIF at `gif` |
| `check(image, expectedText)` | `{ passed, decodedText, lowContrast }` |

- **Files in:** `art.picture`, `logo.picture`, `gif` and `image` are `file://` URIs or absolute paths. Copy
  anything else (`content://`, `ph://`, a download) to a file first.
- **Files out:** new files named `animateqr-<uuid>.png|jpg|gif` in the app's cache directory,
  which the system may clear. Move the ones you keep.
- **Options:** the same as the `animateqr` npm package (`ecLevel`, `version`, `modulePx`,
  `quietZone`, `dark`, `light`, `moduleShape`, `finderShape`, `art`, `logo`, `limits`, `repeat`), with colours as `[r, g, b, a]`. Each
  one left out uses the library default. See the
  [library README](https://github.com/Rasaboun/animateqr#readme) for what they do, and
  [Dot size](https://github.com/Rasaboun/animateqr#dot-size) for `art.dotRatio`.
- **Errors** reject with an `Error` whose `code` is `InvalidOption`, `DataTooLong`,
  `LimitExceeded`, `UnreadableImage` or `EncodeFailed`, and whose `message` is the library's. An
  unknown option name is an `InvalidOption`, so a typo never goes unnoticed.

## Building from source

The package ships the compiled library; this repository does not commit it. To build the package
yourself, from `bindings/react-native` (macOS for the iOS part):

```sh
# Animateqr-swift.zip and animateqr.aar from a GitHub release, or built with
# crates/animateqr-ffi/scripts/build-apple.sh --zip and build-android.sh
scripts/vendor-ios.sh Animateqr-swift.zip
scripts/vendor-android.sh animateqr.aar
scripts/check-vendored.sh --ios --android
yarn install
npm pack
```

Install the tarball in an app with `npm install ./animateqr-react-native-<version>.tgz`.

**Testing.** `yarn test` runs the TypeScript tests. On a device, two example apps run the same
self-test (`selftest/selftest.ts`), which checks every option against the hashes every animateqr
platform must match. They show the result and write it to `animateqr-selftest.json` in the app's
cache directory:

- `example/`, plain React Native: `yarn example start`, then `yarn example ios` or
  `yarn example android` (run `bundle exec pod install` in `example/ios` first);
- `example-expo/`, which installs the packed package: copy the tarball to
  `example-expo/animateqr-react-native.tgz`, then `npm install` and `npx expo run:ios` or
  `run:android`.

## Licence

`MIT OR Apache-2.0`, like animateqr. The package also contains code from other projects, each under
its own licence; their notices are in `THIRD-PARTY-NOTICES`.
