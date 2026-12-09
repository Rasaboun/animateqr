/**
 * @jest-environment node
 * @jest-environment-options {"customExportConditions": ["node", "require"]}
 */
import { beforeAll, describe, expect, it } from '@jest/globals';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { chmodSync, copyFileSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { parse } from 'yaml';

// The release workflow's publishing rules. A job that may publish (one with
// id-token: write, which npm trusted publishing accepts) runs no build code:
// any build tool or dependency running there could mint a publishing token.
// And everything that can fail deterministically, packing included, finishes
// before anything is published. The Swift package's tag comes last of all:
// SwiftPM reads the release zip's checksum from the tagged Package.swift.
type Step = { uses?: string; run?: string; with?: Record<string, unknown> };
type Job = { needs?: string | string[]; permissions?: Record<string, string>; steps: Step[] };
const repo = join(__dirname, '..', '..', '..', '..');
type Trigger = { inputs?: Record<string, { required?: boolean }> } | null;
const workflow = parse(readFileSync(join(repo, '.github/workflows/release.yml'), 'utf8')) as {
  on: Record<string, Trigger>;
  concurrency?: { group?: string; 'cancel-in-progress'?: boolean };
  jobs: Record<string, Job>;
};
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

  it('starts by hand with a version, never from a pushed tag', () => {
    expect(Object.keys(workflow.on)).toEqual(['workflow_dispatch']);
    expect(workflow.on['workflow_dispatch']?.inputs?.['version']?.required).toBe(true);
  });

  it('never puts the version input straight into a script', () => {
    for (const job of Object.values(jobs)) for (const step of job.steps) expect(step.run ?? '').not.toContain('${{');
  });

  it('releases from main only, after checking the version', () => {
    const check = jobs['version']!.steps.map((s) => s.run ?? '').join('\n');
    expect(check).toContain('refs/heads/main');
    expect(check).toContain('git ls-remote');
  });

  it('tags the Swift release last, after every package is published', () => {
    expect(needs(jobs['github-release']!)).toContain('npm-react-native');
    // check-swift-release.sh (ios job) only checks; scripts/swift-release.sh tags
    const tagging = Object.entries(jobs).filter(([, j]) => j.steps.some((s) => /git push|(^|\s)scripts\/swift-release\.sh/.test(s.run ?? '')));
    expect(tagging.map(([name]) => name)).toEqual(['github-release']);
  });

  it('runs no build code in github-release, which can write to the repository', () => {
    for (const step of jobs['github-release']!.steps) {
      if (step.uses) expect(step.uses).toMatch(/^(actions\/(checkout|download-artifact)|softprops\/action-gh-release)@/);
      if (step.run) expect(step.run.trim()).toMatch(/^(scripts\/swift-release\.sh .+|git push origin "v\$VERSION")$/);
    }
  });

  it('fails the GitHub release when an asset path matches no file, instead of leaving it out', () => {
    const release = jobs['github-release']!.steps.find((s) => s.uses?.startsWith('softprops/action-gh-release@'));
    expect(release?.with?.['fail_on_unmatched_files']).toBe(true);
  });

  it('runs one release at a time, and never cancels one that is publishing', () => {
    expect(workflow.concurrency?.group).toBeTruthy();
    expect(workflow.concurrency?.['cancel-in-progress']).toBe(false);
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

describe('scripts/swift-release.sh', () => {
  // A stand-in for GitHub: a bare origin.git, and clones of it holding the
  // repo's root Package.swift and .gitignore, the files the script edits.
  const dir = mkdtempSync(join(tmpdir(), 'swift-release-'));
  const work = join(dir, 'work');
  const sha256 = (s: string) => createHash('sha256').update(s).digest('hex');
  const git = (cwd: string, ...args: string[]) =>
    execFileSync('git', ['-c', 'user.name=t', '-c', 'user.email=t@t', ...args], {
      cwd,
      encoding: 'utf8',
      stdio: ['ignore', 'pipe', 'pipe'],
    }).trim();
  const run = (cwd: string, ...args: string[]) =>
    execFileSync(join(repo, 'scripts/swift-release.sh'), args, { cwd, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] });
  // shallow and without tags, as actions/checkout leaves the release job's clone
  const clone = () => {
    const to = mkdtempSync(join(dir, 'clone-'));
    git(dir, 'clone', '-q', '--no-tags', '--depth', '1', `file://${join(dir, 'origin.git')}`, to);
    return to;
  };

  // what the release workflow does: tag 1.2.3 from a.zip, then push the tag
  beforeAll(() => {
    git(dir, 'init', '-q', '--bare', '-b', 'main', 'origin.git');
    mkdirSync(work);
    git(work, 'init', '-q', '-b', 'main');
    git(work, 'remote', 'add', 'origin', join(dir, 'origin.git'));
    copyFileSync(join(repo, 'Package.swift'), join(work, 'Package.swift'));
    copyFileSync(join(repo, '.gitignore'), join(work, '.gitignore'));
    git(work, 'add', '.');
    git(work, 'commit', '-q', '-m', 'main');
    git(work, 'push', '-q', 'origin', 'main');
    writeFileSync(join(dir, 'a.zip'), 'zip one');
    writeFileSync(join(dir, 'b.zip'), 'zip two');
    writeFileSync(join(dir, 'Animateqr.swift'), '// generated');
    run(work, '1.2.3', join(dir, 'a.zip'), join(dir, 'Animateqr.swift'));
    git(work, 'push', '-q', 'origin', 'v1.2.3');
  }, 30_000);

  it('tags a commit whose Package.swift points at the zip by URL and checksum', () => {
    const manifest = git(work, 'show', 'v1.2.3:Package.swift');
    expect(manifest).toContain('url: "https://github.com/Rasaboun/animateqr/releases/download/v1.2.3/animateqrFFI.xcframework.zip"');
    expect(manifest).toContain(`checksum: "${sha256('zip one')}"`);
    expect(manifest).not.toContain('path: "bindings/apple/animateqrFFI.xcframework"');
    expect(git(work, 'show', 'v1.2.3:bindings/apple/Sources/Animateqr/Animateqr.swift')).toBe('// generated');
    expect(git(work, 'cat-file', '-t', 'v1.2.3')).toBe('tag');
  });

  it('re-runs cleanly once the tag is pushed, with the same zip', () => {
    const fresh = clone();
    run(fresh, '1.2.3', join(dir, 'a.zip'), join(dir, 'Animateqr.swift'));
    expect(git(fresh, 'rev-parse', 'v1.2.3^{commit}')).toBe(git(work, 'rev-parse', 'v1.2.3^{commit}'));
  });

  it('refuses to re-tag a released version with a different zip', () => {
    expect(() => run(clone(), '1.2.3', join(dir, 'b.zip'), join(dir, 'Animateqr.swift'))).toThrow();
  });

  it('fails without the local binary target, instead of tagging a path-based manifest', () => {
    const fresh = clone();
    writeFileSync(join(fresh, 'Package.swift'), '// swift-tools-version:5.9\n');
    expect(() => run(fresh, '1.2.4', join(dir, 'a.zip'), join(dir, 'Animateqr.swift'))).toThrow();
    expect(git(fresh, 'tag', '-l', 'v1.2.4')).toBe('');
  });

  it('refuses a version that is not X.Y.Z', () => {
    expect(() => run(clone(), 'v1.2.5', join(dir, 'a.zip'), join(dir, 'Animateqr.swift'))).toThrow();
  });
});
