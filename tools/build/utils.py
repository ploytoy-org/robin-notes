#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Robin Notes 构建与发布脚本通用工具。"""

from __future__ import annotations

import json
import re
import subprocess
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]
APP_NAME = "robin-notes"
APP_DISPLAY_NAME = "Robin Notes"
MANIFEST_PATH = Path("nsh.json")
GRADLE_PATH = Path("platform/android/app/build.gradle.kts")
XCODE_PATH = Path(f"platform/ios/{APP_NAME}.xcodeproj/project.pbxproj")


def ensure_utf8_stdio() -> None:
    """在 Windows 控制台下统一使用 UTF-8 输出，避免中文日志乱码。"""
    for stream_name in ("stdout", "stderr"):
        stream = getattr(sys, stream_name, None)
        if stream is not None and hasattr(stream, "reconfigure"):
            try:
                stream.reconfigure(encoding="utf-8")
            except Exception:
                pass


def require(condition: object, message: str) -> None:
    if not condition:
        raise ValueError(message)


def parse_semver(version: str) -> tuple[int, int, int]:
    require(
        re.fullmatch(r"(?:0|[1-9][0-9]*)(?:\.(?:0|[1-9][0-9]*)){2}", version),
        f"需要 X.Y.Z 格式的正式版本号，收到 {version!r}",
    )
    numbers = tuple(int(part) for part in version.split("."))
    require(max(numbers) <= 65535, "Windows 版本字段不能超过 65535")
    return numbers  # type: ignore[return-value]


def read_manifest(root: Path = REPO_ROOT) -> dict:
    return json.loads((root / MANIFEST_PATH).read_bytes().decode("utf-8"))


def run_cmd(
    command: list[str],
    *,
    cwd: Path | None = None,
    env: dict[str, str] | None = None,
    capture: bool = False,
) -> subprocess.CompletedProcess[str]:
    result = subprocess.run(
        command,
        cwd=str(cwd or REPO_ROOT),
        env=env,
        text=True,
        encoding="utf-8",
        capture_output=capture,
    )
    if result.returncode != 0:
        detail = ""
        if capture:
            detail = (result.stderr or result.stdout or "").strip()
        suffix = f": {detail}" if detail else f" (exit {result.returncode})"
        raise RuntimeError(f"命令执行失败 {' '.join(command)}{suffix}")
    return result


def git(root: Path, *args: str) -> str:
    result = subprocess.run(
        ["git", *args],
        cwd=str(root),
        text=True,
        encoding="utf-8",
        capture_output=True,
    )
    if result.returncode != 0:
        detail = (result.stderr or result.stdout or "").strip()
        raise ValueError(f"git {args[0]} 失败: {detail}")
    return result.stdout.strip()
