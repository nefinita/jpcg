#!/usr/bin/env python3
"""JPCG GPUI 打包辅助：整理运行数据、生成三平台安装包并校验产物。

仅依赖 Python 3.9+ 标准库。所有外部工具（pkgbuild、productbuild、codesign、makensis）只在
对应平台的实际打包命令里调用；stage-data / workspace-version / verify 的公共
部分在三个平台都可运行。
"""

from __future__ import annotations

import argparse
import gzip
import hashlib
import os
import plistlib
import re
import shlex
import shutil
import subprocess
import sys
import tarfile
import tempfile
import xml.etree.ElementTree as ET
from html import escape
from pathlib import Path
from typing import Dict, List, Optional, Sequence, Set

ROOT = Path(__file__).resolve().parent.parent
PACKAGING_DIR = ROOT / "packaging" / "gpui"

# data/ 不是直接可发布目录：这几类文件只服务开发/证据，不进运行包。
JUNK_NAMES = {".DS_Store", "Thumbs.db", "desktop.ini"}
LEGACY_TOP_LEVEL_DIRS = {"shuxing", "combat", "gear"}
NON_RUNTIME_TOP_LEVEL = {"_template", "skill-shots", "raw-src", "AGENTS.md"}

APP_IDENTIFIER = "com.qinthirteen.jpcg"
APP_NAME = "莫问PVP计算器"
PUBLISHER = (PACKAGING_DIR / "PUBLISHER").read_text(encoding="utf-8").strip()
APP_COPYRIGHT = (PACKAGING_DIR / "COPYRIGHT").read_text(encoding="utf-8").strip()
BUNDLE_EXECUTABLE = "jpcg_mowen"
UPDATER_EXECUTABLE = "jpcg_updater"


class PackagingError(RuntimeError):
    """打包输入/工具/校验失败。"""


def _fail(message: str) -> None:
    raise PackagingError(message)


def _run(command: Sequence[object], *, capture: bool = False) -> subprocess.CompletedProcess:
    args = [str(item) for item in command]
    if not capture:
        print("+ " + shlex.join(args), flush=True)
    return subprocess.run(args, check=True, text=capture, capture_output=capture)


def _sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def _reset_dir(path: Path) -> None:
    if path.is_symlink() or path.is_file():
        path.unlink()
    elif path.exists():
        shutil.rmtree(path)
    path.mkdir(parents=True, exist_ok=True)


def _copy_file(source: Path, destination: Path, mode: Optional[int] = None) -> None:
    destination.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(source, destination)
    if mode is not None:
        destination.chmod(mode)


def _copy_tree(source: Path, destination: Path) -> tuple:
    """复制运行数据树；拒绝符号链接并跳过系统垃圾文件。"""
    files = 0
    total = 0
    destination.mkdir(parents=True, exist_ok=True)
    for entry in sorted(source.iterdir(), key=lambda item: item.name):
        if entry.name in JUNK_NAMES:
            continue
        if entry.is_symlink():
            _fail("数据目录不允许符号链接：" + str(entry))
        if entry.is_dir():
            sub_files, sub_total = _copy_tree(entry, destination / entry.name)
            files += sub_files
            total += sub_total
        elif entry.is_file():
            _copy_file(entry, destination / entry.name)
            files += 1
            total += entry.stat().st_size
        else:
            _fail("不支持的数据文件类型：" + str(entry))
    return files, total


def workspace_version() -> str:
    text = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    section = re.search(r"(?ms)^\[workspace\.package\]\s*\n(.*?)(?=^\[|\Z)", text)
    if not section:
        _fail("Cargo.toml 缺少 [workspace.package] 段")
    match = re.search(r'(?m)^version\s*=\s*"([^"]+)"', section.group(1))
    if not match:
        _fail("Cargo.toml [workspace.package] 缺少 version")
    return _safe_version(match.group(1))


