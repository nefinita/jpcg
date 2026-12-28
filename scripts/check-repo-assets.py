"""检查 Git 树，避免将本地原图和大型文件带入主仓库。"""

import subprocess
import sys
from pathlib import PurePosixPath

LIMIT = 2 * 1024 * 1024
IMAGE_TYPES = {".png", ".jpg", ".jpeg", ".webp", ".bmp", ".tif", ".tiff", ".avif", ".heic", ".gif"}


def violation(name, size):
    path = PurePosixPath(name.lower())
    if "skill-shots" in path.parts and path.suffix in IMAGE_TYPES:
        return "截图请存到独立素材库"
    if size > LIMIT:
        return "超过 2 MiB，请移到素材库或发布附件"
    return None


def main():
    tree = sys.argv[1] if len(sys.argv) > 1 else "HEAD"
    entries = subprocess.check_output(["git", "ls-tree", "-rlz", "--end-of-options", tree])
    failed = False
    for entry in entries.split(b"\0"):
        if not entry:
            continue
        header, raw = entry.split(b"\t", 1)
        _, kind, _, size = header.split()
        if kind != b"blob":
            continue
        name = raw.decode("utf-8", errors="replace")
        problem = violation(name, int(size))
        if problem:
            print(f"{name!r} ({int(size)} bytes) {problem}", file=sys.stderr)
            failed = True
    return int(failed)


if __name__ == "__main__":
    sys.exit(main())
