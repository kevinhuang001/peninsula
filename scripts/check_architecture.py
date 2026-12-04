#!/usr/bin/env python3
"""Validate package boundaries from Cargo's resolved dependency graph."""

import json
from pathlib import Path
import re
import subprocess
import sys


ALLOWED = {
    "island-lab": {
        "peninsula-builtins",
        "peninsula-contracts",
        "peninsula-core",
        "peninsula-extension",
        "peninsula-platform",
        "peninsula-sdk",
        "peninsula-ui",
    },
    "peninsula-builtins": {
        "peninsula-contracts", "peninsula-extension", "peninsula-platform", "peninsula-sdk",
    },
    "peninsula-contracts": set(),
    "peninsula-core": {"peninsula-contracts", "peninsula-extension", "peninsula-sdk"},
    "peninsula-extension": {"peninsula-contracts", "peninsula-sdk"},
    "peninsula-platform": set(),
    "peninsula-sdk": {"peninsula-contracts", "peninsula-platform"},
    "peninsula-ui": {"peninsula-contracts"},
}

GRAPHICS = {"eframe", "egui", "egui_extras", "epaint", "peninsula-ui"}


def production_dependencies(node):
    return {
        dep["pkg"]
        for dep in node["deps"]
        if any(kind["kind"] != "dev" for kind in dep["dep_kinds"])
    }


def reachable(graph, root):
    visited = set()
    pending = [root]
    while pending:
        package = pending.pop()
        if package in visited:
            continue
        visited.add(package)
        pending.extend(graph[package] - visited)
    return visited - {root}


def check_crates(metadata):
    names = {package["id"]: package["name"] for package in metadata["packages"]}
    workspace = set(metadata["workspace_members"])
    workspace_names = {names[member]: member for member in workspace}
    graph = {
        node["id"]: production_dependencies(node)
        for node in metadata["resolve"]["nodes"]
    }
    errors = []
    if workspace_names.keys() != ALLOWED.keys():
        difference = workspace_names.keys() ^ ALLOWED.keys()
        errors.append(f"Unaccounted workspace packages: {', '.join(sorted(difference))}")

    for name, member in workspace_names.items():
        actual = {names[dependency] for dependency in graph[member] & workspace}
        for disallowed in sorted(actual - ALLOWED.get(name, set())):
            errors.append(f"{name} must not depend on {disallowed}")

    for name in ("peninsula-contracts", "peninsula-core"):
        if name not in workspace_names:
            continue
        for dependency in sorted(
            {names[package] for package in reachable(graph, workspace_names[name])} & GRAPHICS
        ):
            errors.append(f"{name} has a transitive dependency on {dependency}")

    if "peninsula-contracts" in workspace_names:
        for dependency in sorted(
            {names[dep] for dep in graph[workspace_names["peninsula-contracts"]]} - {"serde"}
        ):
            errors.append(f"Unexpected production dependency in peninsula-contracts: {dependency}")

    return errors


def check_builtin_imports(root):
    """Catch named sibling-module paths inside the built-ins package."""
    base = root / "crates" / "peninsula-builtins" / "src" / "builtins"
    extensions = {path.name for path in base.iterdir() if (path / "mod.rs").is_file()}
    errors = []
    path_pattern = re.compile(r"\b(?:crate::)?builtins::([a-z_]+)\s*::")
    for path in sorted(base.rglob("*.rs")):
        owner = path.relative_to(base).parts[0]
        for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
            for match in path_pattern.finditer(line):
                target = match.group(1)
                if target in extensions and owner != target:
                    errors.append(f"{path.relative_to(root)}:{number}: {owner} imports {target}")
    return errors


def main():
    root = Path(__file__).resolve().parents[1]
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--format-version", "1", "--all-features", "--locked"],
        cwd=root,
    ))
    errors = check_crates(metadata) + check_builtin_imports(root)
    if errors:
        print("\n".join(errors), file=sys.stderr)
        return 1
    print("Cargo architecture and named built-in import checks passed.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
