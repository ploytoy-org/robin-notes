#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Robin Notes 跨平台构建、版本校验与发布产物打包脚本（基于 NSH 0.11.1 + nsh-build）。"""

from __future__ import annotations

import argparse
import base64
import hashlib
import os
import plistlib
import re
import shutil
import tarfile
import tempfile
import zipfile
from pathlib import Path

import utils

ABIS: tuple[str, ...] = ("arm64-v8a", "armeabi-v7a", "x86_64")
RELEASE_ASSETS: set[str] = {
    "android-universal.apk",
    *(f"android-{abi}.apk" for abi in ABIS),
    "ios-unsigned.ipa",
    "macos-arm64.dmg",
    "linux-x64.tar.gz",
    "windows-x64.zip",
    "windows-arm64.zip",
}


def check_versions(root: Path, tag: str | None = None) -> tuple[str, int]:
    """核对 nsh.json、Cargo.toml、Cargo.lock、Android Gradle 与 iOS Xcode 版本号一致。"""
    manifest = utils.read_manifest(root)
    version = manifest["version"]
    build = manifest["build"]
    utils.parse_semver(version)
    utils.require(type(build) is int and 1 <= build <= 65535, f"无效的构建号: {build!r}")

    if tag is not None:
        utils.require(tag == f"v{version}", f"标签 {tag} 与 nsh.json 版本 v{version} 不符")

    def verify_field(rel_path: Path, pattern: str, expected: str, count: int = 1) -> None:
        text = (root / rel_path).read_bytes().decode("utf-8")
        matches = list(re.finditer(pattern, text, re.M))
        utils.require(
            len(matches) == count and all(m.group(1) == expected for m in matches),
            f"{rel_path} 中版本或构建号与 nsh.json 不一致（预期 {expected}，匹配 {len(matches)}/{count}）",
        )

    verify_field(Path("Cargo.toml"), r'^\[workspace\.package\]\r?\nversion = "([^"]+)"', version)
    for pkg in ("robin-notes-app", "robin-notes-core", "robin-notes-utils"):
        verify_field(
            Path("Cargo.lock"),
            rf'^\[\[package\]\]\r?\nname = "{pkg}"\r?\nversion = "([^"]+)"',
            version,
        )
    verify_field(utils.GRADLE_PATH, r'^ +versionName = "([^"]+)"', version)
    verify_field(utils.GRADLE_PATH, r'^ +versionCode = (\d+)\r?$', str(build))
    verify_field(utils.XCODE_PATH, r'^\s*MARKETING_VERSION = ([^;]+);', version, count=2)
    verify_field(utils.XCODE_PATH, r'^\s*CURRENT_PROJECT_VERSION = ([^;]+);', str(build), count=2)
    return version, build


def package_desktop(root: Path, platform: str, out_dir: Path) -> None:
    """使用官方 NSH CLI 打包 Windows / Linux 桌面安装包。"""
    out_dir.mkdir(parents=True, exist_ok=True)
    env = os.environ.copy()
    env.setdefault("RUST_MIN_STACK", "268435456")

    if platform.startswith("windows"):
        target = "windows"
        ext = "zip"
        default_llvm = Path(r"C:\Program Files\LLVM\bin")
        if "LIBCLANG_PATH" not in env and default_llvm.is_dir():
            env["LIBCLANG_PATH"] = str(default_llvm)
    elif platform.startswith("linux"):
        target = "linux"
        ext = "tar.gz"
    else:
        raise ValueError(f"不支持的桌面平台: {platform}")

    desktop_out = root / "dist" / "desktop"
    utils.run_cmd(
        ["nsh", "package", "--target", target, "--out", str(desktop_out)],
        cwd=root,
        env=env,
    )

    src = desktop_out / f"{utils.APP_NAME}.{ext}"
    utils.require(src.is_file(), f"未找到桌面打包产物: {src}")
    dst = out_dir / f"{platform}.{ext}"
    shutil.copy2(src, dst)
    print(f"已导出桌面产物: {dst}")


