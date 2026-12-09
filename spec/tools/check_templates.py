"""Checks that every committed template package is what its generating script writes (#112).
Standard library only:

    python3 -I spec/tools/check_templates.py

It runs spec/tools/make_templates.py and crates/compyla-pptx/house/make_house.py into a temporary
directory and compares the output with the committed files byte for byte. It also fails on a
package-like file that no generator writes, which is how a hand-made template would show up. To fix
a difference, edit the generator, regenerate with the commands in each script's docstring, and
commit both.
"""

import importlib.util
import sys
import tempfile
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent.parent
CONFORMANCE = REPO / "spec" / "conformance"
HOUSE = REPO / "crates" / "compyla-pptx" / "house"

# The extensions of files a generator writes: Office packages, their templates and macro-enabled
# variants, and fonts. Other fixture assets (images) are committed as they are.
GENERATED = {
    ".docx", ".docm", ".dotx", ".dotm",
    ".pptx", ".pptm", ".potx", ".potm",
    ".xlsx", ".xlsm", ".xltx", ".xltm",
    ".ttf", ".otf",
}


def load(path):
    spec = importlib.util.spec_from_file_location(path.stem, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def files(root):
    return {p.relative_to(root) for p in root.rglob("*") if p.is_file()}


def main():
    problems = []
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)

        generated = tmp / "conformance"
        load(REPO / "spec" / "tools" / "make_templates.py").main(generated)
        written = files(generated)
        committed = {p for p in files(CONFORMANCE) if p.suffix.lower() in GENERATED}
        for rel in sorted(written):
            ours = CONFORMANCE / rel
            if not ours.is_file():
                problems.append(f"spec/conformance/{rel}: generated but not committed")
            elif ours.read_bytes() != (generated / rel).read_bytes():
                problems.append(f"spec/conformance/{rel}: differs from what make_templates.py writes")
        for rel in sorted(committed - written):
            problems.append(f"spec/conformance/{rel}: committed but no generator writes it")

        house = tmp / "house.potx"
        load(HOUSE / "make_house.py").main(house)
        if (HOUSE / "house.potx").read_bytes() != house.read_bytes():
            problems.append("crates/compyla-pptx/house/house.potx: differs from what make_house.py writes")
        for path in sorted(HOUSE.iterdir()):
            if path.suffix.lower() in GENERATED and path.name != "house.potx":
                problems.append(f"crates/compyla-pptx/house/{path.name}: committed but no generator writes it")

    for problem in problems:
        print(f"error: {problem}", file=sys.stderr)
    if problems:
        print("Template packages come from their generators: edit the script, regenerate, and commit both.",
              file=sys.stderr)
        return 1
    print(f"templates: {len(written) + 1} generated files match")
    return 0


if __name__ == "__main__":
    sys.exit(main())
