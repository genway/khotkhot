"""Writes port/THIRD-PARTY.txt: the libraries inside KhotKhot for Linux and Mac, with their licenses.
Run it from the top folder after the libraries change."""
import json
import pathlib
import subprocess
from collections import defaultdict

HERE = pathlib.Path(__file__).parent
TARGETS = ["x86_64-unknown-linux-gnu", "aarch64-unknown-linux-gnu", "aarch64-apple-darwin", "x86_64-apple-darwin"]


def cargo(*words):
    return subprocess.run(["cargo", *words], cwd=HERE.parent, capture_output=True, encoding="utf8", check=True).stdout


used = set()
for target in TARGETS:
    for line in cargo("tree", "--locked", "--target", target, "-e", "normal", "--prefix", "none", "--format", "{p}").splitlines():
        name, version = line.split()[:2]
        used.add((name, version.lstrip("v")))

MIT = """Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE."""
groups = defaultdict(list)
for package in json.loads(cargo("metadata", "--locked", "--format-version", "1"))["packages"]:
    if (package["name"], package["version"]) not in used or not package["source"]:
        continue
    folder = pathlib.Path(package["manifest_path"]).parent
    files = sorted(f for f in folder.iterdir() if f.is_file() and f.name.upper().startswith(("LICEN", "COPYING", "UNLICENSE", "NOTICE")))
    # Where there is a choice, the MIT one is enough.
    mit = [f for f in files if "MIT" in f.name.upper()]
    text = "\n\n".join("\n".join(f.read_text("utf8", "replace").split("\n")).strip() for f in (mit or files))
    line = f'{package["name"]} {package["version"]} ({package["license"]}), {package["repository"] or "https://crates.io/crates/" + package["name"]}'
    if not text and "MIT" in package["license"]:
        text = "Copyright (c) the authors of these libraries\n\n" + MIT
    elif not text:
        assert package["license"] == "MPL-2.0", line
        text = "Mozilla Public License 2.0, https://mozilla.org/MPL/2.0/. Their source is at the addresses above, and KhotKhot does not change it."
    groups["\n".join(part.strip() for part in text.splitlines())].append(line)

rule = "\n\n" + "=" * 78 + "\n\n"
parts = ["THIRD-PARTY SOFTWARE\n\nKhotKhot for Linux and Mac contains these Rust libraries. Each list is followed by its license."]
for text, names in sorted(groups.items(), key=lambda group: sorted(group[1])[0]):
    parts.append("\n".join(sorted(names)) + "\n\n" + text)
(HERE / "THIRD-PARTY.txt").write_text(rule.join(parts) + "\n", "utf8", newline="\n")
print(len(used), "libraries,", len(groups), "licenses")