def package_apple(root: Path, out_dir: Path) -> None:
    """在同一台 Apple Silicon 主机上顺序打包 macOS arm64 DMG 与 iOS 无签名 IPA。"""
    out_dir.mkdir(parents=True, exist_ok=True)
    app = utils.APP_NAME
    icon = root / "tools/assets/icons/icon_mac.png"

    with tempfile.TemporaryDirectory(prefix="robin-apple-") as tmp:
        work = Path(tmp)
        mac_out = work / "mac"

        # 1. macOS arm64 (.app -> .dmg)
        cmd = [
            "nsh",
            "package",
            "--target",
            "macos",
            "--arch",
            "arm64",
            "--sign",
            "-",
            "--out",
            str(mac_out),
        ]
        if icon.is_file():
            cmd.extend(["--icon", str(icon)])
        utils.run_cmd(cmd, cwd=root)

        bundle = mac_out / f"{app}.app"
        utils.require(bundle.is_dir(), f"未找到 macOS 应用包: {bundle}")
        info = plistlib.loads((bundle / "Contents" / "Info.plist").read_bytes())
        executable = info["CFBundleExecutable"]
        utils.run_cmd(["lipo", str(bundle / "Contents" / "MacOS" / executable), "-verify_arch", "arm64"])
        utils.run_cmd(["codesign", "--verify", "--deep", "--strict", str(bundle)])

        dmg_stage = work / "dmg"
        dmg_stage.mkdir()
        shutil.move(str(bundle), str(dmg_stage / bundle.name))
        os.symlink("/Applications", dmg_stage / "Applications")

        dmg_path = out_dir / "macos-arm64.dmg"
        utils.run_cmd(
            [
                "hdiutil",
                "create",
                "-volname",
                utils.APP_DISPLAY_NAME,
                "-srcfolder",
                str(dmg_stage),
                "-format",
                "UDZO",
                "-ov",
                str(dmg_path),
            ]
        )
        utils.run_cmd(["hdiutil", "verify", str(dmg_path)])
        print(f"已导出 macOS 产物: {dmg_path}")

        # 2. iOS unsigned IPA（公开包不内嵌设备描述文件，由用户自行重签）
        archive_path = work / "App.xcarchive"
        utils.run_cmd(
            [
                "xcodebuild",
                "-quiet",
                "-project",
                f"platform/ios/{app}.xcodeproj",
                "-scheme",
                app,
                "-configuration",
                "Release",
                "-destination",
                "generic/platform=iOS",
                "-derivedDataPath",
                str(root / "target/mobile/ios"),
                "-disableAutomaticPackageResolution",
                "-archivePath",
                str(archive_path),
                "CODE_SIGNING_ALLOWED=NO",
                "CODE_SIGNING_REQUIRED=NO",
                "archive",
            ],
            cwd=root,
        )

        payload_dir = work / "Payload"
        payload_dir.mkdir()
        ios_app = archive_path / "Products" / "Applications" / f"{app}.app"
        utils.require(ios_app.is_dir(), f"未找到 iOS 归档应用: {ios_app}")
        shutil.move(str(ios_app), str(payload_dir / ios_app.name))

        ios_info = plistlib.loads((payload_dir / f"{app}.app" / "Info.plist").read_bytes())
        ios_exe = ios_info["CFBundleExecutable"]
        utils.run_cmd(["lipo", str(payload_dir / f"{app}.app" / ios_exe), "-verify_arch", "arm64"])

        ipa_path = out_dir / "ios-unsigned.ipa"
        utils.run_cmd(
            ["ditto", "-c", "-k", "--norsrc", "--keepParent", "Payload", str(ipa_path)],
            cwd=work,
        )
        print(f"已导出 iOS 产物: {ipa_path}")