def _safe_version(version: str) -> str:
    if not re.fullmatch(r"[0-9A-Za-z][0-9A-Za-z.+_-]*", version):
        _fail("版本号不能用于文件名：" + repr(version))
    return version


def host_arch() -> str:
    import platform

    machine = platform.machine().lower()
    return {"amd64": "x86_64", "x64": "x86_64", "arm64": "aarch64"}.get(machine, machine or "unknown")


def _resolved_version(value: Optional[str]) -> str:
    return _safe_version(value) if value else workspace_version()


def _resolved_arch(value: Optional[str]) -> str:
    arch = value or host_arch()
    if not re.fullmatch(r"[0-9A-Za-z_-]+", arch):
        _fail("非法架构名：" + repr(arch))
    return arch


def _require_file(path: Path, label: str) -> Path:
    if not path.is_file():
        _fail(f"{label} 不存在：{path}")
    return path


def _require_binaries(bin_dir: Path, names: Sequence[str]) -> None:
    for name in names:
        path = _require_file(bin_dir / name, "构建产物")
        if path.stat().st_size == 0:
            _fail("构建产物为空：" + str(path))


def _print_artifact(path: Path) -> None:
    size = path.stat().st_size / (1024 * 1024)
    print(f"==> {path} ({size:.2f} MiB, sha256 {_sha256(path)})", flush=True)


# ---------------------------------------------------------------------------
# 运行数据 staging
# ---------------------------------------------------------------------------


def stage_data(source: Path, output: Path) -> None:
    source = source.resolve()
    output = output.resolve()
    if not source.is_dir():
        _fail("data 源目录不存在：" + str(source))
    values = source / "values"
    if not (values / "index.toml").is_file():
        _fail("data 缺少 values/index.toml；拒绝生成不完整运行包")

    _reset_dir(output)
    files, total = _copy_tree(values, output / "values")
    included: List[str] = ["values"]

    # 新布局：每个含 shuxing.toml 的一级目录才是一个职业。
    for entry in sorted(source.iterdir(), key=lambda item: item.name):
        if entry.name in JUNK_NAMES or entry.name.startswith("."):
            continue
        if entry.name == "values" or entry.name in NON_RUNTIME_TOP_LEVEL:
            continue
        if entry.is_dir() and (entry / "shuxing.toml").is_file():
            sub_files, sub_total = _copy_tree(entry, output / entry.name)
            files += sub_files
            total += sub_total
            included.append(entry.name)
        elif entry.name in LEGACY_TOP_LEVEL_DIRS:
            if entry.is_dir():
                sub_files, sub_total = _copy_tree(entry, output / entry.name)
                files += sub_files
                total += sub_total
                included.append(entry.name)
            elif entry.is_file():
                _copy_file(entry, output / entry.name)
                files += 1
                total += entry.stat().st_size
                included.append(entry.name)
        # 其余顶层文件（AGENTS.md 等）和 _template/skill-shots/raw-src 一律不进入运行包。

    professions = [name for name in included if name not in ("values",) and name not in LEGACY_TOP_LEVEL_DIRS]
    if not professions:
        _fail("data 中没有找到含 shuxing.toml 的职业目录")

    print(f"==> 运行数据已整理：{output}（{files} 个文件，{total} 字节；包含 {', '.join(included)}）")
    skipped = []
    for entry in sorted(source.iterdir(), key=lambda item: item.name):
        if entry.name in NON_RUNTIME_TOP_LEVEL or entry.name.startswith("."):
            skipped.append(entry.name)
    if skipped:
        print("    已排除非运行数据：" + ", ".join(skipped))


# ---------------------------------------------------------------------------
# macOS：莫问PVP计算器.app（Contents/Resources/data）+ pkgbuild 安装包
# ---------------------------------------------------------------------------


