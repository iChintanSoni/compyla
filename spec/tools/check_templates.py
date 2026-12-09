"""Checks that every committed template package is what its generating script writes (#112).
Standard library only:

    python3 -I spec/tools/check_templates.py

It runs spec/tools/make_templates.py and crates/compyla-pptx/house/make_house.py into a temporary
directory and compares the output with the files in the working tree. It also fails on a
package-like file that no generator writes, and on a template or font a fixture's case.json names
that no generator writes, which is how a hand-made template would show up. To fix a difference,
edit the generator, regenerate with the commands in each script's docstring, and commit both.

A package matches when its bytes match, or when only its DEFLATE streams differ: every other byte
is the same except the compressed sizes and offsets that follow from them, and every entry
decompresses to the same data. zlib builds (stock zlib against zlib-ng) can compress the same data
differently, and that alone isn't drift.
"""

import importlib.util
import io
import json
import sys
import tempfile
import zipfile
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent.parent
CONFORMANCE = REPO / "spec" / "conformance"
HOUSE = REPO / "crates" / "compyla-pptx" / "house"

# The extensions of files a generator writes: Office packages, their templates and macro-enabled
# variants, and fonts. Other fixture assets (images) are committed as they are; a case.json that
# names a template or font is checked whatever its extension.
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


def masked(record, *fields):
    """`record` with each (offset, length) field zeroed."""
    record = bytearray(record)
    for offset, length in fields:
        record[offset:offset + length] = bytes(length)
    return bytes(record)


def normalized(data):
    """Every byte of a package except its DEFLATE streams and the fields that follow from their
    lengths (compressed sizes, offsets), with each entry's decompressed data in their place; or None
    when `data` isn't a zip laid out contiguously, entry after entry, then the central directory and
    its end record, with nothing between or after them."""
    try:
        with zipfile.ZipFile(io.BytesIO(data)) as archive:
            infos = archive.infolist()
            contents = [archive.read(i) for i in infos]
    except zipfile.BadZipFile:
        return None
    end = data.rfind(b"PK\x05\x06")
    if end < 0 or len(data) < end + 22:
        return None
    if len(data) != end + 22 + int.from_bytes(data[end + 20:end + 22], "little"):
        return None
    directory = int.from_bytes(data[end + 16:end + 20], "little")
    parts, position = [], 0
    for info, content in zip(infos, contents):
        if info.header_offset != position or info.flag_bits & 0x08:
            return None
        names = int.from_bytes(data[position + 26:position + 28], "little")
        extras = int.from_bytes(data[position + 28:position + 30], "little")
        header = data[position:position + 30 + names + extras]
        parts += [masked(header, (18, 4)), content]
        position += len(header) + info.compress_size
    if position != directory:
        return None
    records = []
    while position < end:
        lengths = [int.from_bytes(data[position + o:position + o + 2], "little") for o in (28, 30, 32)]
        size = 46 + sum(lengths)
        records.append(masked(data[position:position + size], (20, 4), (42, 4)))
        position += size
    if position != end:
        return None
    return parts + records + [masked(data[end:], (16, 4))]


def same(ours, theirs):
    if ours == theirs:
        return True
    a = normalized(ours)
    return a is not None and a == normalized(theirs)


def named_by_cases():
    """(fixture-relative path, case.json) for every template and font a case.json names."""
    for case in sorted(CONFORMANCE.glob("*/*/case.json")):
        data = json.loads(case.read_text())
        names = [data["template"]] if isinstance(data.get("template"), str) else []
        stack = [data.get("fonts", {})]
        while stack:
            value = stack.pop()
            if isinstance(value, dict):
                stack.extend(value.values())
            elif isinstance(value, list):
                stack.extend(value)
            elif isinstance(value, str):
                names.append(value)
        for name in names:
            yield (case.parent / name).relative_to(CONFORMANCE), case.relative_to(REPO)


def compare(problems, label, generated_root, ours_root, written, script):
    for rel in sorted(written):
        ours = ours_root / rel
        if not ours.is_file():
            problems.append(f"{label}/{rel}: generated but not committed")
        elif not same(ours.read_bytes(), (generated_root / rel).read_bytes()):
            problems.append(f"{label}/{rel}: differs from what {script} writes")
    present = {p for p in files(ours_root) if p.suffix.lower() in GENERATED}
    for rel in sorted(present - written):
        problems.append(f"{label}/{rel}: present, but no generator writes it")


def main():
    problems = []
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)

        conformance = tmp / "conformance"
        load(REPO / "spec" / "tools" / "make_templates.py").main(conformance)
        written = files(conformance)
        compare(problems, "spec/conformance", conformance, CONFORMANCE, written, "make_templates.py")
        for rel, case in named_by_cases():
            if rel not in written:
                problems.append(f"spec/conformance/{rel}: named by {case}, but no generator writes it")

        house = tmp / "house"
        house.mkdir()
        load(HOUSE / "make_house.py").main(house / "house.potx")
        house_written = files(house)
        compare(problems, "crates/compyla-pptx/house", house, HOUSE, house_written, "make_house.py")

    for problem in problems:
        print(f"error: {problem}", file=sys.stderr)
    if problems:
        print("Template packages come from their generators: edit the script, regenerate, and commit both.",
              file=sys.stderr)
        return 1
    print(f"templates: {len(written) + len(house_written)} generated files match")
    return 0


if __name__ == "__main__":
    sys.exit(main())
