"""Writes THIRD_PARTY_NOTICES.md from the packages that are really linked into the Windows build."""
import collections, glob, json, os, subprocess, sys

run = lambda *a: subprocess.run(a, capture_output=True, text=True, encoding="utf-8", check=True).stdout
target = "x86_64-pc-windows-msvc"
meta = json.loads(run("cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", target))
tree = run("cargo", "tree", "--workspace", "--locked", "-e", "normal", "--target", target, "--prefix", "none", "-f", "{p}")
used = {tuple(l.split()[:2]) for l in tree.splitlines() if l.strip()}
packages = [p for p in meta["packages"] if p["source"] and (p["name"], "v" + p["version"]) in used]
missing = [p["name"] for p in packages if not p["license"] and not p["license_file"]]
if missing:
    sys.exit(f"without a licence: {missing}")
out = ["# Third-party notices", "", "VoiceGG is MIT licensed. Its programs include the packages below.",
       "ONNX Runtime (MIT, Microsoft) is linked through `ort`.", "", "| Package | Version | Licence |", "|---|---|---|"]
texts = collections.defaultdict(list)
for p in sorted(packages, key=lambda p: p["name"]):
    out.append(f"| [{p['name']}]({p['repository'] or 'https://crates.io/crates/' + p['name']}) | {p['version']} | {p['license'] or 'see file'} |")
    folder = os.path.dirname(p["manifest_path"])
    for f in sorted(glob.glob(folder + "/LICEN[SC]E*") + glob.glob(folder + "/COPYING*") + glob.glob(folder + "/NOTICE*")):
        if os.path.isfile(f):
            texts[open(f, encoding="utf-8", errors="replace").read().strip().replace("\r\n", "\n")].append(p["name"])
out += ["", "# Licence texts"]
for text, names in texts.items():
    out += ["", "## " + ", ".join(sorted(set(names))), "", "```text", text, "```"]
model = open("crates/open-models/models/LICENSE", encoding="utf-8").read().strip()
out += ["", "## FastEnhancer (AI model), https://github.com/aask1357/fastenhancer", "", "```text", model, "```"]
teacher = open("crates/open-models/models/LICENSE-voice-isolator", encoding="utf-8").read().strip()
fast = open("crates/open-models/faster-enhancer/LICENSE", encoding="utf8").read().strip()
out += ["", "The authors warn that some of the data used to train the weights is non-commercial.", "",
        "## faster-enhancer.c, https://github.com/kdrkdrkdr/faster-enhancer.c", "", "```text", fast, "```"]
out += ["", "## Tono 9 and Medium v9 (AI models), https://huggingface.co/melser/fastenhancer-students-onnx", "", "Same MIT terms as FastEnhancer. Notice of Voice Isolator, its teacher:", "", "```text", teacher, "```"]
open("THIRD_PARTY_NOTICES.md", "w", encoding="utf-8", newline="\n").write("\n".join(out) + "\n")
print(len(packages), "packages,", len(texts), "licence texts;", sorted({p["license"] or "?" for p in packages}))
