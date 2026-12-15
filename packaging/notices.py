"""Collect package attribution and bundled license files for the current host."""
import json
import subprocess
from pathlib import Path

host = next(line.split()[1] for line in subprocess.check_output(
    ["rustc", "-vV"], text=True).splitlines() if line.startswith("host:"))
meta = json.loads(subprocess.check_output([
    "cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", host
]))
with Path("THIRD-PARTY.txt").open("w", encoding="utf-8") as output:
    for package in meta["packages"]:
        if package["name"] == "velora":
            continue
        print(package["name"], package["version"], package["license"],
              package["repository"], file=output)
        for path in sorted(Path(package["manifest_path"]).parent.iterdir()):
            if path.is_file() and path.name.upper().startswith(
                    ("LICENSE", "LICENCE", "COPYING", "NOTICE", "COPYRIGHT")):
                print(path.read_text(encoding="utf-8", errors="replace"), file=output)