def package_android(root: Path, out_dir: Path) -> None:
    """使用 nsh-build 打包 Android 通用 APK 与三个分架构 APK 并执行 apksigner 校验。"""
    out_dir.mkdir(parents=True, exist_ok=True)
    env = os.environ.copy()
    event_name = env.get("GITHUB_EVENT_NAME", "")

    signing_keys = (
        "NSH_ANDROID_KEYSTORE_BASE64",
        "NSH_ANDROID_STORE_PASSWORD",
        "NSH_ANDROID_KEY_ALIAS",
        "NSH_ANDROID_KEY_PASSWORD",
    )
    has_any = any(env.get(k) for k in signing_keys)
    has_all = all(env.get(k) for k in signing_keys)

    mode = "local"
    temp_keystore: Path | None = None
    try:
        if event_name == "push" and has_any:
            utils.require(
                has_all,
                "Android 固定签名配置不完整，请配齐四项 Secrets 或全部留空以使用临时开发签名。",
            )
            mode = "distribution"
            env["NSH_REQUIRE_DISTRIBUTION"] = "1"
            fd, temp_path = tempfile.mkstemp(
                prefix="robin-android-",
                suffix=".jks",
                dir=env.get("RUNNER_TEMP") or None,
            )
            os.close(fd)
            temp_keystore = Path(temp_path)
            temp_keystore.write_bytes(base64.b64decode(env["NSH_ANDROID_KEYSTORE_BASE64"]))
            env["NSH_ANDROID_KEYSTORE"] = str(temp_keystore)
            env.pop("NSH_ANDROID_KEYSTORE_BASE64", None)
        else:
            print("Android 使用当前构建机的开发签名，跨次安装可能需要卸载旧版。")

        utils.run_cmd(["nsh-build", "package", "android"], cwd=root, env=env)

        dist_dir = root / "dist" / "android" / mode
        copies = [
            (dist_dir / "app-release.apk", out_dir / "android-universal.apk"),
            *(
                (dist_dir / f"app-{abi}-release.apk", out_dir / f"android-{abi}.apk")
                for abi in ABIS
            ),
        ]
        for src, dst in copies:
            utils.require(src.is_file(), f"未找到 Android 产物: {src}")
            shutil.copy2(src, dst)

        android_home = env.get("ANDROID_HOME") or env.get("ANDROID_SDK_ROOT")
        if android_home:
            apksigner = Path(android_home) / "build-tools" / "36.0.0" / "apksigner"
            if os.name == "nt":
                apksigner = apksigner.with_suffix(".bat")
            if apksigner.is_file():
                for _, dst in copies:
                    utils.run_cmd([str(apksigner), "verify", str(dst)])
        print(f"已导出 Android 产物至: {out_dir}")
    finally:
        if temp_keystore is not None and temp_keystore.exists():
            temp_keystore.unlink()


def package_web(root: Path, out_dir: Path) -> None:
    """使用 nsh-build 打包 Web 静态产物。"""
    out_dir.mkdir(parents=True, exist_ok=True)
    utils.run_cmd(["nsh-build", "package", "web", "--", "--out", str(out_dir)], cwd=root)
    print(f"已导出 Web 产物至: {out_dir}")


def check_asset(name: str, path: Path, version: str, build: int) -> None:
    """按平台校验每个安装包的内部结构、架构与版本号。"""
    utils.require(
        path.is_file() and not path.is_symlink() and path.stat().st_size > 0,
        f"无效产物: {name}",
    )
    app = utils.APP_NAME

    if name.endswith(".apk"):
        with zipfile.ZipFile(path) as apk:
            abis = {
                entry.split("/")[1]
                for entry in apk.namelist()
                if entry.startswith("lib/") and entry.endswith("/libnsh.so")
            }
            expected = set(ABIS) if "universal" in name else {name[len("android-") : -len(".apk")]}
            utils.require(abis == expected, f"{name} 的 ABI 异常: {sorted(abis)} != {sorted(expected)}")
    elif name.endswith(".ipa"):
        with zipfile.ZipFile(path) as ipa:
            base = f"Payload/{app}.app/"
            info = plistlib.loads(ipa.read(base + "Info.plist"))
            utils.require(
                info["CFBundleShortVersionString"] == version
                and info["CFBundleVersion"] == str(build)
                and ipa.getinfo(base + info["CFBundleExecutable"]).file_size > 0,
                "IPA 版本或可执行文件异常",
            )
            utils.require(
                not any(entry.endswith(".mobileprovision") for entry in ipa.namelist()),
                "公开 IPA 不能携带设备描述文件",
            )
    elif name.endswith(".zip"):
        with zipfile.ZipFile(path) as archive, archive.open(f"{app}/{app}.exe") as exe:
            head = exe.read(64)
            exe.seek(int.from_bytes(head[60:64], "little"))
            machine = b"\x64\x86" if "x64" in name else b"\x64\xaa"
            utils.require(
                head[:2] == b"MZ" and exe.read(6) == b"PE\0\0" + machine,
                f"{name} 的 Windows 架构不符",
            )
    elif name.endswith(".tar.gz"):
        with tarfile.open(path, "r:gz") as archive:
            binary = archive.getmember(f"{app}/{app.replace('-', '')}")
            extracted = archive.extractfile(binary)
            utils.require(extracted is not None, "Linux 包缺少可执行文件")
            head = extracted.read(20)
            utils.require(
                bool(binary.mode & 0o111) and head[:5] == b"\x7fELF\x02" and head[18:] == b">\0",
                "Linux 包应含 x86_64 可执行文件",
            )


