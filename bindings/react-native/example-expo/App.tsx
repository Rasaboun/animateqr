import { useEffect, useState } from 'react';
import { ScrollView, StyleSheet, Text } from 'react-native';
import { File, Paths } from 'expo-file-system';
import { CryptoDigestAlgorithm, digest } from 'expo-crypto';
import * as animateqr from 'animateqr-react-native';
import { runSelfTest, type Host, type SelfTestResult } from '../selftest/selftest';

const bytesOf = (base64: string) => Uint8Array.from(atob(base64), (c) => c.charCodeAt(0));
const hex = (buffer: ArrayBuffer) =>
  Array.from(new Uint8Array(buffer), (b) => b.toString(16).padStart(2, '0')).join('');

const host: Host = {
  async writeBase64(name, base64) {
    const file = new File(Paths.cache, name);
    await file.write(bytesOf(base64));
    return file.uri;
  },
  sha256File: async (uri) => hex(await digest(CryptoDigestAlgorithm.SHA256, await new File(uri).bytes())),
};

// The same screen as example/src/App.tsx, with Expo's file and crypto modules:
// runs the self-test once, shows the result and writes it to
// animateqr-selftest.json in the cache directory for scripts to read.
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