def _macos_pkg_version(version: str) -> str:
    """pkgbuild 需要数字分段的版本号；预发布数字作为第四段。

    CFBundleShortVersionString 仍保留完整 semver。
    """
    core = version.split("+", 1)[0].split("-", 1)[0].split(".")
    try:
        numbers = [int(piece) for piece in core[:3]]
    except ValueError:
        _fail("无法把版本号转成 pkgbuild 版本：" + version)
    while len(numbers) < 3:
        numbers.append(0)
    suffix = version.split("-", 1)[1] if "-" in version else ""
    extra = re.findall(r"\d+", suffix)
    fourth = int(extra[-1]) if extra else 0
    return ".".join(str(value) for value in numbers + [fourth])


def _render_info_plist(version: str, destination: Path) -> None:
    template = _require_file(PACKAGING_DIR / "macos" / "Info.plist", "Info.plist 模板")
    data = template.read_text(encoding="utf-8").replace("@JPCG_VERSION@", version).replace("@APP_NAME@", APP_NAME).replace("@APP_COPYRIGHT@", APP_COPYRIGHT)
    plist = plistlib.loads(data.encode("utf-8"))
    if plist.get("CFBundleIdentifier") != APP_IDENTIFIER:
        _fail("Info.plist 模板的 CFBundleIdentifier 与打包标识不一致")
    destination.parent.mkdir(parents=True, exist_ok=True)
    destination.write_text(data, encoding="utf-8")


def package_macos(version: str, arch: str, bin_dir: Path, data_dir: Path, dist_dir: Path,
                   codesign_identity: str, pkg_sign_identity: str) -> Path:
    if sys.platform != "darwin":
        _fail("package-macos 只能在 macOS 上运行")
    _require_binaries(bin_dir, [BUNDLE_EXECUTABLE, UPDATER_EXECUTABLE])
    if not (data_dir / "values" / "index.toml").is_file():
        _fail("缺少 staged 运行数据：" + str(data_dir))

    work = dist_dir / ".stage" / "macos"
    _reset_dir(work)
    root = work / "root"
    app = root / f"{APP_NAME}.app"
    contents = app / "Contents"
    macos = contents / "MacOS"
    resources = contents / "Resources"
    macos.mkdir(parents=True, exist_ok=True)
    (resources / "data").mkdir(parents=True, exist_ok=True)
    _copy_file(bin_dir / BUNDLE_EXECUTABLE, macos / BUNDLE_EXECUTABLE, 0o755)
    _copy_file(bin_dir / UPDATER_EXECUTABLE, macos / UPDATER_EXECUTABLE, 0o755)
    _copy_file(bin_dir / "libjpcg_engine.dylib", macos / "libjpcg_engine.dylib", 0o755)
    _copy_tree(data_dir, resources / "data")
    _copy_file(ROOT / "LICENSE", resources / "LICENSE.txt")
    _copy_file(PACKAGING_DIR / "macos" / "AppIcon.icns", resources / "AppIcon.icns")
    _render_info_plist(version, contents / "Info.plist")
    (contents / "PkgInfo").write_text("APPL????", encoding="ascii")

    if codesign_identity:
        print("==> codesign（identity=" + codesign_identity + "）")
        sign = ["codesign", "--force", "--deep", "--sign", codesign_identity]
        if codesign_identity != "-":
            sign += ["--options", "runtime", "--timestamp"]
        sign.append(str(app))
        _run(sign)
        _run(["codesign", "--verify", "--deep", "--strict", "--verbose=2", str(app)])
    else:
        print("==> 已按 MACOS_CODESIGN_IDENTITY 为空跳过 codesign")

    identifier = APP_IDENTIFIER
    package_version = _macos_pkg_version(version)
    outfile = dist_dir / f"JPCG-{version}-macos-{arch}.pkg"
    tmp = outfile.with_name(outfile.name + ".tmp")
    if tmp.exists():
        tmp.unlink()
    build = [
        "pkgbuild",
        "--root", str(root),
        "--identifier", identifier,
        "--version", package_version,
        "--install-location", "/Applications",
        "--ownership", "recommended",
    ]
    component = work / "application.pkg"
    _run([*build, component])
    # 发布者文字用于安装向导，证书签名仅应用于最终分发包。
    distribution = work / "Distribution.xml"
    _run(["productbuild", "--synthesize", "--package", component, distribution])
    doc = ET.parse(distribution)
    title = ET.Element("title")
    title.text = APP_NAME
    doc.getroot().insert(0, title)
    doc.getroot().insert(1, ET.Element("welcome", file="welcome.html"))
    doc.write(distribution, encoding="utf-8", xml_declaration=True)
    welcome = work / "welcome"
    welcome.mkdir()
    (welcome / "welcome.html").write_text(
        '<html><head><meta charset="utf-8"></head><body style="font-family: -apple-system">'
        f'<h2>{escape(APP_NAME)} {escape(version)}</h2>'
        f'<p>发布者：{escape(PUBLISHER)}</p><p>powered by jpcg</p></body></html>',
        encoding="utf-8",
    )
    product = ["productbuild", "--distribution", distribution, "--resources", welcome,
               "--package-path", work]
    if pkg_sign_identity:
        product += ["--sign", pkg_sign_identity]
    _run([*product, tmp])
    tmp.replace(outfile)
    _print_artifact(outfile)
    return outfile


