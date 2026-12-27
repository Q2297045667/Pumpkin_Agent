#!/usr/bin/env bash
set -euo pipefail
shopt -s nullglob

skills=.agents/skills
module=$skills/.pumpkin
target=.pumpkin/$skills

# Keep the pinned commit when only unrelated Pumpkin files changed.
git submodule update --init --depth 1 -- "$module"
before=$(git -C "$module" ls-tree HEAD -- "$skills")
git submodule update --remote --depth 1 -- "$module"
after=$(git -C "$module" ls-tree HEAD -- "$skills")
if [[ "$before" == "$after" ]]; then
    git submodule update --no-fetch -- "$module"
else
    git add -- "$module"
fi

if [[ -L "$module/.agents" || -L "$module/$skills" ]]; then
    echo "Refusing to follow a symlink in the upstream skills path." >&2
    exit 1
fi

is_skill() {
    [[ -d "$1" && ! -L "$1" && -f "$1/SKILL.md" && ! -L "$1/SKILL.md" ]]
}

is_upstream_link() {
    [[ -L "$1" && $(readlink -- "$1") == "$target/${1##*/}" ]]
}

for link in "$skills"/*; do
    if is_upstream_link "$link" && ! is_skill "$module/$skills/${link##*/}"; then
        git --literal-pathspecs rm -- "$link"
    fi
done

official_skills=()
for skill in "$module/$skills"/*; do
    is_skill "$skill" || continue
    official_skills+=("$skill")
    name=${skill##*/}
    link=$skills/$name
    is_upstream_link "$link" && continue
    if [[ -e "$link" || -L "$link" ]]; then
        printf 'Keeping local skill at %q because its name conflicts with an upstream skill.\n' "$link" >&2
        continue
    fi
    ln -s -- "$target/$name" "$link"
    git --literal-pathspecs add -- "$link"
done

python3 -I .github/scripts/update-pumpkin-skills.py "$(git -C "$module" rev-parse HEAD)" "${official_skills[@]}"
git add -- README.md
