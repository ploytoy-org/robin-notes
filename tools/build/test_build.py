#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""验证 tools/build/changelog.py 与 tools/build/build.py 的核心逻辑。"""

from __future__ import annotations

import unittest
from pathlib import Path

import build
import changelog
import utils


class ChangelogTest(unittest.TestCase):
    def test_parses_standard_conventional_commits_and_ignores_emojis(self) -> None:
        messages = [
            "feat(editor): 支持 Markdown 实时预览\n\n详细正文忽略",
            "fix(ios): 修复旋转屏幕时的背景闪烁",
            "perf: 优化大工作区索引扫描速度",
            "feat!: 工作区元信息目录迁移至 .robin",
            "✨ 旧版 emoji 提交应被忽略",
            "🐛 旧版 emoji 修复应被忽略",
            "chore: 更新依赖",
            "Merge branch 'main'",
            "fix(ios): 修复旋转屏幕时的背景闪烁",  # 重复条目应去重
        ]
        notes = changelog.format_commit_entries(
            messages,
            heading="## 更新内容（v0.1.0）",
            include_install_notes=False,
        )
        self.assertIn("### Breaking Changes\n\n- 工作区元信息目录迁移至 .robin", notes)
        self.assertIn("### Features\n\n- **editor**: 支持 Markdown 实时预览", notes)
        self.assertIn("### Fixes\n\n- **ios**: 修复旋转屏幕时的背景闪烁", notes)
        self.assertIn("### Performance\n\n- 优化大工作区索引扫描速度", notes)
        self.assertNotIn("旧版 emoji", notes)
        self.assertNotIn("更新依赖", notes)
        self.assertEqual(notes.count("修复旋转屏幕时的背景闪烁"), 1)

    def test_empty_commits_fallback(self) -> None:
        notes = changelog.format_commit_entries(
            ["chore: bump deps", "ci: tweak cache"],
            heading="## 更新内容（v0.1.0）",
            include_install_notes=False,
        )
        self.assertIn("本次发布未包含额外列出的变更条目。", notes)


class BuildVersionCheckTest(unittest.TestCase):
    def test_workspace_versions_match_manifest(self) -> None:
        root = Path(utils.REPO_ROOT)
        version, build_num = build.check_versions(root)
        self.assertEqual(version, "0.1.0")
        self.assertEqual(build_num, 1)


if __name__ == "__main__":
    unittest.main()
