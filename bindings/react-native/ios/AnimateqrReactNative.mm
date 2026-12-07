#import "AnimateqrReactNative.h"

// The Swift half of this pod (AnimateqrImpl.swift); its header's path depends on
// whether the app builds pods as frameworks.
#if __has_include(<AnimateqrReactNative/AnimateqrReactNative-Swift.h>)
#import <AnimateqrReactNative/AnimateqrReactNative-Swift.h>
#else
#import "AnimateqrReactNative-Swift.h"
#endif

// The TurboModule: each method hands the call to AnimateqrImpl, which runs it on
// a background queue and settles the promise.
@implementation AnimateqrReactNative {
  AnimateqrImpl *_impl;
}

- (instancetype)init
{
  if ((self = [super init])) {
    _impl = [AnimateqrImpl new];
  }
  return self;
}

static void (^rejecter(RCTPromiseRejectBlock reject))(NSString *, NSString *)
{
  return ^(NSString *code, NSString *message) {
    reject(code, message, nil);
  };
}

- (void)generate:(NSString *)text
         options:(NSDictionary *)options
          format:(NSString *)format
     jpegQuality:(double)jpegQuality
         resolve:(RCTPromiseResolveBlock)resolve
          reject:(RCTPromiseRejectBlock)reject
{
  [_impl image:text options:options format:format jpegQuality:jpegQuality resolve:resolve reject:rejecter(reject)];
}

- (void)generateSvg:(NSString *)text
            options:(NSDictionary *)options
            resolve:(RCTPromiseResolveBlock)resolve
             reject:(RCTPromiseRejectBlock)reject
{
  [_impl svg:text options:options resolve:resolve reject:rejecter(reject)];
}

- (void)generateGif:(NSString *)text
            options:(NSDictionary *)options
             gifUri:(NSString *)gifUri
            resolve:(RCTPromiseResolveBlock)resolve
             reject:(RCTPromiseRejectBlock)reject
{
  [_impl gif:text options:options gifUri:gifUri resolve:resolve reject:rejecter(reject)];
}

- (void)check:(NSString *)imageUri
 expectedText:(NSString *)expectedText
      resolve:(RCTPromiseResolveBlock)resolve
       reject:(RCTPromiseRejectBlock)reject
{
  [_impl scan:imageUri expectedText:expectedText resolve:resolve reject:rejecter(reject)];
}

- (std::shared_ptr<facebook::react::TurboModule>)getTurboModule:
    (const facebook::react::ObjCTurboModule::InitParams &)params
{
  return std::make_shared<facebook::react::NativeAnimateqrReactNativeSpecJSI>(params);
}

+ (NSString *)moduleName
{
  return @"AnimateqrReactNative";
}

@end
