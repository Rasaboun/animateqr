import { useEffect, useState } from 'react';
import { ScrollView, StyleSheet, Text } from 'react-native';
import { CachesDirectoryPath, hash, writeFile } from '@dr.pogodin/react-native-fs';
import * as animateqr from 'animateqr-react-native';
import { runSelfTest, type Host, type SelfTestResult } from '../../selftest/selftest';

const path = (uri: string) => decodeURI(uri.replace(/^file:\/\//, ''));

const host: Host = {
  async writeBase64(name, base64) {
    const file = `${CachesDirectoryPath}/${name}`;
    await writeFile(file, base64, 'base64');
    return `file://${encodeURI(file)}`;
  },
  sha256File: (uri) => hash(path(uri), 'sha256'),
};

// Runs the self-test once and shows the result. It also writes it to
// animateqr-selftest.json in the cache directory, which scripts read from the
// simulator or emulator (React Native no longer prints app logs in Metro).
export default function App() {
  const [result, setResult] = useState<SelfTestResult | string>('running the self-test…');
  useEffect(() => {
    // \u escapes keep the JSON ASCII, which btoa needs
    const report = (summary: object) =>
      host.writeBase64(
        'animateqr-selftest.json',
        btoa(JSON.stringify(summary).replace(/[^\x00-\x7f]/g, (c) => `\\u${c.charCodeAt(0).toString(16).padStart(4, '0')}`))
      );
    runSelfTest(animateqr, host).then(
      (r) => {
        setResult(r);
        return report({ passed: r.passed.length, failed: r.failed });
      },
      (e) => {
        setResult(String(e));
        return report({ passed: 0, failed: [{ name: 'setup', detail: String(e) }] });
      }
    );
  }, []);
  return (
    <ScrollView contentContainerStyle={styles.container}>
      {typeof result === 'string' ? (
        <Text>{result}</Text>
      ) : (
        <>
          <Text style={styles.title}>
            {result.passed.length} passed, {result.failed.length} failed
          </Text>
          {result.failed.map((f) => (
            <Text key={f.name}>
              {f.name}: {f.detail}
            </Text>
          ))}
        </>
      )}
    </ScrollView>
  );
}

const styles = StyleSheet.create({
  container: { padding: 24, paddingTop: 80, gap: 8 },
  title: { fontSize: 20, fontWeight: '600' },
});
