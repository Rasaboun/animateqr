import { TurboModuleRegistry, type CodegenTypes, type TurboModule } from 'react-native';

// What crosses into native code. Options arrive already checked by wire.ts;
// files are file:// URIs or absolute paths, and outputs are file:// URIs of
// new files in the app's cache directory.
export interface Spec extends TurboModule {
  generate(
    text: string,
    options: CodegenTypes.UnsafeObject,
    format: string, // 'png' | 'jpeg'
    jpegQuality: number
  ): Promise<string>;
  generateSvg(text: string, options: CodegenTypes.UnsafeObject): Promise<string>;
  generateGif(text: string, options: CodegenTypes.UnsafeObject, gifUri: string): Promise<string>;
  // { passed: boolean; decodedText: string | null; lowContrast: boolean }
  check(imageUri: string, expectedText: string): Promise<CodegenTypes.UnsafeObject>;
}

export default TurboModuleRegistry.getEnforcing<Spec>('AnimateqrReactNative');
