#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""解析标准 Conventional Commits（feat:/fix:/perf: 等）并生成 Release Notes。"""

from __future__ import annotations

import argparse
import os
import re
from pathlib import Path

import utils

# 仅解析标准 Conventional Commits 类型（不再解析 ✨/🐛 等 emoji 前缀）。
COMMIT_HEADER_RE = re.compile(
    r"^(?P<type>[a-z]+)(?:\((?P<scope>[^()\r\n]+)\))?(?P<breaking>!)?:\s+(?P<desc>\S.*)$"
)

NOTE_SECTIONS: tuple[tuple[str, str], ...] = (
    ("feat", "Features"),
    ("fix", "Fixes"),
    ("perf", "Performance"),
    ("refactor", "Refactoring"),
    ("docs", "Documentation"),
    ("revert", "Reverts"),
)

INSTALL_NOTES = (
    "## 安装说明\n\n"
    "- **Android**：不确定架构时请选择 `android-universal.apk`。若使用临时开发签名，覆盖安装遇到签名冲突时请先备份笔记再卸载旧版重装。\n"
    "- **iOS**：公开 IPA 未内嵌开发者描述文件，安装前需自行重签。\n"
    "- **macOS**：当前仅提供 Apple Silicon（arm64）DMG，使用本地签名、未经 Apple 公证。\n"
    "- **Windows**：请完整解压 ZIP 后运行可执行文件。\n"
    "- **Linux**：x64 包基于 GTK 4 运行环境。"
)


def parse_commit_subject(subject: str) -> tuple[str, str | None, bool, str] | None:
    """解析单条提交首行；不符合标准 Conventional Commits 时返回 None。"""
    match = COMMIT_HEADER_RE.fullmatch(subject.strip())
    if not match:
        return None
    commit_type = match.group("type")
    scope = match.group("scope")
    breaking = bool(match.group("breaking"))
    description = " ".join(match.group("desc").split())
    return commit_type, scope, breaking, description


def format_commit_entries(
    messages: list[str],
    *,
    heading: str,
    include_install_notes: bool = True,
) -> str:
    """按类型分组生成 Markdown 发布说明（按新到旧去重）。"""
    allowed = {kind: [] for kind, _ in NOTE_SECTIONS}
    breaking_items: list[str] = []
    seen: set[str] = set()

    for message in messages:
        first_line = message.partition("\n")[0]
        parsed = parse_commit_subject(first_line)
        if parsed is None:
            continue
        commit_type, scope, breaking, description = parsed
        if commit_type not in allowed and not breaking:
            continue

        key = f"{scope or ''}:{description}".lower()
        if key in seen:
            continue
        seen.add(key)

        item = f"- **{scope}**: {description}" if scope else f"- {description}"
        if breaking:
            breaking_items.append(item)
        elif commit_type in allowed:
            allowed[commit_type].append(item)

    sections = [heading]
    if breaking_items:
        sections.append("### Breaking Changes\n\n" + "\n".join(breaking_items))
    for kind, title in NOTE_SECTIONS:
        if allowed[kind]:
            sections.append(f"### {title}\n\n" + "\n".join(allowed[kind]))
    if len(sections) == 1:
        sections.append("本次发布未包含额外列出的变更条目。")
    if include_install_notes:
        sections.append(INSTALL_NOTES)
    return "\n\n".join(sections)


def generate_from_git(root: Path, tag: str, *, include_install_notes: bool = True) -> str:
    utils.require(tag.startswith("v"), f"发布标签应为 vX.Y.Z，收到 {tag!r}")
    current = utils.parse_semver(tag[1:])
    utils.require(
        utils.git(root, "rev-parse", "--is-shallow-repository") == "false",
        "生成发布说明需要完整的 Git 历史和标签（actions/checkout 需配置 fetch-depth: 0）",
    )

    ref = f"refs/tags/{tag}"
    candidates: list[tuple[tuple[int, int, int], str]] = []
    for name in utils.git(root, "tag", "--list", "v*", "--merged", ref).splitlines():
        if not name.startswith("v"):
            continue
        try:
            ver = utils.parse_semver(name[1:])
        except ValueError:
            continue
        if ver < current:
            candidates.append((ver, name))

    if candidates:
        previous = max(candidates)[1]
        revision = f"refs/tags/{previous}..{ref}"
        heading = f"## 更新内容（{previous} → {tag}）"
    else:
        revision = ref
        heading = f"## 更新内容（{tag}）"

    raw_log = utils.git(
        root,
        "log",
        "--no-merges",
        "--topo-order",
        "-z",
        "--format=%B",
        revision,
        "--",
    )
    messages = [msg for msg in raw_log.split("\0") if msg.strip()]
    return format_commit_entries(
        messages,
        heading=heading,
        include_install_notes=include_install_notes,
    )


def extract_from_changelog_file(root: Path, release_title: str) -> str:
    changelog_path = root / "CHANGELOG.md"
    if not changelog_path.is_file():
        return release_title or "Release"

    heading = re.compile(r"^#{1,3}\s+\[?v\d+\.\d+\.\d+(?=[\]\s+-]|$)")
    lines: list[str] = []
    in_section = False
    for line in changelog_path.read_text(encoding="utf-8").splitlines():
        if heading.match(line):
            if in_section:
                break
            in_section = True
        if in_section:
            lines.append(line)
    return "\n".join(lines).strip() or release_title


def main() -> None:
    utils.ensure_utf8_stdio()
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--tag",
        default=os.environ.get("RELEASE_TITLE"),
        help="目标发布标签（例如 v0.1.0），默认读取 RELEASE_TITLE 环境变量",
    )
    parser.add_argument(
        "--repo-root",
        type=Path,
        default=Path(os.environ.get("GITHUB_WORKSPACE", str(utils.REPO_ROOT))),
        help="仓库根目录路径",
    )
    parser.add_argument(
        "--from-file",
        action="store_true",
        help="从 CHANGELOG.md 提取最新版本段落而非读取 Git 提交历史",
    )
    parser.add_argument(
        "--no-install-notes",
        action="store_true",
        help="不附加末尾平台安装说明",
    )
    args = parser.parse_args()

    try:
        if args.from_file:
            print(extract_from_changelog_file(args.repo_root, args.tag or ""))
        else:
            utils.require(bool(args.tag), "请通过 --tag vX.Y.Z 或 RELEASE_TITLE 指定发布标签")
            print(
                generate_from_git(
                    args.repo_root,
                    args.tag,
                    include_install_notes=not args.no_install_notes,
                )
            )
    except (ValueError, OSError) as error:
        parser.exit(1, f"错误：{error}\n")


if __name__ == "__main__":
    main()
