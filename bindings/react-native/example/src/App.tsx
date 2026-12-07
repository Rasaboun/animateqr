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

// Runs the self-test once and shows the result; the ANIMATEQR_SELFTEST line in
// the Metro log is what the checks read.
export default function App() {
  const [result, setResult] = useState<SelfTestResult | string>('running the self-test…');
  useEffect(() => {
    runSelfTest(animateqr, host).then(
      (r) => {
        console.log(`ANIMATEQR_SELFTEST ${JSON.stringify({ passed: r.passed.length, failed: r.failed })}`);
        setResult(r);
      },
      (e) => {
        console.log(`ANIMATEQR_SELFTEST ${JSON.stringify({ passed: 0, failed: [{ name: 'setup', detail: String(e) }] })}`);
        setResult(String(e));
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