# ---------------------------------------------------------------------------
# Linux：只做便携目录 tar.gz，不做安装器
# ---------------------------------------------------------------------------


def _tar_add_tree(tar: tarfile.TarFile, source: Path, arcname: str) -> None:
    info = tar.gettarinfo(str(source), arcname)
    info.uid = 0
    info.gid = 0
    info.uname = ""
    info.gname = ""
    info.mtime = 0
    if info.isdir():
        info.mode = 0o755
        tar.addfile(info)
        for child in sorted(source.iterdir(), key=lambda item: item.name):
            _tar_add_tree(tar, child, arcname + "/" + child.name)
        return
    if not info.isfile():
        _fail("Linux 包中不允许非普通文件：" + str(source))
    info.mode = 0o755 if source.name in (BUNDLE_EXECUTABLE, UPDATER_EXECUTABLE) else 0o644
    with source.open("rb") as stream:
        tar.addfile(info, stream)


def package_linux(version: str, arch: str, bin_dir: Path, data_dir: Path, dist_dir: Path) -> Path:
    if not sys.platform.startswith("linux"):
        _fail("package-linux 只能在 Linux 上运行")
    _require_binaries(bin_dir, [BUNDLE_EXECUTABLE, UPDATER_EXECUTABLE])
    if not (data_dir / "values" / "index.toml").is_file():
        _fail("缺少 staged 运行数据：" + str(data_dir))

    work = dist_dir / ".stage" / "linux"
    _reset_dir(work)
    bundle = work / "JPCG"
    bundle.mkdir(parents=True)
    _copy_file(bin_dir / BUNDLE_EXECUTABLE, bundle / BUNDLE_EXECUTABLE, 0o755)
    _copy_file(bin_dir / UPDATER_EXECUTABLE, bundle / UPDATER_EXECUTABLE, 0o755)
    _copy_file(bin_dir / "libjpcg_engine.so", bundle / "libjpcg_engine.so", 0o755)
    _copy_tree(data_dir, bundle / "data")
    _copy_file(ROOT / "LICENSE", bundle / "LICENSE.txt")
    (bundle / "README.txt").write_text(
        APP_NAME + " · powered by jpcg " + version + " (Linux " + arch + ")\n"
        + APP_COPYRIGHT + "\n"
        "解压并保持 JPCG/ 目录结构，运行 JPCG/jpcg_mowen；data/ 与 jpcg_updater 是同级的运行资源。\n",
        encoding="utf-8",
    )

    outfile = dist_dir / f"JPCG-{version}-linux-{arch}.tar.gz"
    tmp = outfile.with_name(outfile.name + ".tmp")
    with tmp.open("wb") as raw:
        with gzip.GzipFile(filename="", mode="wb", fileobj=raw, mtime=0) as compressed:
            with tarfile.open(fileobj=compressed, mode="w") as tar:
                _tar_add_tree(tar, bundle, "JPCG")
    tmp.replace(outfile)
    _print_artifact(outfile)
    return outfile


