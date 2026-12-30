"""Build or check one reproducible, unsigned example from a trusted checkout."""
import argparse
import hashlib
import io
import json
import os
from pathlib import Path
from zipfile import ZIP_STORED, ZipFile, ZipInfo

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
NAME = "mesh-sundial"
VERSION = "1.0.0"
PROGRAM = NAME + ".pyz"
SOURCE_COMMIT = "e176c030642ea0c9ccd2ea4fda5d128d73c0d1ba"
SOURCE_SHA256 = "cdeb0d91da46bc9a7210a11b637cbbb67ba53564500c728fadfee3627f21269e"


def digest(data):
    return hashlib.sha256(data).hexdigest()


def archive(parts):
    output = io.BytesIO()
    with ZipFile(output, "w", compression=ZIP_STORED) as package:
        for name, data in sorted(parts.items()):
            info = ZipInfo(name, (1980, 1, 1, 0, 0, 0))
            info.create_system = 3
            info.external_attr = 0o100600 << 16
            package.writestr(info, data)
    return output.getvalue()


def example():
    guide = (ROOT / "docs/modules.md").read_bytes()
    main = guide.split(b"```python\n", 1)[1].split(b"```\n", 1)[0]
    if digest(main) != SOURCE_SHA256:
        raise ValueError("review the example in docs/modules.md before updating this build")
    inner = {"__main__.py": main, "module.json": (HERE / "module.json").read_bytes(),
             "display.json": (HERE / "display.json").read_bytes()}
    if json.loads(inner["module.json"]) != {"name": NAME, "version": VERSION}:
        raise ValueError("module name or version differs")
    if max(map(len, inner.values())) > 2048:
        raise ValueError("example member exceeds 2048 bytes")
    parts = {PROGRAM: archive(inner), "GUIDE.md": (HERE / "GUIDE.md").read_bytes(),
             "LICENSE": (ROOT / "LICENSE").read_bytes(), "NOTICES": (HERE / "NOTICES").read_bytes()}

    def inventory(files):
        return {key: {"bytes": len(data), "sha256": digest(data)} for key, data in files.items()}

    manifest = {
        "format": "sundial-example/1", "signature": None, "release": 1,
        "name": NAME, "version": VERSION, "contract": "mesh.module/1", "data_schema": 1,
        "program_source": {"commit": SOURCE_COMMIT, "file": "docs/modules.md"},
        "files": inventory(parts), "program_members": inventory(inner),
    }
    parts["manifest.json"] = (json.dumps(manifest, sort_keys=True, indent=2) + "\n").encode()
    return archive(parts), parts[PROGRAM]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=("build", "check", "prepare"))
    parser.add_argument("package", type=Path)
    args = parser.parse_args()
    expected, program = example()
    os.umask(0o077)
    if args.action == "build":
        with args.package.open("xb") as sink:
            sink.write(expected)
    else:
        with args.package.open("rb") as source:
            if source.read(len(expected) + 1) != expected:
                raise ValueError("archive differs from this checkout's example")
    print("UNSIGNED example", NAME, VERSION, "SHA-256", digest(expected))
    print(PROGRAM, "SHA-256", digest(program))
    if args.action == "prepare":
        # Only the fixed example is written. Never extract paths from an input ZIP.
        root = Path.home() / NAME
        root.mkdir(mode=0o700)
        (root / "data").mkdir(mode=0o700)
        (root / "active").mkdir(mode=0o700)
        target = root / "active" / PROGRAM
        with target.open("xb") as sink:
            sink.write(program)
        print(target)


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, IndexError) as error:
        raise SystemExit(f"Cannot process this example: {error}") from error
