"""Package the locked Windows build. No publishing, installs, signing or configuration changes."""
from hashlib import sha256
from pathlib import Path
import json
import os
import subprocess
import tomllib
import zipfile

ROOT = Path(__file__).resolve().parent
REPO = ROOT.parent
VERSION = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["package"]["version"]
OUT = REPO / "packages" / f"release-{VERSION}"
EXE = ROOT / "target" / "release" / "MW2Control.exe"
ARCHIVE = f"MW2-Control-v{VERSION}-win-x64"


def cargo(*args, capture=False):
    env = os.environ.copy()
    if args[0] in {"build", "test"}:
        # Each flag is a separate argument even when the workspace contains spaces.
        prefixes = {Path.home(): "/home/builder", ROOT: "/workspace/rust"}
        if env.get("CARGO_HOME"):
            prefixes[Path(env["CARGO_HOME"])] = "/cargo"
        env["CARGO_ENCODED_RUSTFLAGS"] = "\x1f".join(
            f"--remap-path-prefix={path}={replacement}" for path, replacement in prefixes.items()
        )
    return subprocess.run(["cargo", *args], check=True, cwd=ROOT, env=env, stdout=subprocess.PIPE if capture else None).stdout


def check_paths(data):
    normalized = data.lower()
    for path in (Path.home(), ROOT):
        for prefix in (str(path), path.as_posix()):
            for encoding in ("utf-8", "utf-16-le"):
                if prefix.encode(encoding).lower() in normalized:
                    raise RuntimeError("Local build paths found in package")


def notices():
    metadata = json.loads(cargo("metadata", "--offline", "--locked", "--format-version", "1",
                                "--filter-platform", "x86_64-pc-windows-msvc", capture=True))
    seen = {}
    text = [f"MW2 Control {VERSION} • Dependency notices", ""]
    for pkg in sorted(metadata["packages"], key=lambda p: p["name"]):
        if not pkg["source"]:
            continue
        folder = Path(pkg["manifest_path"]).parent
        files = [f for f in folder.iterdir() if f.name.lower().startswith(("license", "licence", "copying", "notice", "copyright"))]
        if pkg["name"] == "epaint_default_fonts":
            files.extend(folder.rglob("*.txt"))
        refs = []
        for f in sorted(files):
            if f.is_file() and not f.is_symlink() and f.stat().st_size < 256 * 1024:
                data = f.read_text(encoding="utf-8", errors="replace").strip()
                if data:
                    refs.append(str(seen.setdefault(data, len(seen) + 1)))
        text.append(f"{pkg['name']} {pkg['version']}   {pkg['license']}    {pkg['repository'] or ''}  [{', '.join(refs)}]")
    for content, key in seen.items():
        text.extend(("", f"----- {key} -----", content))
    return "\n".join(text).encode("utf-8")


def main():
    cargo("build", "--release", "--offline", "--locked", "-j", "5")
    OUT.mkdir(parents=True, exist_ok=True)
    exe = EXE.read_bytes()
    assert exe.startswith(b"MZ")
    files = {"MW2Control.exe": exe, "README.md": (ROOT/"README.md").read_bytes(),
             "RELEASE.md": (ROOT/"RELEASE.md").read_bytes(),
             "LICENSE": (REPO/"LICENSE").read_bytes(), "NOTICE.txt": (REPO/"NOTICE.txt").read_bytes(),
             "THIRD-PARTY.txt": notices()}
    files["SHA256SUMS.txt"] = "".join(f"{sha256(data).hexdigest()}  {name}\n" for name, data in files.items()).encode()
    for name, data in files.items():
        check_paths(data)
        (OUT/name).write_bytes(data)
    with zipfile.ZipFile(OUT/(ARCHIVE+".zip"), "w", compression=zipfile.ZIP_DEFLATED) as z:
        for name, data in files.items():
            z.writestr(name, data)
    with zipfile.ZipFile(OUT/(ARCHIVE+".zip")) as z:
        assert z.testzip() is None and z.read("MW2Control.exe")==exe
    include = [REPO/"src"/"Mark.ico", REPO/"src"/"Catalogue.tsv", REPO/"LICENSE", REPO/"NOTICE.txt",
               ROOT/"RELEASE.md", ROOT/"README.md", ROOT/"Cargo.toml", ROOT/"Cargo.lock", ROOT/"build.rs", ROOT/"package.py",
               ROOT/".gitignore", *sorted((ROOT/"src").glob("*.rs"))]
    with zipfile.ZipFile(OUT/f"MW2-Control-v{VERSION}-source.zip", "w", compression=zipfile.ZIP_DEFLATED) as z:
        z.writestr("README.md", files["README.md"])
        for f in include:
            check_paths(f.read_bytes())
            z.write(f, f.relative_to(REPO))
    release_files = [OUT / (ARCHIVE+".zip"), OUT / f"MW2-Control-v{VERSION}-source.zip", OUT / "MW2Control.exe"]
    (OUT/"SHA256SUMS.txt").write_bytes("".join(
        f"{sha256(f.read_bytes()).hexdigest()}  {f.name}\n" for f in release_files).encode())
    print("Verified executable", len(exe), sha256(exe).hexdigest())


if __name__ == "__main__":
    main()
