"""Compare RC1 and RC2 Meson output trees and verify the blobs in each DLL."""
import hashlib
import json
from pathlib import Path
import struct
import sys


def targets(blob):
    magic, version, start, size = struct.unpack_from("<IHHQ", blob)
    if magic != 0xBA55ED50 or version != 1 or start != 16 or start + size != len(blob):
        raise ValueError("Unexpected CUDA fatbin header")
    result = {}
    while start < len(blob):
        kind, _, header, length = struct.unpack_from("<HHIQ", blob, start)
        cc = struct.unpack_from("<I", blob, start + 28)[0]
        end = start + header + length
        if kind not in (1, 2) or header < 32 or not length or end > len(blob):
            raise ValueError("Invalid CUDA image")
        payload = blob[start + header:end]
        if kind == 2 and not payload.startswith(b"\x7fELF"):
            raise ValueError("Missing cubin ELF header")
        key = ("sm_" if kind == 2 else "compute_") + str(cc)
        if key in result:
            raise ValueError(f"Duplicate target {key}")
        result[key] = hashlib.sha256(payload).hexdigest()
        start = end
    return result


def inspect(root):
    dll = (root / "src/libvmaf.dll").read_bytes()
    images = {}
    for file in root.rglob("*.fatbin"):
        blob = file.read_bytes()
        if blob not in dll or file.name in images:
            raise ValueError(f"Missing or ambiguous kernel in DLL: {file}")
        images[file.name] = targets(blob)
    return images


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit("Usage: check-vmaf-targets.py RC1_BUILD_DIR RC2_BUILD_DIR")
    old, new = (inspect(Path(arg)) for arg in sys.argv[1:])
    if len(old) != 7 or old.keys() != new.keys():
        sys.exit("Expected seven matching CUDA kernels")
    report = {}
    for name, images in new.items():
        if set(images) != {"sm_89", "sm_120", "compute_89"}:
            sys.exit(f"Unexpected targets in {name}")
        if old[name] != {"sm_89": images["sm_89"]}:
            sys.exit(f"RTX 40 binary changed in {name}")
        report[name] = {"rc1": old[name], "rc2": images}
    Path("targets.json").write_text(json.dumps(report, indent=2), encoding="utf8")
    print("Verified all seven kernels and matching sm_89 payloads.")