# ---------------------------------------------------------------------------
# Windows：NSIS 安装器（安装到一个文件夹；完成页可选桌面快捷方式）
# ---------------------------------------------------------------------------


def _windows_quad_version(version: str) -> str:
    core = version.split("+", 1)[0].split("-", 1)[0].split(".")
    try:
        numbers = [int(piece) for piece in core[:3]]
    except ValueError:
        _fail("无法把版本号转成 Windows 数字版本：" + version)
    while len(numbers) < 3:
        numbers.append(0)
    suffix = version.split("-", 1)[1] if "-" in version else ""
    extra = re.findall(r"\d+", suffix)
    fourth = int(extra[-1]) if extra else 0
    return ".".join(str(value) for value in numbers + [fourth])


def package_windows(version: str, arch: str, bin_dir: Path, data_dir: Path, dist_dir: Path,
                    makensis: Optional[str]) -> Path:
    _require_binaries(bin_dir, [BUNDLE_EXECUTABLE + ".exe", UPDATER_EXECUTABLE + ".exe", "jpcg_engine.dll"])
    if not (data_dir / "values" / "index.toml").is_file():
        _fail("缺少 staged 运行数据：" + str(data_dir))
    exe = makensis or shutil.which("makensis") or shutil.which("makensis.exe")
    if not exe:
        _fail("找不到 makensis；请安装 NSIS（Windows: choco install nsis）")
    script = _require_file(PACKAGING_DIR / "windows" / "installer.nsi", "NSIS 脚本")
    icon = _require_file(PACKAGING_DIR / "windows" / "icon.ico", "Windows 图标")
    outfile = dist_dir / f"JPCG-{version}-windows-{arch}-setup.exe"
    outfile.parent.mkdir(parents=True, exist_ok=True)
    if outfile.exists():
        outfile.unlink()
    command = [
        exe,
        "-V3",
        "-INPUTCHARSET", "UTF8",
        "-DLICENSE_FILE=" + str(ROOT / "LICENSE"),
        "-DAPP_NAME=" + APP_NAME,
        "-DPUBLISHER=" + PUBLISHER,
        "-DAPP_COPYRIGHT=" + APP_COPYRIGHT,
        "-DVERSION=" + version,
        "-DVERSION_QUAD=" + _windows_quad_version(version),
        "-DARCH=" + arch,
        "-DSOURCE_DIR=" + str(bin_dir.resolve()),
        "-DDATA_DIR=" + str(data_dir.resolve()),
        "-DOUTFILE=" + str(outfile.resolve()),
        "-DICON_FILE=" + str(icon.resolve()),
        str(script.resolve()),
    ]
    print("==> makensis（NSIS MUI2）")
    _run(command)
    data = outfile.read_bytes()[:2]
    if data != b"MZ":
        _fail("makensis 未生成有效的 Windows 安装器：" + str(outfile))
    _print_artifact(outfile)
    return outfile


# ---------------------------------------------------------------------------
# 产物校验
# ---------------------------------------------------------------------------


def _parse_data_manifest(path: Path) -> Dict[str, str]:
    text = path.read_text(encoding="utf-8")
    blocks = text.split("[[files]]")[1:]
    result: Dict[str, str] = {}
    for block in blocks:
        path_match = re.search(r'(?m)^path\s*=\s*"([^"]+)"', block)
        hash_match = re.search(r'(?m)^hash\s*=\s*"([0-9a-fA-F]{64})"', block)
        type_match = re.search(r'(?m)^hash_type\s*=\s*"([^"]+)"', block)
        if not path_match or not hash_match or not type_match or type_match.group(1) != "SHA256":
            _fail("data_manifest.toml 的 files 条目格式不符合预期")
        result[path_match.group(1)] = hash_match.group(1).lower()
    return result


