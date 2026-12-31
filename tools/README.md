# Robin Notes 工具链与打包脚本

发布工作流会并排检出应用与 `ploytoy-org/nsh-components`。建议将仓库变量 `NSH_COMPONENTS_REV` 固定到已同步 NSH 0.12 的组件库提交。留空时使用组件库默认分支。仅存在于本机的改动不会进入 CI。

项目根目录的 [app_scripts.toml](../app_scripts.toml) 管理常用命令、图标生成和版本发布。

`sh run <cmd>`（Linux / macOS）与 `.\run.cmd <cmd>`（Windows）直接转交 `app-scripts run`。

## 常用命令

| 命令 | 用途 |
| --- | --- |
| `sh run doctor` | 检查 NSH、Rust 与移动端原生工程状态 |
| `sh run dev` / `dev:web` | 启动本机桌面或 Web 开发服务器 |
| `sh run dev:ios` / `dev:android` | 选择移动设备构建并启动 Debug（`--no-logs` 启动后退出） |
| `sh run build:ios` / `build:android` | 构建 Release（`--no-install` 仅编译） |
| `sh run package:ios` / `package:android` | 无需设备，本地导出移动安装包与调试符号 |
| `sh run package:win` / `package:mac` / `package:linux` / `package:web` | 调用 `nsh-build` 打包桌面或 Web 产物 |
| `sh run icon` | 从 `tools/assets/icons/` 一次性生成五端图标与默认工作区图标 |
| `sh run test` / `lint` / `fmt` | 运行测试、Clippy 严格检查与代码格式检查 |
| `sh run release --dry-run` | 预览版本升级与 `CHANGELOG.md` 变更 |

## iOS 工作区菜单回归检查

在模拟器启动 Robin Notes 和 WebDriverAgent 会话，打开测试工作区的分层笔记列表并回顶。准备足够多的行，让大标题可以完全收起。将命令中的名称换成首屏可见的测试文件夹和笔记。

```sh
python3 tools/ios/test_workspace_menu.py --port 8100 R8-Group R8-01.md
```

脚本比较首次显示、逐个点按进入并返回、上滑和回顶时的导航栏高度与菜单宽度。图标模式保留工作区名称作为辅助功能标签，不能只校验文字。iOS 27.2 上需覆盖首次返回后的再次滚动。

## 图标源文件（`tools/assets/icons/`）

- `robin_bird_dark.svg`：深炭黑折纸鸟身无损矢量（透明底，适配浅色系背景与衍生主题图标）。
- `robin_bird_light.svg`：冷月银白折纸鸟身无损矢量（透明底，适配深色系背景与暗色模式图标）。
- `icon.svg` / `icon.png`：默认主图标（暖纸白 `#F3EDE2` 底色 + 深炭黑鸟身），`1024×1024` 无透明底。
- `android/foreground.png`：Android 自适应图标透明前景图层（配合 `background = "#F3EDE2"` 与单色主题图自动生成）。
- `mask.png`：桌面与默认工作区圆角遮罩。

更换或微调图标后运行 `sh run icon` 即可同步刷新所有平台资源及 `platform/android/app_scripts.icons.json`。

## 构建与发布脚本（`tools/build/`）

CI（[.github/workflows/release.yml](../.github/workflows/release.yml)）与本地发布均通过 Python 脚本统一编排：

- `python3 tools/build/build.py check [--tag vX.Y.Z]`：校验 `nsh.json`、`Cargo.toml`、`Cargo.lock`、Android Gradle 与 iOS Xcode 版本和构建号一致。
- `python3 tools/build/build.py package --platform <windows-x64|windows-arm64|linux-x64|apple|android|web> --out artifacts`：按平台执行 NSH `0.12.0` / `nsh-build` 打包。
- `python3 tools/build/build.py finalize --dir installers [--tag vX.Y.Z]`：校验全部 9 个平台安装包结构与架构，统一重命名并生成 `SHA256SUMS`。
- `python3 tools/build/changelog.py --tag vX.Y.Z`：基于标准 Conventional Commits（`feat:`、`fix:`、`perf:`、`refactor:`、`docs:`、`revert:` 及 `!` 破坏性变更）生成 GitHub Release 说明。
- `python3 tools/build/test_build.py`：运行脚本单元测试。

移动端原生工程与签名细节见 [移动端构建指南](mobile.md)。