def finalize_artifacts(directory: Path, version: str, build: int) -> None:
    """校验九个平台安装包、统一加版本前缀并生成 SHA256SUMS。"""
    files = {p.name: p for p in directory.iterdir() if p.name != "SHA256SUMS"}
    utils.require(
        set(files) == RELEASE_ASSETS,
        f"产物清单差异: {sorted(set(files) ^ RELEASE_ASSETS)}",
    )
    lines: list[str] = []
    for name in sorted(files):
        path = files[name]
        check_asset(name, path, version, build)
        dest_name = f"{utils.APP_NAME}-v{version}-{name}"
        with path.open("rb") as stream:
            digest = hashlib.file_digest(stream, "sha256").hexdigest()
        lines.append(f"{digest}  {dest_name}\n")

    for name, path in files.items():
        path.rename(path.with_name(f"{utils.APP_NAME}-v{version}-{name}"))
    (directory / "SHA256SUMS").write_bytes("".join(lines).encode("utf-8"))
    print(f"已完成 {len(files)} 个安装包校验并生成 {directory / 'SHA256SUMS'}")


def main() -> None:
    utils.ensure_utf8_stdio()
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--repo-root",
        type=Path,
        default=Path(os.environ.get("GITHUB_WORKSPACE", str(utils.REPO_ROOT))),
        help="仓库根目录",
    )
    sub = parser.add_subparsers(dest="command", required=True)

    p_check = sub.add_parser("check", help="核对各端版本与构建号一致性")
    p_check.add_argument("--tag", default=None, help="额外核对目标标签 vX.Y.Z")

    p_pkg = sub.add_parser("package", help="打包指定平台安装包")
    p_pkg.add_argument(
        "--platform",
        required=True,
        choices=["windows-x64", "windows-arm64", "linux-x64", "apple", "android", "web"],
    )
    p_pkg.add_argument("--out", type=Path, default=Path("artifacts"), help="输出目录")

    p_fin = sub.add_parser("finalize", help="校验所有平台产物并生成 SHA256SUMS")
    p_fin.add_argument("--dir", type=Path, required=True, help="汇总产物目录")
    p_fin.add_argument("--tag", default=None, help="核对发布标签 vX.Y.Z")

    args = parser.parse_args()
    root: Path = args.repo_root.resolve()

    try:
        if args.command == "check":
            version, build = check_versions(root, tag=args.tag)
            print(f"{utils.APP_DISPLAY_NAME} v{version} · build {build}")
        elif args.command == "package":
            out_dir = args.out if args.out.is_absolute() else (root / args.out)
            if args.platform in ("windows-x64", "windows-arm64", "linux-x64"):
                package_desktop(root, args.platform, out_dir)
            elif args.platform == "apple":
                package_apple(root, out_dir)
            elif args.platform == "android":
                package_android(root, out_dir)
            elif args.platform == "web":
                package_web(root, out_dir)
        elif args.command == "finalize":
            version, build = check_versions(root, tag=args.tag)
            target_dir = args.dir if args.dir.is_absolute() else (root / args.dir)
            finalize_artifacts(target_dir, version, build)
    except (ValueError, RuntimeError, OSError) as error:
        parser.exit(1, f"错误：{error}\n")


if __name__ == "__main__":
    main()
