# Robin Notes · 知更笔记

> 一只守在本地数字花园里的知更鸟——轻快、克制、属于你自己的开源 Markdown 笔记应用。

**Robin Notes（知更笔记）** 是 [PloyToy](https://github.com/ploytoy-org) 体系下的本地优先笔记软件，使用全 **Rust**、[NSH](https://github.com/longbridge/nsh) 与 [nsh-components](https://github.com/ploytoy-org/nsh-components) 构建。

## 为什么叫「知更」

- **园丁之友 · 数字花园**：在英国文化中，知更鸟被称为「园丁之友」，总会在你打理花园翻土时轻巧停在身旁。个人笔记亦是一座需要长久耕耘的数字花园，知更笔记希望成为安静相伴的记录伙伴。
- **守巢留鸟 · 本地优先**：知更鸟不随候鸟迁徙，始终守在自己的庭院里，冬日仍在枝头轻鸣。你的笔记同样如此——不迁入黑盒云端，不依赖专有数据库，所有内容均以开放的纯 `.md` 文件安稳留在你自己的硬盘或 NAS 目录中，随时打开文件夹即可读写。
- **知以记事 · 更以致新**：「知」是见闻、思考与沉淀；「更」是守夜、更新与持续迭代。轻巧、干脆、不拖泥带水，专注于记录本身。

## 核心特性

- **纯文件系统存储**：直接打开本地目录作为工作区，无专有数据库锁定，天然兼容 Git、NAS 与任意同步工具。
- **全 Rust 跨平台架构**：桌面端（Windows / macOS / Linux）、移动端（iOS / Android）与 Web 共享同一套 Rust 核心与 NSH 界面。
- **原生体验**：借助 `nsh-components` 接入各平台原生控件、导航、弹窗与冷启动深浅色外观同步。

## 项目结构

- [app/](app/)：`robin-notes-app`，NSH `0.12` 应用入口与跨平台界面（基于 `nsh-components` 与 `robin-notes-core`）。
- [crates/core/](crates/core/)：`robin-notes-core`，工作区管理、配置、索引搜索、历史快照与本地存储核心（元信息目录为 `.robin/`）。
- [crates/utils/](crates/utils/)：`robin-notes-utils`，桌面平台文件系统与 Shell 辅助工具。
- [platform/ios/](platform/ios/) 与 [platform/android/](platform/android/)：由 `nsh-build` 初始化和维护的移动端原生工程。

## 快速开始

### 环境准备

将适配 NSH 0.12 的 `nsh-components` 放在本仓库的同级目录。两个应用共用该目录，组件库通过 Git 固定官方 `nsh-ui` 0.3.0 的提交 `6f92c7b`。首次解析依赖需要访问 GitHub。

- Rust nightly 工具链（支持 Edition 2024）
- [NSH CLI](https://github.com/longbridge/nsh) `0.12.0`
- [nsh-build](https://github.com/ploytoy-org/nsh-build) 与 [app-scripts](https://github.com/ploytoy-org/app-scripts)

```sh
cargo +nightly install --locked --git https://github.com/ploytoy-org/nsh-build.git
cargo +nightly install --locked --git https://github.com/ploytoy-org/app-scripts.git
```

### 常用命令

Linux / macOS 使用 `sh run <command>`，Windows 使用 `.\run.cmd <command>`（也可直接调用 `nsh-build` / `cargo`）：

```sh
sh run doctor       # 检查工具链与移动端原生工程状态
sh run dev          # 在当前桌面平台启动开发宿主
sh run dev:web      # 启动 Web 开发服务器
sh run dev:ios      # 选择 iOS 真机或模拟器运行 Debug
sh run dev:android  # 选择 Android 设备运行 Debug
sh run test         # 运行全部 workspace 测试
sh run lint         # 运行 clippy 严格检查
sh run fmt          # 检查 Rust 代码格式
```

## License

Robin Notes is licensed under the [Mozilla Public License 2.0](LICENSE).

See [COPYRIGHT](COPYRIGHT) for copyright information.
