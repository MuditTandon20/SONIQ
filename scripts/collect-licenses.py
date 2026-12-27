"""Write the licence texts of the packaged Rust, JavaScript and Python parts.

Reads only files that are already installed here; it downloads nothing. Run it after a
dependency changes, then review and commit the three files it writes in docs/licenses.
"""
import json
import subprocess
import sys
from importlib.metadata import distributions
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "docs" / "licenses"
NAMES = ("licen", "copying", "notice", "unlicense", "copyright")
# Installed for tests and packaging only; never copied into the application.
NOT_SHIPPED = {
    "altgraph", "av", "iniconfig", "jiwer", "packaging", "pefile", "pip", "pygments", "pyinstaller-hooks-contrib",
    "pytest", "pywin32-ctypes", "rapidfuzz", "soniq",
}


def texts(files):
    found = (f for f in sorted(files) if f.is_file() and f.name.lower().startswith(NAMES))
    return [t for t in (f.read_text("utf-8", "replace").replace("\r\n", "\n").strip() for f in found) if t]


def rust():
    data = json.loads(subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", "x86_64-pc-windows-msvc"],
        cwd=ROOT / "src-tauri", capture_output=True, check=True).stdout)
    packages = {p["id"]: p for p in data["packages"]}
    nodes = {n["id"]: n for n in data["resolve"]["nodes"]}
    root, seen = data["resolve"]["root"], set()
    waiting = [root]
    while waiting:
        current = waiting.pop()
        if current not in seen:
            seen.add(current)
            waiting += [d["pkg"] for d in nodes[current]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
    for package in (packages[i] for i in seen - {root}):
        folder = Path(package["manifest_path"]).parent
        yield (f"{package['name']} {package['version']}", package["license"],
               package["repository"] or f"https://crates.io/crates/{package['name']}", texts(folder.iterdir()))


def javascript():
    for name in ("@tauri-apps/api", "react", "react-dom", "scheduler"):
        folder = ROOT / "node_modules" / name
        package = json.loads((folder / "package.json").read_text("utf-8"))
        yield f"{name} {package['version']}", package["license"], f"https://www.npmjs.com/package/{name}", texts(folder.iterdir())


def python():
    yield (f"Python {sys.version.split()[0]}", "PSF-2.0", "https://www.python.org/",
           texts(Path(sys.base_prefix).iterdir()))
    for dist in distributions():
        name = dist.metadata["Name"].lower().replace("_", "-")
        if name in NOT_SHIPPED:
            continue
        licence = dist.metadata["License-Expression"] or (dist.metadata["License"] or "").split("\n")[0] or "see text"
        files = [Path(dist.locate_file(f)) for f in dist.files or [] if ".dist-info" in str(f)]
        yield f"{dist.metadata['Name']} {dist.version}", licence, f"https://pypi.org/project/{name}/", texts(files)


def write(name, title, parts):
    parts = sorted(parts, key=lambda part: part[0].lower())
    users, missing = {}, []
    for label, _, _, found in parts:
        for text in found:
            users.setdefault(text, []).append(label)
        if not found:
            missing.append(label)
    lines = [title, "=" * len(title), "", *(f"- {label} | {licence} | {url}" for label, licence, url, _ in parts), ""]
    if missing:
        lines += ["No licence file in the installed package; the licence named above applies: " + ", ".join(missing), ""]
    for text, labels in users.items():
        lines += ["-" * 78, "Applies to: " + ", ".join(labels), "-" * 78, "", text, ""]
    (OUT / name).write_text("\n".join(lines), "utf-8", newline="\n")
    print(f"{name}: {len(parts)} packages, {len(users)} texts, without a text: {missing or 'none'}")


write("Rust-crates.txt", "Rust crates compiled into soniq.exe", rust())
write("JavaScript-packages.txt", "JavaScript packages in the SONIQ window", javascript())
write("Python-packages.txt", "Python and the packages in the speech engine", python())
