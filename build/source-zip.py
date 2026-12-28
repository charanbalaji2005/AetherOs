#!/usr/bin/env python3
"""Pack the project's source code: source-zip.py OUT.zip. Leaves out build results and refuses to pack a secret key."""
import sys, time, zipfile
from pathlib import Path
TOP = Path(__file__).resolve().parent.parent; SKIP = {"out", "target", ".git", "__pycache__", "node_modules", ".next"}
with zipfile.ZipFile(sys.argv[1], "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
    for p in sorted(TOP.rglob("*")):
        r = p.relative_to(TOP)
        if SKIP & set(r.parts) or not p.is_file(): continue
        b = p.read_bytes()
        if p.suffix == ".key" or b"PRIVATE KEY" in b and p.suffix in (".pem", ".key", ""): sys.exit(f"{r} looks like a secret key: not packed")
        i = zipfile.ZipInfo(f"BlackBox-OS/{r}", time.gmtime(p.stat().st_mtime)[:6]); i.external_attr = (0o100755 if p.stat().st_mode & 0o100 else 0o100644) << 16; i.compress_type = zipfile.ZIP_DEFLATED
        z.writestr(i, b)
