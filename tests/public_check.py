"""Run before publishing: fails if the tree still holds something that must stay private.

Usage: python tests/public_check.py [folder]     Looks only at files known to git.
"""
import pathlib, re, subprocess, sys

root = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else ".").resolve()
RULES = {
    "personal folder": r"[A-Z]:[\\/]Users[\\/](?!Public|you)\w+",
    "email address": r"[\w.+-]+@(gmail|hotmail|outlook|yahoo)\.\w+",
    "device of the author": r"PD100X",
}
BINARY = {".dll", ".onnx", ".exe", ".wav", ".f32", ".zip", ".gz"}
ME = pathlib.Path(__file__).resolve()

git = lambda *a: subprocess.run(["git", "-C", str(root), *a], capture_output=True, text=True, check=True).stdout
found = []
for name in git("ls-files").splitlines():
    path = root / name
    if path.suffix.lower() in BINARY and not name.startswith("crates/open-models/models/"):  # MIT
        found.append((name, "binary that must not be published"))
    if path.resolve() == ME or not path.is_file():
        continue
    text = path.read_bytes().decode("utf-8", "ignore")
    found += [(name, why) for why, rule in RULES.items() if re.search(rule, text)
              and not (name == "THIRD_PARTY_NOTICES.md" and why == "email address")]  # licence authors
authors = {a for a in git("log", "--format=%ae").split() if not a.endswith("@users.noreply.github.com")}
if authors:
    found.append(("git history", f"{len(authors)} author address(es) that are not GitHub's private one"))

for name, why in found:
    print(f"{name}: {why}")
sys.exit(f"{len(found)} things to solve before publishing" if found else 0)