def _verify_data(version: str, dist_dir: Path) -> Set[str]:
    data_dir = dist_dir / "data"
    manifest = _require_file(dist_dir / "data_manifest.toml", "数据清单")
    text = manifest.read_text(encoding="utf-8")
    version_match = re.search(r'(?m)^data_version\s*=\s*"([^"]+)"', text)
    if not version_match or version_match.group(1) != "v" + version:
        _fail("data_manifest.toml 的 data_version 不是 v" + version)
    entries = _parse_data_manifest(manifest)
    actual = {p.relative_to(data_dir).as_posix(): p for p in data_dir.rglob("*") if p.is_file()}
    if set(entries) != set(actual):
        _fail("data_manifest.toml 与 dist/data 的文件集合不一致")
    forbidden = {"AGENTS.md", ".DS_Store", "Thumbs.db", "desktop.ini"}
    for rel, path in actual.items():
        parts = set(rel.split("/"))
        if parts & forbidden or parts & {"_template", "skill-shots", "raw-src"}:
            _fail("运行数据中混入了非运行文件：" + rel)
        if _sha256(path) != entries[rel]:
            _fail("data_manifest.toml 哈希不匹配：" + rel)
    if "values/index.toml" not in entries:
        _fail("dist/data 缺少 values/index.toml")
    if not any(rel.endswith("/shuxing.toml") for rel in entries):
        _fail("dist/data 没有任何职业 shuxing.toml")
    print(f"==> 数据清单校验通过：{len(entries)} 个文件")
    return set(entries)


def _verify_linux(version: str, arch: str, dist_dir: Path, expected: Set[str]) -> Path:
    outfile = _require_file(dist_dir / f"JPCG-{version}-linux-{arch}.tar.gz", "Linux 包")
    with tarfile.open(outfile, "r:gz") as tar:
        members = {member.name: member for member in tar.getmembers()}
    for name in ("JPCG/jpcg_mowen", "JPCG/jpcg_updater", "JPCG/libjpcg_engine.so", "JPCG/data/values/index.toml", "JPCG/LICENSE.txt"):
        if name not in members or not members[name].isfile():
            _fail("Linux 包缺少 " + name)
    for name in ("JPCG/jpcg_mowen", "JPCG/jpcg_updater"):
        if members[name].mode & 0o111 == 0:
            _fail("Linux 包可执行位丢失：" + name)
    for rel in expected:
        if "JPCG/data/" + rel not in members:
            _fail("Linux 包缺少数据：" + rel)
    for name in members:
        if name.startswith("/") or ".." in name.split("/"):
            _fail("Linux 包包含不安全路径：" + name)
    print("==> Linux 包校验通过：" + str(outfile))
    return outfile


