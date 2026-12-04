#!/usr/bin/env python3
"""Validate package boundaries from Cargo's resolved dependency graph."""

import json
from pathlib import Path
import subprocess
import sys

from builtin_imports import check_builtin_imports


ALLOWED = {
    "peninsula": {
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

    for name in ("peninsula-contracts", "peninsula-core", "peninsula-builtins"):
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


def check_layout(root, metadata):
    errors = []
    packages = {package['id']: package for package in metadata['packages']}
    wrappers = {'builtins', 'core', 'extension', 'ui'}
    for member in metadata['workspace_members']:
        package = packages[member]
        name = package['name'].removeprefix('peninsula-')
        path = Path(package['manifest_path']).parent
        if name in wrappers and (path / 'src' / name).is_dir():
            errors.append(f"Redundant crate directory: {(path / 'src' / name).relative_to(root)}")
        if package['name'] == 'peninsula' and path != root / 'apps' / 'peninsula':
            errors.append("The Peninsula application belongs in apps/peninsula")
    return errors


def main():
    root = Path(__file__).resolve().parents[2]
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--format-version", "1", "--all-features", "--locked"],
        cwd=root,
    ))
    errors = check_crates(metadata) + check_layout(root, metadata) + check_builtin_imports(root)
    if errors:
        print("\n".join(errors), file=sys.stderr)
        return 1
    print("Cargo architecture and named built-in import checks passed.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
