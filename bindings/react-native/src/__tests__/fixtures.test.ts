import { describe, expect, it } from '@jest/globals';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { GIF_BASE64, HASHES, PICTURE_PNG_BASE64 } from '../../selftest/fixtures';

const sha256 = (base64: string) =>
  createHash('sha256').update(Buffer.from(base64, 'base64')).digest('hex');

const shared = Object.fromEntries(
  readFileSync(join(__dirname, '..', '..', '..', '..', 'tests/cross_platform_hashes.txt'), 'utf8')
    .split('\n')
    .filter((line) => line && !line.startsWith('#'))
    .map((line) => line.split(' '))
);

describe('the device self-test fixtures', () => {
  it('carry every shared hash, so the self-test checks what every other platform checks', () => {
    expect(HASHES).toEqual(shared);
  });

  it('are the shared inputs, byte for byte', () => {
    expect(sha256(PICTURE_PNG_BASE64)).toBe(shared.picture_input);
    expect(sha256(GIF_BASE64)).toBe(shared.gif_builder);
  });
});
