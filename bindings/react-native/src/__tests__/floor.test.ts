import { describe, expect, it } from '@jest/globals';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

// React Native 0.80 is the oldest whose codegen reads the spec
// (CodegenTypes.UnsafeObject) and whose Kotlin (2.1) reads the bindings jar's
// Kotlin 2.2 metadata. Every place that states the floor must say the same.
const root = join(__dirname, '..', '..');
const repo = join(root, '..', '..');
const read = (path: string) => readFileSync(path, 'utf8');

describe('the React Native floor', () => {
  it('is 0.80 in the peer dependency, which npm warns about', () => {
    expect(JSON.parse(read(join(root, 'package.json'))).peerDependencies['react-native']).toBe('>=0.80');
  });

  it.each([
    ['the package README', join(root, 'README.md')],
    ['the repository README', join(repo, 'README.md')],
    ['the CHANGELOG', join(repo, 'CHANGELOG.md')],
  ])('is 0.80 (Expo SDK 54) in %s, and 0.76 is gone', (_name, path) => {
    const text = read(path);
    expect(text).toMatch(/React\s+Native\s+0\.80 or later/);
    expect(text).not.toMatch(/0\.76/);
  });
});
