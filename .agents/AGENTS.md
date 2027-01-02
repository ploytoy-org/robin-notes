# Robin Notes 开发规范

## Git 操作授权

- 默认直接在当前工作目录和当前分支（包括 `main` / `master`）修改代码并运行测试与验证，无需请求创建分支或 worktree 的许可。
- 用户没有明确要求某项 Git 操作时，不得执行任何 Git 命令，包括只读的 `git status`、`git diff`、`git log`、`git show`、`git rev-parse`，以及分支、暂存、提交、合并、rebase、stash、reset、clean、fetch、pull、push 等操作。
- 不得通过 GUI、API、原生工具、第三方代理或间接调用 Git 的脚本执行上述操作，不自动创建或清理 worktree，不自动开 PR。执行脚本前检查其内容与调用链。
- 实现功能、修复问题、审查代码、发布准备、执行计划或完成任务均不等于授权 Git 操作；询问 Git 用法只需说明。用户明确授权某项操作时，仅执行该项，不扩展权限。
- 本规则覆盖所有技能（包括 Superpowers）的默认 Git 步骤。跳过 worktree、自动提交、基于提交历史生成审查包和分支集成步骤，改用直接读取文件、文本搜索、文件快照与实际测试；不因缺少 Git 授权停工或反复询问，保留用户已有修改。
- 如用户明确要求执行 Git 提交，提交信息遵循标准 Conventional Commits 中文格式（`feat:`、`fix:`、`perf:`、`refactor:`、`docs:`、`test:`、`chore:` 等，不使用 emoji 前缀）。

## Superpowers 中文版

先读 `.agents/skills/using-superpowers/SKILL.md`，再按任务加载对应的项目技能。技能未出现在客户端列表时直接读取对应文件。项目内的技能与本文件规则优先于同名外部流程；用户已明确的决定无需重复询问。

- 设计与规格文档统一保存至 `.agents/docs/superpowers/specs/YYYY-MM-DD-<topic>-design.md`。
- 实现计划文档统一保存至 `.agents/docs/superpowers/plans/YYYY-MM-DD-<feature-name>.md`。

## 中文项目规范

- 代码注释、说明文档和代码审查反馈使用中文。
- 技术术语、框架与 API 原名保留英文原文。

## 项目入口与架构边界

- 项目入口：[README.md](../README.md)、[工具链与脚本](../tools/README.md)、[移动端构建指南](../tools/mobile.md)。
- Workspace 结构：
  - `app/`（`robin-notes-app`）：NSH `0.11` 跨平台应用入口与业务界面，通过 `nsh_components::ui`、`nsh_components::theme`、`nsh_components::core` 构建界面。
  - `crates/core/`（`robin-notes-core`）：可复用业务核心（工作区管理、`.robin/` 元信息、配置同步、索引搜索、历史快照、本地存储）。
  - `crates/utils/`（`robin-notes-utils`）：桌面平台文件系统与 Shell 辅助工具。
  - `platform/ios/` 与 `platform/android/`：由 `nsh-build` 维护的移动端自有工程（模板 3 / native 协议 2）。
- 通用基础 UI、主题封装与平台原生控件统一归属独立组件库 [nsh-components](https://github.com/ploytoy-org/nsh-components)。Robin Notes 业务代码直接调用 `nsh-components` 公开 API，不在 `app/` 内重复包装通用基础组件。除非用户明确要求，不修改外部仓库。
  - 编写或修改界面前，先查阅当前依赖版本对应的组件手册 `<nsh-components-root>/docs/agent-guide.md`；通过 `cargo metadata --format-version 1` 解析 `nsh-components` 包的 `manifest_path` 所在目录即可自动定位（同时兼容本地 `path`、Git checkout 缓存与 crates.io 安装目录，不硬编码 `../nsh-components`）。
- 图标源文件位于 `tools/assets/icons/`（含透明纯鸟矢量 `robin_bird_dark.svg` / `robin_bird_light.svg` 与主图标 `icon.svg` / `icon.png`），变更图标后使用 `app-scripts run icon` 同步五端与默认工作区资源。
- 不手改 `target/`、`.nsh/` 中的生成物，不手改 `platform/*/nsh/` 受管脚本及其清单，不向仓库保存签名密钥或本地 `Local.xcconfig`。

## 测试与验证

- 仅使用临时目录与测试数据验证文件系统、工作区读写与迁移逻辑，禁止对真实用户笔记目录执行破坏性测试。
- 交付前按改动范围运行相关验证：
  - `app-scripts check`
  - `cargo fmt --all -- --check`
  - `cargo clippy --workspace --all-targets -- -D warnings`
  - `cargo test --workspace`
  - 涉及 NSH 入口或依赖变更时运行 `nsh build`
  - 涉及构建或发布脚本变更时运行 `python tools/build/test_build.py` 与 `python tools/build/build.py check`
- 如实区分编译、静态检查、自动化测试与真实平台交互验证，报告未覆盖的范围与影响面。
