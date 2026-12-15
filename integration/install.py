#!/usr/bin/env python3
"""Install v0.4 fixtures into a clean, exactly pinned Unyt development checkout."""
import argparse
import os
from pathlib import Path
import subprocess
import tempfile

PIN = "5df508cf45b305ff94bf37577b9fc22d78cdf913"
LIBRARY_PIN = "b1b5b60cf1f917b8871d283f1832897b77ef3e47"
ROOT = Path(__file__).resolve().parents[1]
NAME = "liquidity_commitment_facility"


def git(directory, *args):
    return subprocess.check_output(["git", "-C", str(directory), *args], text=True).strip()


def verify_checkout(app):
    if git(app, "rev-parse", "HEAD") != PIN:
        raise ValueError(f"expected Unyt commit {PIN}")
    sub = app / "smart_agreement_library"
    if not sub.is_dir() or not (sub / ".git").exists():
        raise ValueError("initialise the upstream library submodule first")
    if git(sub, "rev-parse", "HEAD") != LIBRARY_PIN:
        raise ValueError(f"expected smart_agreement_library commit {LIBRARY_PIN}")
    if git(app, "status", "--porcelain", "--untracked-files=all") or git(sub, "status", "--porcelain", "--untracked-files=all"):
        raise ValueError("checkout and library submodule must be clean; use a fresh development checkout")


def plan_writes(app):
    library = app / "smart_agreement_library/library"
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
            if NAME.encode() in prior:
                raise ValueError(f"ambiguous existing module declaration: {mod}")
            writes[mod] = prior.rstrip(b"\n") + b"\n" + declaration + b"\n"
    for target, data in writes.items():
        if not target.resolve().is_relative_to(app.resolve()) or target.is_symlink():
            raise ValueError(f"unsafe target path: {target}")
        if target.name != "mod.rs" and target.exists() and target.read_bytes() != data:
            raise ValueError(f"conflicting file; use a fresh checkout: {target}")
    return writes


def replace_file(target, data, mode):
    fd, temp = tempfile.mkstemp(prefix=".facility-install-", dir=target.parent)
    try:
        with os.fdopen(fd, "wb") as handle:
            handle.write(data)
            handle.flush()
            os.fsync(handle.fileno())
        os.chmod(temp, mode)
        os.replace(temp, target)
    finally:
        if os.path.exists(temp):
            os.unlink(temp)


def apply_writes(writes):
    # Per-file atomic replacement with in-process rollback. Not crash-atomic
    # across multiple files. Run only in an exclusive, disposable checkout.
    snapshots = {p: (p.read_bytes(), p.stat().st_mode & 0o777) if p.exists() else None for p in writes}
    changed = []
    created_dirs = []
    try:
        for target, data in writes.items():
            prior = snapshots[target]
            if prior is not None and prior[0] == data:
                continue
            missing = []
            parent = target.parent
            while not parent.exists():
                missing.append(parent)
                parent = parent.parent
            for directory in reversed(missing):
                directory.mkdir()
                created_dirs.append(directory)
            replace_file(target, data, prior[1] if prior is not None else 0o644)
            changed.append(target)
    except Exception:
        rollback_errors = []
        for target in reversed(changed):
            try:
                prior = snapshots[target]
                if prior is None:
                    target.unlink()
                else:
                    replace_file(target, *prior)
            except OSError as exc:
                rollback_errors.append(str(exc))
        for directory in reversed(created_dirs):
            try:
                directory.rmdir()
            except OSError as exc:
                rollback_errors.append(str(exc))
        if rollback_errors:
            raise RuntimeError("installation failed and rollback incomplete: " + "; ".join(rollback_errors))
        raise


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("app", type=Path)
    parser.add_argument("--check", action="store_true", help="Verify pins, clean checkout and proposed writes without modifying files")
    args = parser.parse_args()
    app = args.app.resolve()
    try:
        verify_checkout(app)
        writes = plan_writes(app)
        if args.check:
            print(f"Checkout and {len(writes)} proposed writes verified; no changes made.")
            return
        apply_writes(writes)
        print("Installed fixtures. Run native tests, then the full-arc test; nothing has been deployed.")
    except (ValueError, OSError, subprocess.CalledProcessError, RuntimeError) as exc:
        parser.exit(2, f"install refused: {exc}\n")


if __name__ == "__main__":
    main()
