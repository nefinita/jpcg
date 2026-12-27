"""Tauri 发布前整理运行数据，核对三平台通道目录与清单。"""

import argparse
import hashlib
from pathlib import Path
import shutil
import sys
import tomllib


def read(path):
    return tomllib.loads(path.read_text(encoding="utf-8"))


def require(ok, message):
    if not ok:
        raise ValueError(message)


def runtime_files(root):
    paths = set((root / "values").glob("*.toml"))
    require(root / "values/index.toml" in paths, "缺少值集清单")
    for skill in root.glob("*/shuxing.toml"):
        folder = skill.parent
        if folder.name.startswith(("_", ".")) or folder.name in {"raw-src", "skill-shots"}:
            continue
        paths.add(skill)
        combat = folder / "combat.toml"
        if combat.is_file():
            paths.add(combat)
        paths.update((folder / "gear").glob("*.toml"))
    require(any(p.name == "shuxing.toml" for p in paths), "没有可发布的心法")
    return {p.relative_to(root).as_posix() for p in paths}


def stage_data(source, dest):
    dest.mkdir(parents=True, exist_ok=False)
    for name in sorted(runtime_files(source)):
        (dest / name).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(source / name, dest / name)


# 平台附件直接提供给用户下载，不属于 deploy-gen 的通道目录。
PLATFORMS = {
    "windows-x86_64": ("", ".dll", ".exe", "-setup.exe"),
    "linux-x86_64": ("lib", ".so", "", ".tar.gz"),
    "macos-aarch64": ("lib", ".dylib", "", ".zip"),
}


def check_platform(folder, platform):
    prefix, ext, exe, package = PLATFORMS[platform]
    expected = {f"jpcg-app-{platform}{exe}", f"jpcg_updater-{platform}{exe}",
                f"JPCG-{platform}{package}"}
    expected.update(f"{prefix}jpcg_{name}{ext}" for name in ("core", "combo", "gear", "update", "const"))
    actual = {path.name for path in folder.iterdir()}
    require(actual == expected, f"{platform} 附件不匹配，缺少 {sorted(expected - actual)}，多出 {sorted(actual - expected)}")
    for path in folder.iterdir():
        require(path.is_file() and path.stat().st_size > 0, f"{path} 不是有效文件")
    print(f"{platform} 附件验证通过，共 {len(expected)} 个文件")


def verify_files(root, entries, key, expected):
    names = [entry[key] for entry in entries]
    require(len(names) == len(expected) and set(names) == expected, f"{root} 清单文件集合错误")
    for entry in entries:
        path = root / entry[key]
        with path.open("rb") as stream:
            digest = hashlib.file_digest(stream, "sha256").hexdigest()
        require(path.stat().st_size > 0 and entry["hash_type"] == "SHA256"
                and entry["hash"] == digest, f"{path} 大小或哈希错误")


def verify(stage, channel, tag, source):
    beta = channel == "beta"
    root = stage / ("JPCG_beta" if beta else "JPCG")
    base = root if beta else root / tag
    update = read(root / "update.toml")
    app = read(base / "manifest.toml")
    modules = read(base / "modules/modules_manifest.toml")
    data = read(base / "data/data_manifest.toml")
    require(update["version"] == app["version"] == modules["modules_version"]
            == update["data_version"] == data["data_version"] == tag, "通道版本不一致")
    platforms = {("linux", "x86_64"), ("macos", "aarch64"), ("windows", "x86_64")}
    binaries = {(os, arch): f"jpcg-app-{os}-{arch}" + (".exe" if os == "windows" else "")
                for os, arch in platforms}
    require({(e["os"], e["arch"]): e["path"] for e in app["binaries"]} == binaries,
            "主程序平台与文件不匹配")
    verify_files(base, app["binaries"], "path", set(binaries.values()))
    libs = {prefix + "jpcg_" + name + suffix for name in ("core", "combo", "gear", "update", "const")
            for prefix, suffix in (("lib", ".so"), ("lib", ".dylib"), ("", ".dll"))}
    verify_files(base / "modules", modules["files"], "name", libs)
    const = read(Path(__file__).resolve().parents[1] / "crates/jpcg_const/Cargo.toml")["package"]["version"]
    for entry in modules["files"]:
        version = const if "jpcg_const." in entry["name"] else tag.removeprefix("v")
        require(entry["version"] == version and entry["size"] ==
                (base / "modules" / entry["name"]).stat().st_size, f"模块版本或大小错误 {entry['name']}")
    expected = runtime_files(source)
    verify_files(base / "data", data["files"], "path", expected)
    actual = {p.relative_to(base / "data").as_posix() for p in (base / "data").rglob("*") if p.is_file()}
    require(actual == expected | {"data_manifest.toml"}, "存在未登记的数据文件")
    print(f"{tag} {channel} 验证通过，3 个主程序、15 个模块、{len(expected)} 个数据文件")


if __name__ == "__main__":
    # Windows runner 捕获输出时可能默认使用 cp1252，GitHub Actions 日志统一用 UTF-8。
    sys.stdout.reconfigure(encoding="utf-8")
    sys.stderr.reconfigure(encoding="utf-8")
    parser = argparse.ArgumentParser()
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("stage-data").add_argument("dest", type=Path)
    platform = commands.add_parser("check-platform")
    platform.add_argument("folder", type=Path)
    platform.add_argument("platform", choices=PLATFORMS)
    check = commands.add_parser("verify")
    check.add_argument("stage", type=Path)
    check.add_argument("channel", choices=["stable", "beta"])
    check.add_argument("tag")
    args = parser.parse_args()
    if args.command == "stage-data":
        stage_data(Path("data"), args.dest)
    elif args.command == "check-platform":
        check_platform(args.folder, args.platform)
    else:
        verify(args.stage, args.channel, args.tag, Path("data"))
