"""用小型资产测试两个通道的相对路径、运行数据过滤及缺库/损坏检测。"""

import os
from pathlib import Path
import subprocess
import sys
import tempfile

root = Path(__file__).resolve().parents[1]
tools = Path(sys.argv[1] if len(sys.argv) > 1 else "target/debug").resolve()
script = root / "scripts/release-assets.py"


def run(*args, reject=None, env=None):
    proc = subprocess.run(args, cwd=work, capture_output=True, encoding="utf-8", env=env)
    if reject:
        if not proc.returncode or reject not in proc.stderr:
            raise RuntimeError(f"预期拒绝 {reject}，实际 {proc.stderr}")
    elif proc.returncode:
        raise RuntimeError(proc.stdout + proc.stderr)
    else:
        print(proc.stdout.strip())


with tempfile.TemporaryDirectory() as tmp:
    work = Path(tmp)
    for name in ("values/index.toml", "demo/shuxing.toml", "demo/combat.toml",
                 "demo/gear/items.toml", "_template/shuxing.toml", "skill-shots/a.png",
                 "raw-src/demo.json", "AGENTS.md"):
        path = work / "data" / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text("# test\n", encoding="utf-8")
    run(sys.executable, script, "stage-data", "runtime")
    actual = {p.relative_to(work / "runtime").as_posix()
              for p in (work / "runtime").rglob("*") if p.is_file()}
    if actual != {"values/index.toml", "demo/shuxing.toml", "demo/combat.toml", "demo/gear/items.toml"}:
        raise RuntimeError(actual)
    assets = work / "release-assets"
    assets.mkdir()
    for name in ("jpcg-app-linux-x86_64", "jpcg-app-macos-aarch64", "jpcg-app-windows-x86_64.exe"):
        (assets / name).write_bytes(name.encode())
    for lib in ("core", "combo", "gear", "update", "const"):
        for prefix, ext in (("lib", "so"), ("lib", "dylib"), ("", "dll")):
            (assets / f"{prefix}jpcg_{lib}.{ext}").write_bytes(lib.encode())
    for platform, ext, exe, package in (
        ("windows-x86_64", ".dll", ".exe", "-setup.exe"),
        ("linux-x86_64", ".so", "", ".tar.gz"),
        ("macos-aarch64", ".dylib", "", ".zip"),
    ):
        output = work / platform
        output.mkdir()
        for file in assets.iterdir():
            if file.name == f"jpcg-app-{platform}{exe}" or file.name.endswith(ext):
                (output / file.name).write_bytes(file.read_bytes())
        (output / f"jpcg_updater-{platform}{exe}").write_bytes(b"updater")
        installer = output / f"JPCG-{platform}{package}"
        installer.write_bytes(b"package")
        command = [sys.executable, script, "check-platform", output, platform]
        # 模拟英文 Windows runner 的重定向输出，成功信息和异常都包含中文。
        console = dict(os.environ, PYTHONIOENCODING="cp1252") if platform.startswith("windows") else None
        run(*command, env=console)
        extra = output / "test.png"
        extra.write_bytes(b"unrelated")
        run(*command, reject="test.png")
        extra.unlink()
        installer.write_bytes(b"")
        run(*command, reject="不是有效文件", env=console)
        installer.unlink()
        run(*command, reject=installer.name)
    for channel, tag, folder in (("beta", "v2.2.0-beta.2", "JPCG_beta"),
                                 ("stable", "v2.2.0", "JPCG/v2.2.0")):
        run(tools / "manifest-gen", "--version", tag, "--data-dir", "runtime",
            "--output", "release-assets/data_manifest.toml")
        deploy = [tools / "deploy-gen", "--version", tag, "--channel", channel,
                  "--assets-dir", "release-assets", "--data-dir", "runtime", "--output", "stage"]
        verify = [sys.executable, script, "verify", "stage", channel, tag]
        missing = assets / "jpcg_combo.dll"
        missing.unlink()
        run(*deploy, reject="jpcg_combo.dll")
        missing.write_bytes(b"combo")
        run(*deploy)
        run(*verify)
        (work / "stage" / folder / "data/demo/shuxing.toml").write_bytes(b"corrupt")
        run(*verify, reject="哈希错误")
