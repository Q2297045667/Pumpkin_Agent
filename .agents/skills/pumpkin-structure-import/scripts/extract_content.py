#!/usr/bin/env python3
"""清点 PumpExplore 资源快照，可选按原路径导出到新目录。"""

import argparse
import hashlib
import json
from contextlib import nullcontext
from pathlib import Path

# 剪贴板旁的同名 YAML、包开关和停用资源也要保留，生效范围交给加载器判断。
FOLDERS = {
    "templates": (".toml",),
    "schematics": (".schem", ".yml"),
    "generators": (".yml",),
    "treasures": (".yml",),
    "modules": (".schem", ".yml"),
    "module_generators": (".yml",),
    "spawn_pools": (".yml",),
    "components": (".schem",),
    "content_packages": (".yml",),
}


def resources(root):
    """只遍历资源目录。TOML 模板限顶层，其余类别保留子目录。"""
    for path in root.iterdir():
        if path.name not in FOLDERS and path.name != "lootify.json":
            continue
        if path.is_symlink():
            raise ValueError(f"资源不能是符号链接 {path}")
        if path.name == "lootify.json":
            if not path.is_file():
                raise ValueError(f"预期为普通文件 {path}")
            yield path
            continue
        pending = [path]
        while pending:
            for entry in pending.pop().iterdir():
                if entry.is_symlink():
                    raise ValueError(f"资源不能是符号链接 {entry}")
                if entry.is_dir():
                    if path.name != "templates":
                        pending.append(entry)
                elif entry.suffix.lower() in FOLDERS[path.name]:
                    if not entry.is_file():
                        raise ValueError(f"预期为普通文件 {entry}")
                    yield entry


def record(path, relative, output):
    """对读取到的原始字节计算摘要，导出时不解压、不修改内容。"""
    digest = hashlib.sha256()
    size = 0
    target = output / relative if output else None
    if target:
        target.parent.mkdir(parents=True, exist_ok=True)
    with path.open("rb") as src, (target.open("xb") if target else nullcontext()) as dest:
        while chunk := src.read(1024 * 1024):
            size += len(chunk)
            digest.update(chunk)
            if dest:
                dest.write(chunk)
    return {"path": relative.as_posix(), "bytes": size, "sha256": digest.hexdigest()}


def main():
    """先检查源目录和输出位置，成功后打印可供两次清点对比的 JSON。"""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path, help="源码 assets 或宿主机上 content、structures 的快照路径")
    parser.add_argument("--output", type=Path, help="仅导出到源目录外尚不存在的新目录")
    args = parser.parse_args()
    try:
        if args.root.is_symlink():
            raise ValueError(f"请直接指定实际目录 {args.root}")
        root = args.root.resolve(strict=True)
        files = sorted(resources(root))
        if not files:
            raise ValueError("未找到资源，请检查目录层级")
        if args.output:
            if args.output.resolve().is_relative_to(root):
                raise ValueError("输出目录不能位于资源目录内")
            args.output.mkdir()
        entries = [record(path, path.relative_to(root), args.output) for path in files]
    except (OSError, ValueError) as error:
        parser.error(str(error))
    print(json.dumps(entries, ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main()
