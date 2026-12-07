/**
 * @jest-environment node
 * @jest-environment-options {"customExportConditions": ["node", "require"]}
 */
import { describe, expect, it } from '@jest/globals';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { parse } from 'yaml';

// The release workflow's publishing rules. A job that may publish (one with
// id-token: write, which npm trusted publishing accepts) runs no build code:
// any build tool or dependency running there could mint a publishing token.
// And everything that can fail deterministically, packing included, finishes
// before anything is published.
type Step = { uses?: string; run?: string };
type Job = { needs?: string | string[]; permissions?: Record<string, string>; steps: Step[] };
const workflow = parse(
  readFileSync(join(__dirname, '..', '..', '..', '..', '.github/workflows/release.yml'), 'utf8')
) as { jobs: Record<string, Job> };
const jobs = workflow.jobs;
const needs = (job: Job) => [job.needs ?? []].flat();

// all a publishing job may do: check out, set up npm, fetch a finished package, publish it
const allowedUses = /^actions\/(checkout|setup-node|download-artifact)@/;
const allowedRun = /^(npm install -g npm@\S+|scripts\/npm-publish-or-skip\.sh \S+.*)$/;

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
