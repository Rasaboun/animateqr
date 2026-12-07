import { describe, expect, it } from '@jest/globals';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

// The package root is bindings/react-native; the Cargo workspace is two levels up.
const root = join(__dirname, '..', '..');
const pkg = JSON.parse(readFileSync(join(root, 'package.json'), 'utf8'));
const cargo = readFileSync(join(root, '..', '..', 'Cargo.toml'), 'utf8');
const workspaceVersion = /\[workspace\.package\][^[]*?\nversion = "([^"]+)"/.exec(cargo)?.[1];

describe('package.json', () => {
  it('has the Cargo workspace version, so it ships with the native libraries it wraps', () => {
    expect(workspaceVersion).toBeDefined();
    expect(pkg.version).toBe(workspaceVersion);
  });

  it('has the library licence', () => {
    expect(pkg.license).toBe('MIT OR Apache-2.0');
  });
});
