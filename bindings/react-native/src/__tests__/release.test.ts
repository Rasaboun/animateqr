/**
 * @jest-environment node
 * @jest-environment-options {"customExportConditions": ["node", "require"]}
 */
import { beforeAll, describe, expect, it } from '@jest/globals';
import { execFileSync } from 'node:child_process';
import { chmodSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { parse } from 'yaml';

// The release workflow's publishing rules. A job that may publish (one with
// id-token: write, which npm trusted publishing accepts) runs no build code:
// any build tool or dependency running there could mint a publishing token.
// And everything that can fail deterministically, packing included, finishes
// before anything is published.
type Step = { uses?: string; run?: string };
type Job = { needs?: string | string[]; permissions?: Record<string, string>; steps: Step[] };
const repo = join(__dirname, '..', '..', '..', '..');
const workflow = parse(readFileSync(join(repo, '.github/workflows/release.yml'), 'utf8')) as { jobs: Record<string, Job> };
const jobs = workflow.jobs;
const needs = (job: Job) => [job.needs ?? []].flat();

// all a publishing job may do: check out, set up npm, fetch a finished package, publish it
const allowedUses = /^actions\/(checkout|setup-node|download-artifact)@/;
const allowedRun = /^(npm install -g npm@\S+|scripts\/npm-publish-or-skip\.sh \S+)$/;

describe('the release workflow', () => {
  const publishing = Object.entries(jobs).filter(([, job]) => job.permissions?.['id-token'] === 'write');

  it('publishes both npm packages', () => {
    expect(publishing.map(([name]) => name).sort()).toEqual(['npm', 'npm-react-native']);
  });

  it.each(publishing.map(([name]) => [name]))('runs no build code in %s, which can mint publishing tokens', (name) => {
    for (const step of jobs[name]!.steps) {
      if (step.uses) expect(step.uses).toMatch(allowedUses);
      if (step.run) expect(step.run.trim()).toMatch(allowedRun);
    }
  });

  it('packs the React Native package before crates.io publishes anything', () => {
    expect(needs(jobs['crates']!)).toContain('react-native-pack');
    expect(jobs['react-native-pack']!.permissions?.['id-token']).toBeUndefined();
  });

  it('checks what the React Native tarball holds, not only its size', () => {
    const pack = jobs['react-native-pack']!.steps.map((s) => s.run ?? '').join('\n');
    expect(pack).toContain('ios/vendor/animateqrFFI.xcframework/Info.plist');
    expect(pack).toContain('android/libs/animateqr-bindings.jar');
    expect(pack).toContain('libanimateqr_ffi.so');
  });
});

describe('scripts/npm-publish-or-skip.sh', () => {
  // A stand-in npm on PATH: every package counts as published already, and
  // publish packs instead, so the test sees which package npm would publish.
  const dir = mkdtempSync(join(tmpdir(), 'npm-publish-or-skip-'));
  const realNpm = execFileSync('sh', ['-c', 'command -v npm'], { encoding: 'utf8' }).trim();

  beforeAll(() => {
    mkdirSync(join(dir, 'bin'));
    writeFileSync(
      join(dir, 'bin', 'npm'),
      '#!/bin/sh\ncase "$1" in\n  view) echo 1.0.0 ;;\n  publish) exec "$REAL_NPM" pack "$2" --dry-run --json --ignore-scripts ;;\n  *) exit 2 ;;\nesac\n'
    );
    chmodSync(join(dir, 'bin', 'npm'), 0o755);
    mkdirSync(join(dir, 'npm-package'));
    writeFileSync(join(dir, 'npm-package', 'package.json'), '{"name": "animateqr-publish-test", "version": "1.0.0"}');
    mkdirSync(join(dir, 'react-native'));
    execFileSync(realNpm, ['pack', './npm-package', '--pack-destination', 'react-native', '--ignore-scripts'], {
      cwd: dir,
      stdio: 'ignore',
    });
  });

  // the arguments in the shape release.yml passes them: a bare directory name
  // and a relative path, which npm would read as a registry name and a GitHub repo
  it.each([['a package directory', 'npm-package'], ['a tarball', 'react-native/animateqr-publish-test-1.0.0.tgz']])(
    'publishes %s from disk, not a namesake on npm or GitHub',
    (_kind, target) => {
      const out = execFileSync(join(repo, 'scripts/npm-publish-or-skip.sh'), [target], {
        cwd: dir,
        encoding: 'utf8',
        env: { ...process.env, PATH: `${join(dir, 'bin')}:${process.env.PATH}`, REAL_NPM: realNpm },
        stdio: ['ignore', 'pipe', 'ignore'],
      });
      expect(JSON.parse(out)[0].name).toBe('animateqr-publish-test');
    },
    60_000
  );
});