def _verify_macos(version: str, arch: str, dist_dir: Path, expected: Set[str]) -> Path:
    outfile = _require_file(dist_dir / f"JPCG-{version}-macos-{arch}.pkg", "macOS 包")
    with tempfile.TemporaryDirectory(prefix="jpcg-pkg-verify-") as temp:
        # pkgutil --expand-full 要求目标路径不存在，不能直接给出已存在的临时目录。
        tmpdir = Path(temp) / "expanded"
        result = subprocess.run(
            ["pkgutil", "--expand-full", str(outfile), str(tmpdir)],
            text=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
        )
        if result.returncode != 0:
            _fail("pkgutil --expand-full 失败：" + result.stderr.strip())
        welcome = tmpdir / "Resources" / "welcome.html"
        if not welcome.is_file() or PUBLISHER not in welcome.read_text(encoding="utf-8"):
            _fail("macOS 安装欢迎页缺少发布者")
        apps = [path for path in tmpdir.rglob(f"{APP_NAME}.app") if path.is_dir()]
        if len(apps) != 1:
            _fail("pkg 中没有找到唯一的 莫问PVP计算器.app")
        app = apps[0]
        contents = app / "Contents"
        for rel in ("MacOS/jpcg_mowen", "MacOS/jpcg_updater", "MacOS/libjpcg_engine.dylib", "Resources/data/values/index.toml"):
            if not (contents / rel).is_file():
                _fail("莫问PVP计算器.app 缺少 " + rel)
        for rel in expected:
            if not (contents / "Resources" / "data" / rel).is_file():
                _fail("莫问PVP计算器.app 缺少数据：" + rel)
        if (contents / "Resources" / "LICENSE.txt").read_bytes() != (ROOT / "LICENSE").read_bytes():
            _fail("macOS 包缺少正确的 GPL 许可文本")
        if not (contents / "Resources" / "AppIcon.icns").is_file():
            _fail("莫问PVP计算器.app 缺少 AppIcon.icns")
        plist = plistlib.loads((contents / "Info.plist").read_bytes())
        if plist.get("CFBundleIdentifier") != APP_IDENTIFIER:
            _fail("Info.plist 的 CFBundleIdentifier 不正确")
        if any(plist.get(key) != APP_NAME for key in ("CFBundleName", "CFBundleDisplayName")):
            _fail("macOS 应用名称与打包名称不一致")
        if plist.get("NSHumanReadableCopyright") != APP_COPYRIGHT:
            _fail("macOS 前端版权署名不正确")
        if plist.get("CFBundleShortVersionString") != version:
            _fail("Info.plist 的 CFBundleShortVersionString 不正确")
        if plist.get("CFBundleExecutable") != BUNDLE_EXECUTABLE:
            _fail("Info.plist 的 CFBundleExecutable 不正确")
        package_infos = list(tmpdir.rglob("PackageInfo"))
        if not package_infos or not any(
            'install-location="/Applications"' in path.read_text(encoding="utf-8")
            for path in package_infos
        ):
            _fail("pkg 的 install-location 不是 /Applications")
    print("==> macOS 包校验通过：" + str(outfile))
    return outfile


def _verify_windows(version: str, arch: str, dist_dir: Path) -> Path:
    outfile = _require_file(dist_dir / f"JPCG-{version}-windows-{arch}-setup.exe", "Windows 安装器")
    if outfile.read_bytes()[:2] != b"MZ":
        _fail("Windows 安装器不是 PE 文件：" + str(outfile))
    print("==> Windows 安装器基础校验通过（MZ）：" + str(outfile))
    return outfile


def verify(platform: str, version: str, arch: str, dist_dir: Path) -> None:
    expected = _verify_data(version, dist_dir)
    if platform == "macos":
        _verify_macos(version, arch, dist_dir, expected)
    elif platform == "linux":
        _verify_linux(version, arch, dist_dir, expected)
    elif platform == "windows":
        _verify_windows(version, arch, dist_dir)
    else:
        _fail("未知平台（应为 macos/linux/windows）：" + platform)


# ---------------------------------------------------------------------------
# CLI
# ---------------------------------------------------------------------------


