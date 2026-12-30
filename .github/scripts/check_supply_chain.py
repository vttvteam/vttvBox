"""HU-132: excepción de CI para zbus. Retirar junto con AD-180."""

import subprocess
import tempfile
import tomllib
from datetime import date, datetime, timedelta, timezone
from pathlib import Path

ADVISORY = "RUSTSEC-2026-0724"
REVIEWED = date(2026, 12, 27)
EXPIRES = REVIEWED + timedelta(days=30)


def check_exception(today, versions):
    if not REVIEWED <= today < EXPIRES or versions != {"5.19.0", "6.9.0"}:
        raise SystemExit(f"::error::Revisar o retirar {ADVISORY} (AD-180). Vence {EXPIRES} UTC.")
    print(f"::warning::{ADVISORY} sigue abierto en zbus 5.19.0. Vence {EXPIRES} UTC.", flush=True)


def main():
    packages = tomllib.loads(Path("Cargo.lock").read_text(encoding="utf-8"))["package"]
    versions = {p["version"] for p in packages if p["name"] == "zbus"}
    check_exception(datetime.now(timezone.utc).date(), versions)
    subprocess.run(["cargo", "audit", "--ignore", ADVISORY], check=True)

    # Conservar la política local y añadir la excepción solo a esta ejecución.
    policy = Path("deny.toml").read_text(encoding="utf-8")
    marker = "[advisories]"
    before, _, after = policy.partition(marker)
    if not after or "ignore = [" not in after.split("\n[", 1)[0]:
        raise SystemExit("Revisar la configuración de advisories en deny.toml")
    extra = f'ignore = [\n    {{ id = "{ADVISORY}", reason = "AD-180" }},'
    with tempfile.TemporaryDirectory() as directory:
        config = Path(directory) / "deny.toml"
        config.write_text(before + marker + after.replace("ignore = [", extra, 1), encoding="utf-8")
        subprocess.run(["cargo", "deny", "--config", str(config), "check",
                        "advisories", "bans", "sources"], check=True)


if __name__ == "__main__":
    main()
