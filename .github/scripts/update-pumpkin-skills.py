"""Render the official skill directories selected by sync-pumpkin-skills.sh."""

import re
import sys
from pathlib import Path
from urllib.parse import quote

DESCRIPTIONS = {
    "pumpkin-contributing": "在 Pumpkin 服务端仓库开始任何任务前先读。了解如何核对原版行为、复用现有接口，以及提交前要做哪些测试和自查。",
    "pumpkin-block-parity": "核对方块能否放置、失去支撑后是否掉落，以及方块形状、相邻方块、红石信号和方块实体如何更新。",
    "pumpkin-item-parity": "区分对空、对方块和对实体使用物品的流程，检查冷却、消耗、耐久、数据组件和发射器行为。",
    "pumpkin-mob-parity": "按原版行为分阶段实现生物。用跟踪清单记录差异，核对 AI 目标、寻路和每刻更新顺序，再逐项验证。",
}

START = "<!-- pumpkin-skills:start -->"
END = "<!-- pumpkin-skills:end -->"


def table_text(text):
    # Keep upstream text in a single Markdown cell without rendering links or HTML.
    return re.sub(r"([\\`*_\[\]<>|~&])", r"\\\1", " ".join(text.split()))


def description(skill):
    if skill.name in DESCRIPTIONS:
        return DESCRIPTIONS[skill.name]

    # Some official descriptions contain unquoted ": " and are not valid YAML.
    with (skill / "SKILL.md").open(encoding="utf-8-sig", errors="replace") as file:
        header, end, _ = file.read(8192).partition("\n---")
    match = re.search(r"^description:[ \t]*(.*(?:\n[ \t]+.*)*)", header, re.MULTILINE)
    if not end or not header.startswith("---\n") or not match or not match[1].strip():
        return "中文说明待补充，请点击技能名查看官方文档。"

    text = re.sub(r"^[>|][-+]?\s+", "", match[1]).strip().strip("\"'")
    text = table_text(text)
    if re.search(r"[\u4e00-\u9fff]", text):
        return text
    return f"中文说明待补充。官方原文为 {text}"


def render(revision, skills):
    if not skills:
        return "当前版本暂无官方技能。"

    rows = ["| 官方技能 | 中文说明 |", "| --- | --- |"]
    base = f"https://github.com/Pumpkin-MC/Pumpkin/blob/{revision}/.agents/skills"
    for skill in sorted(skills, key=lambda s: (s.name != "pumpkin-contributing", s.name)):
        name = skill.name
        label = f"`${name}`" if re.fullmatch(r"[\w-]+", name) else table_text(name)
        rows.append(f"| [{label}]({base}/{quote(name)}/SKILL.md) | {description(skill)} |")
    return "\n".join(rows)


readme = Path("README.md")
original = readme.read_bytes().decode("utf-8")
prefix, _, rest = original.partition(START)
_, end, suffix = rest.partition(END)
if not end or original.count(START) != 1 or original.count(END) != 1:
    sys.exit("Expected one ordered pair of pumpkin-skills markers in README.md")

table = render(sys.argv[1], [Path(path) for path in sys.argv[2:]])
updated = f"{prefix}{START}\n\n{table}\n\n{END}{suffix}"
if updated != original:
    readme.write_bytes(updated.encode("utf-8"))
