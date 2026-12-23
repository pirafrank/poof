#!/usr/bin/env python3
"""Assemble a complete release without silently overwriting duplicate filenames."""

import argparse
import hashlib
import json
from pathlib import Path
import shutil


HASH_CHUNK_SIZE = 65536


def sha256(path):
    """Return the SHA-256 digest of a file."""
    digest = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(HASH_CHUNK_SIZE), b""):
            digest.update(chunk)
    return digest.hexdigest()


def finalize(source, destination, version, matrix):
    """Assemble release assets and write their checksums."""
    destination.mkdir(parents=True, exist_ok=False)
    expected = {"poof.1"}
    records = []
    for entry in matrix["include"]:
        target = entry["target"]
        base = f"poof-{version}-{target}"
        archive_name = base + ".tar.gz"
        record_name = base + ".build-environment.json"
        expected.update((archive_name, base + ".spdx.json", record_name))
        records.append((target, archive_name, record_name))
    files = list(source.rglob("*"))
    files = [path for path in files if path.is_file()]
    names = [path.name for path in files]
    if len(names) != len(set(names)) or set(names) != expected:
        raise ValueError(
            f"Release assets differ: missing={expected - set(names)}, "
            f"unexpected={set(names) - expected}; filenames must be unique"
        )
    for path in files:
        shutil.copyfile(path, destination / path.name)
    for target, archive_name, record_name in records:
        record_path = destination / record_name
        record = json.loads(record_path.read_text(encoding="utf-8"))
        artifact = record["artifact"]
        if artifact["name"] != archive_name or artifact["target"] != target:
            raise ValueError(f"Build record does not match expected target/archive: {record_path}")
        archive = destination / archive_name
        if (
            artifact["sha256"] != sha256(archive)
            or artifact["size_bytes"] != archive.stat().st_size
        ):
            raise ValueError(f"Build record does not match archive: {record_path}")
    manifest = destination / f"poof-{version}-checksums.txt"
    manifest.write_text(
        "".join(f"{sha256(destination / name)}  {name}\n" for name in sorted(expected)),
        encoding="utf-8",
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source", type=Path, required=True)
    parser.add_argument("--destination", type=Path, required=True)
    parser.add_argument("--version", required=True)
    parser.add_argument("--matrix", required=True)
    args = parser.parse_args()
    finalize(args.source, args.destination, args.version, json.loads(args.matrix))
