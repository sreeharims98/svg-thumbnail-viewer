"""Writes THIRD-PARTY-NOTICES.txt: the license of every library inside the DLL.

Run from the project folder after changing dependencies or updating Rust:
    python scripts/update-notices.py
"""

import html
import json
import re
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TARGET = "x86_64-pc-windows-msvc"
RULE = "=" * 78


def run(*command):
    return subprocess.run(
        command, cwd=ROOT, check=True, capture_output=True, text=True, encoding="utf-8"
    ).stdout


def packages():
    """Libraries compiled into the DLL. Build-time-only tools are left out."""
    tree = run("cargo", "tree", "--locked", "-e", "normal,no-proc-macro",
               "--target", TARGET, "--prefix", "none", "-f", "{p}")
    used = {tuple(line.split()[:2]) for line in tree.splitlines() if line.strip()}
    metadata = json.loads(run("cargo", "metadata", "--locked", "--format-version", "1",
                              "--filter-platform", TARGET))
    found = [p for p in metadata["packages"]
             if p["source"] and (p["name"], "v" + p["version"]) in used]
    return sorted(found, key=lambda p: (p["name"], p["version"]))


def license_text(package):
    """MIT where the library offers it; otherwise every license file it ships."""
    folder = Path(package["manifest_path"]).parent
    files = sorted(f for f in folder.iterdir()
                   if f.is_file() and re.match(r"(un)?licen[sc]e|copying|copyright|notice", f.name, re.I))
    if any("mit" in f.name.lower() for f in files):
        alternatives = re.compile(r"apache|zlib|0bsd|unlicense|^license$", re.I)
        files = [f for f in files if not alternatives.search(f.name)]
    if not files:
        raise SystemExit(f"No license file in {package['name']} {package['version']}")
    return "\n\n".join(clean(f.read_text(encoding="utf-8")) for f in files)


def clean(text):
    lines = [line.rstrip() for line in text.replace("\ufeff", "").splitlines()]
    return "\n".join(lines).strip("\n")


def rust_sections():
    """The standard library's own notices, for the crates Rust ships for Windows."""
    sysroot = Path(run("rustc", "--print", "sysroot").strip())
    libraries = (sysroot / "lib/rustlib" / TARGET / "lib").glob("lib*.rlib")
    shipped = {re.match(r"lib(.+)-[0-9a-f]+$", f.stem)[1].replace("-", "_") for f in libraries}
    page = (sysroot / "share/doc/rust/COPYRIGHT-library.html").read_text(encoding="utf-8")
    page = re.sub(r"<style.*?</style>", "", page, flags=re.S)
    intro, *crates = re.split(r"<h3[^>]*>\s*\N{PACKAGE}\s*", page)

    def plain(fragment):
        text = html.unescape(re.sub(r"<[^>]+>", "", fragment))
        return re.sub(r"\n\s*\n+", "\n\n", clean(text)).strip()

    in_tree = plain(intro[intro.rindex("In-tree files"):]).split("Out-of-tree dependencies")[0].strip()
    kept = [plain(c) for c in crates
            if re.sub(r"-\d.*", "", c.split("<")[0].strip()).replace("-", "_") in shipped]
    licenses = [clean((sysroot / "share/doc/rust/licenses" / name).read_text(encoding="utf-8"))
                for name in ("MIT.txt", "Unicode-3.0.txt")]
    return in_tree, kept, licenses


def main():
    groups = {}
    found = packages()
    for package in found:
        text = license_text(package)
        key = re.sub(r"\s+", " ", text)
        groups.setdefault(key, (text, []))[1].append(package)

    out = [
        "THIRD-PARTY NOTICES",
        "",
        "svg_thumbnails.dll contains the open-source libraries below. Each is used",
        "under the license shown with it. Where a library offers a choice of licenses",
        "that includes MIT, it is used under MIT.",
        "",
        "Made by scripts/update-notices.py. Do not edit by hand.",
    ]
    for text, members in groups.values():
        out += ["", RULE]
        for p in members:
            out.append(f"{p['name']} {p['version']}  {p['repository'] or ''}".rstrip())
        out += [RULE, "", text]

    in_tree, crates, licenses = rust_sections()
    out += ["", RULE, "Rust Standard Library  https://github.com/rust-lang/rust", RULE, "", in_tree]
    for text in licenses + crates:
        out += ["", "-" * 78, "", text]

    (ROOT / "THIRD-PARTY-NOTICES.txt").write_text("\n".join(out) + "\n", encoding="utf-8", newline="\n")
    print(f"{len(found)} libraries, {len(groups)} different texts, {len(crates)} Rust standard library crates")


if __name__ == "__main__":
    main()
