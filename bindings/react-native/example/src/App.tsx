import { Text, View, StyleSheet } from 'react-native';
import { useEffect, useState } from 'react';
import { generateSvg } from 'animateqr-react-native';

export default function App() {
  const [result, setResult] = useState('…');
  useEffect(() => {
    generateSvg('hello').then(
      (svg) => setResult(`${svg.length} characters of SVG`),
      (e) => setResult(String(e))
    );
  }, []);
  return (
    <View style={styles.container}>
      <Text>{result}</Text>
    </View>
  );
}

const styles = StyleSheet.create({
  container: {
    flex: 1,
    alignItems: 'center',
    justifyContent: 'center',
  },
});
