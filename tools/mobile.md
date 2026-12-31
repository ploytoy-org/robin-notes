# NSH 移动端构建指南

iOS 与 Android 原生工程均位于 [platform/](../platform/)，使用 `nsh-build` 模板 3、native 协议 2（NSH `0.12.0`），可直接用 Xcode 或 Android Studio 打开和调试。

## 准备环境

| 平台 | 推荐配置 |
| --- | --- |
| 通用 | Rust nightly（Edition 2024）、NSH CLI `0.12.0`、`nsh-build`、`app-scripts` |
| iOS | macOS、Xcode、iOS 15+ 最低部署版本 |
| Android | JDK 17、Android SDK 36、NDK `27.0.12077973`、minSdk 26 |

按需安装 Rust 移动端编译目标：

```sh
# Apple Silicon 模拟器与 iPhone 真机
rustup target add --toolchain nightly aarch64-apple-ios-sim aarch64-apple-ios
# Android
rustup target add --toolchain nightly aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
```

## 日常开发

```sh
sh run doctor
sh run dev:ios
sh run dev:android
```

- **应用标识**：Release 使用 `org.ploytoy.robinnotes`，Debug 默认使用 `org.ploytoy.robinnotes.nshdebug`，两者可共存于同一设备。
- **iOS 真机签名**：可在已忽略的 `platform/ios/Local.xcconfig` 中写入 `DEVELOPMENT_TEAM = 你的团队ID`，或通过环境变量 `NSH_IOS_TEAM` 指定。
- **冷启动外观同步**：入口 [app/src/lib.rs](../app/src/lib.rs) 已调用 `theme::install_launch_appearance(...)`，两端已配置匹配的静态启动底色资源（iOS `LaunchBackground.colorset`、Android `values/nsh_launch.xml` 与 `values-night/nsh_launch.xml`）。

## 打包与签名

```sh
sh run package:ios
sh run package:android
```

- Android 默认使用本机开发签名输出至 `dist/android/local/`；配置 `NSH_ANDROID_KEYSTORE`、`NSH_ANDROID_STORE_PASSWORD`、`NSH_ANDROID_KEY_ALIAS`、`NSH_ANDROID_KEY_PASSWORD` 后输出正式签名包至 `dist/android/distribution/`。
- iOS 默认使用 `platform/ios/ExportOptions.plist` 导出至 `dist/ios/debugging/`；CI 中使用 `tools/build/build.py package --platform apple` 构建公开的无签名 `ios-unsigned.ipa`（不含描述文件）。
