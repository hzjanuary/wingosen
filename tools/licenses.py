#!/usr/bin/env python3
"""Copy the licenses of the Rust crates built into the DLL and the tray.

Usage: licenses.py METADATA.json OUT_DIR CARGO_HOME SRC_ROOT

METADATA.json is `cargo metadata --filter-platform <windows target>` run in
the build container, where the cargo home is /cargo-home and the checkout
/src; CARGO_HOME and SRC_ROOT are the same folders on this machine.

Writes OUT_DIR/THIRD-PARTY.txt (one entry per crate: version, license,
source) and OUT_DIR/licenses/<crate>-<version>/ with the crate's license
files. Crates used only at build time (proc macros, build dependencies) do
not end up in the binaries and are left out.
"""
import json
import os
import shutil
import sys

ROOTS = ('wingosen-tsf', 'ngosen-tray')
OURS = ('wingosen-tsf', 'ngosen-tray', 'wingosen-typing')
LICENSE_PREFIXES = ('licen', 'copying', 'notice', 'unlicense')


def local(path, cargo_home, src_root):
    for inside, outside in (('/cargo-home', cargo_home), ('/src', src_root)):
        if path == inside or path.startswith(inside + '/'):
            return outside + path[len(inside):]
    return path


def license_files(manifest_dir, top):
    """License files beside the crate's Cargo.toml, else in the folders above
    it up to `top` (a crate inside a git repository keeps them at the root);
    a LICENSES folder is taken whole."""
    d = manifest_dir
    while True:
        found = []
        for name in sorted(os.listdir(d)):
            path = os.path.join(d, name)
            if name.lower().startswith(LICENSE_PREFIXES):
                if os.path.isfile(path):
                    found.append(path)
                elif os.path.isdir(path):
                    found += [os.path.join(path, f) for f in sorted(os.listdir(path))
                              if os.path.isfile(os.path.join(path, f))]
        if found or d == top or os.path.dirname(d) == d:
            return found
        d = os.path.dirname(d)


def main():
    meta_path, out, cargo_home, src_root = sys.argv[1:5]
    with open(meta_path) as f:
        meta = json.load(f)
    packages = {p['id']: p for p in meta['packages']}
    nodes = {n['id']: n for n in meta['resolve']['nodes']}

    def proc_macro(p):
        return any('proc-macro' in t['kind'] for t in p['targets'])

    seen, stack = set(), [i for i, p in packages.items() if p['name'] in ROOTS]
    while stack:
        i = stack.pop()
        if i in seen:
            continue
        seen.add(i)
        for dep in nodes[i]['deps']:
            normal = any(k['kind'] is None for k in dep['dep_kinds'])
            if normal and not proc_macro(packages[dep['pkg']]):
                stack.append(dep['pkg'])

    shutil.rmtree(os.path.join(out, 'licenses'), ignore_errors=True)
    lines = ['Ngo Sen for Windows is built from these Rust crates besides its own.',
             'Their license texts are in the licenses folder.', '']
    missing = []
    for i in sorted(seen, key=lambda i: packages[i]['name']):
        p = packages[i]
        if p['name'] in OURS:
            continue
        source = p['source'] or 'local'
        if source.startswith('registry+'):
            source = f"https://crates.io/crates/{p['name']}/{p['version']}"
        elif source.startswith('git+'):
            # git+https://host/repo?rev=abc#full-commit
            url, _, commit = source[4:].partition('#')
            source = f"{url.split('?')[0]} at commit {commit}"
        manifest_dir = os.path.dirname(local(p['manifest_path'], cargo_home, src_root))
        top = local('/cargo-home', cargo_home, src_root)
        files = license_files(manifest_dir, top)
        if not files:
            missing.append(p['name'])
        folder = os.path.join(out, 'licenses', f"{p['name']}-{p['version']}")
        os.makedirs(folder, exist_ok=True)
        for f in files:
            shutil.copy(f, folder)
        lines += [f"{p['name']} {p['version']}", f"  License: {p.get('license') or 'see its files'}",
                  f'  Source: {source}', '']
    if missing:
        sys.exit(f'no license file found for: {", ".join(missing)}')
    with open(os.path.join(out, 'THIRD-PARTY.txt'), 'w', newline='\r\n') as f:
        f.write('\n'.join(lines))


if __name__ == '__main__':
    main()