def _add_identity(parser: argparse.ArgumentParser) -> None:
    parser.add_argument("--version", default=None, help="默认读取 Cargo.toml workspace version")
    parser.add_argument("--arch", default=None, help="默认取 platform.machine()")


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)

    commands.add_parser("workspace-version", help="打印根 Cargo.toml workspace 版本")

    stage = commands.add_parser("stage-data", help="只复制运行 data 到输出目录")
    stage.add_argument("--source", default=str(ROOT / "examples" / "jpcg_mowen" / "data"))
    stage.add_argument("--output", default=str(ROOT / "dist" / "data"))

    macos = commands.add_parser("package-macos", help="构建 macOS 莫问PVP计算器.app + pkg")
    _add_identity(macos)
    macos.add_argument("--bin-dir", default=str(ROOT / "target" / "release"))
    macos.add_argument("--data-dir", default=str(ROOT / "dist" / "data"))
    macos.add_argument("--dist-dir", default=str(ROOT / "dist"))
    macos.add_argument("--codesign-identity", default=os.environ.get("MACOS_CODESIGN_IDENTITY", "-"))
    macos.add_argument("--pkg-sign-identity", default=os.environ.get("MACOS_PKG_SIGN_IDENTITY", ""))

    linux = commands.add_parser("package-linux", help="构建 Linux 便携 tar.gz（不是安装器）")
    _add_identity(linux)
    linux.add_argument("--bin-dir", default=str(ROOT / "target" / "release"))
    linux.add_argument("--data-dir", default=str(ROOT / "dist" / "data"))
    linux.add_argument("--dist-dir", default=str(ROOT / "dist"))

    windows = commands.add_parser("package-windows", help="用 NSIS 构建 Windows 安装器")
    _add_identity(windows)
    windows.add_argument("--bin-dir", default=str(ROOT / "target" / "release"))
    windows.add_argument("--data-dir", default=str(ROOT / "dist" / "data"))
    windows.add_argument("--dist-dir", default=str(ROOT / "dist"))
    windows.add_argument("--makensis", default=None)

    checker = commands.add_parser("verify", help="校验已生成的平台包和数据清单")
    checker.add_argument("--platform", required=True, choices=["macos", "linux", "windows"])
    _add_identity(checker)
    checker.add_argument("--dist-dir", default=str(ROOT / "dist"))

    cleaner = commands.add_parser("clean", help="删除 dist/（不清理 target/）")
    cleaner.add_argument("--dist-dir", default=str(ROOT / "dist"))
    return parser


def main(argv: Optional[Sequence[str]] = None) -> int:
    # Windows CI 重定向到管道时默认使用系统代码页，中文打包日志需显式使用 UTF-8。
    for stream in (sys.stdout, sys.stderr):
        if not stream.isatty():
            stream.reconfigure(encoding="utf-8")
    args = build_parser().parse_args(argv)
    try:
        if args.command == "workspace-version":
            print(workspace_version())
        elif args.command == "stage-data":
            stage_data(Path(args.source), Path(args.output))
        elif args.command == "package-macos":
            package_macos(
                _resolved_version(args.version), _resolved_arch(args.arch),
                Path(args.bin_dir), Path(args.data_dir), Path(args.dist_dir),
                args.codesign_identity, args.pkg_sign_identity,
            )
        elif args.command == "package-linux":
            package_linux(
                _resolved_version(args.version), _resolved_arch(args.arch),
                Path(args.bin_dir), Path(args.data_dir), Path(args.dist_dir),
            )
        elif args.command == "package-windows":
            package_windows(
                _resolved_version(args.version), _resolved_arch(args.arch),
                Path(args.bin_dir), Path(args.data_dir), Path(args.dist_dir), args.makensis,
            )
        elif args.command == "verify":
            verify(
                args.platform, _resolved_version(args.version), _resolved_arch(args.arch),
                Path(args.dist_dir),
            )
        elif args.command == "clean":
            target = Path(args.dist_dir).resolve()
            if target == ROOT or target == target.parent:
                _fail("拒绝删除工作区或根目录：" + str(target))
            if target.exists():
                shutil.rmtree(target)
            print("已删除 " + str(target))
        else:  # argparse 已拦截；防御式兜底。
            _fail("未知命令：" + str(args.command))
    except PackagingError as error:
        print("打包失败：" + str(error), file=sys.stderr)
        return 1
    except subprocess.CalledProcessError as error:
        print("外部命令失败（exit {}）：{}".format(error.returncode, error.cmd), file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
