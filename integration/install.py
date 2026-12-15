#!/usr/bin/env python3
"""Install v0.3 fixtures into an exact Unyt development checkout without overwrites."""
import argparse
from pathlib import Path
import subprocess

PIN = "5df508cf45b305ff94bf37577b9fc22d78cdf913"
ROOT = Path(__file__).resolve().parents[1]
NAME = "liquidity_commitment_facility"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("app", type=Path)
    args = parser.parse_args()
    app = args.app.resolve()
    try:
        head = subprocess.check_output(["git", "-C", str(app), "rev-parse", "HEAD"], text=True).strip()
        if head != PIN:
            raise ValueError(f"wrong Unyt commit: {head}; expected {PIN}")
        library = app / "smart_agreement_library/library"
        if not library.is_dir():
            raise ValueError("initialise the upstream library submodule first")
        native = app / "crates/rave_engine/src/rhai_engine/tests"
        sweet = app / "sweettest/tests/lib_raves"
        src = ROOT / "library" / NAME
        writes = {}
        for f in src.rglob("*"):
            if f.is_file():
                writes[library / NAME / f.relative_to(src)] = f.read_bytes()
        for folder, sub, module in [(native, "rave_engine", "pub mod"), (sweet, "sweettest", "mod")]:
            mod = folder / "mod.rs"
            prior = mod.read_bytes()
            writes[folder / (NAME + ".rs")] = (ROOT / "integration" / sub / (NAME + ".rs")).read_bytes()
            declaration = f"{module} {NAME};".encode()
            if not any(line.strip() == declaration for line in prior.splitlines()):
                writes[mod] = prior.rstrip(b"\n") + b"\n" + declaration + b"\n"
        for target, data in writes.items():
            if target.name != "mod.rs" and target.exists() and target.read_bytes() != data:
                raise ValueError(f"conflicting file; back up and use a fresh checkout: {target}")
        for target, data in writes.items():
            target.parent.mkdir(parents=True, exist_ok=True)
            if not target.exists() or target.read_bytes() != data:
                target.write_bytes(data)
        print("Installed fixtures. Run native tests, then the full-arc test; nothing has been deployed.")
    except (ValueError, OSError, subprocess.CalledProcessError) as exc:
        parser.exit(2, f"install refused: {exc}\n")


if __name__ == "__main__":
    main()
