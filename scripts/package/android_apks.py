"""Build asset-only APKs for the base app and check the installed asset tree."""

from __future__ import annotations

import argparse
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import zipfile

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from scripts.package import package_asset_guard as guard


def asset_groups(files: dict[str, guard.SourceFile]):
    # Leave space for ZIP headers, alignment, the manifest and signatures.
    # Keep each APK below the signed 32-bit offset limit of packaging tools.
    limit = 1536 * 1024 * 1024
    group = []
    size = 0
    for name, source in sorted(files.items()):
        if source.size > limit:
            raise guard.AssetContractError(f"{name} exceeds the single asset APK budget of {limit} bytes")
        if size + source.size > limit or len(group) >= 50000:
            yield group
            group = []
            size = 0
        group.append((name, source.source))
        size += source.size
    if group:
        yield group


def signer(tool: Path, apk: Path) -> str:
    report = subprocess.check_output([tool, "verify", "--print-certs", apk], text=True)
    return next(line for line in report.splitlines() if "certificate SHA-256 digest:" in line)


def build_split(args, tools: Path, output: Path, index: int, group, certificate: str | None):
    manifest = output / "AndroidManifest.xml"
    manifest.write_text(f'''<manifest xmlns:android="http://schemas.android.com/apk/res/android"
    package="{args.app_id}" split="config.assets{index}" android:versionCode="{args.version_code}">
    <application android:hasCode="false" />
</manifest>
''')
    raw = output / "raw.apk"
    apk = output / f"assets-{index:03}.apk"
    subprocess.run([
        tools / "aapt2", "link", "-o", raw, "--manifest", manifest,
        "-I", args.sdk / "platforms" / f"android-{args.compile_sdk}" / "android.jar",
        "--min-sdk-version", args.min_sdk, "--target-sdk-version", args.target_sdk,
    ], check=True)
    with zipfile.ZipFile(raw, "a", allowZip64=False) as archive:
        for name, path in group:
            media = path.suffix.lower() in {".png", ".webp", ".jpg", ".ogg", ".mp3", ".flac"}
            archive.write(path, "assets/" + name, zipfile.ZIP_STORED if media else zipfile.ZIP_DEFLATED)
    aligned = output / "aligned.apk" if certificate else apk
    subprocess.run([tools / "zipalign", "4", raw, aligned], check=True)
    raw.unlink()
    if certificate:
        home = Path(os.environ.get("ANDROID_USER_HOME", Path.home() / ".android"))
        subprocess.run([
            tools / "apksigner", "sign", "--ks", home / "debug.keystore",
            "--ks-key-alias", "androiddebugkey", "--ks-pass", "pass:android",
            "--key-pass", "pass:android", "--v4-signing-enabled", "false",
            "--out", apk, aligned,
        ], check=True)
        aligned.unlink()
        if signer(tools / "apksigner", apk) != certificate:
            raise guard.AssetContractError(f"{apk} and the base APK have different signing certificates")
    print(f"{apk.name}: {len(group)} assets, {apk.stat().st_size / 2**20:.1f} MiB", flush=True)
    return apk


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("repo", "sdk", "base", "output"):
        parser.add_argument("--" + name, type=Path, required=True)
    for name in ("compile-sdk", "min-sdk", "target-sdk", "app-id", "version-code"):
        parser.add_argument("--" + name, required=True)
    parser.add_argument("--build-type", choices=("debug", "release"), required=True)
    args = parser.parse_args()
    tools = max(
        (p for p in (args.sdk / "build-tools").iterdir() if re.fullmatch(r"\d+\.\d+\.\d+", p.name)),
        key=lambda p: tuple(map(int, p.name.split("."))),
    )
    certificate = signer(tools / "apksigner", args.base) if args.build_type == "debug" else None
    contract, files = guard.build_contract(args.repo, "android")
    args.output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=args.output) as tmp:
        staging = Path(tmp)
        base = staging / "base.apk"
        shutil.copyfile(args.base, base)
        splits = [
            build_split(args, tools, staging, index, group, certificate)
            for index, group in enumerate(asset_groups(files))
        ]
        guard.audit_zip(contract, base, "assets/", splits=splits)
        guard.write_json_atomic(staging / "asset-contract.android.json", contract.as_json())
        guard.write_hash_manifest(staging / "asset-contract.android.sha256", contract)
        # A smaller publication can need fewer splits. Do not install stale ones.
        old = set(args.output.glob("assets-*.apk"))
        for product in (base, *splits, *staging.glob("asset-contract.*")):
            destination = args.output / product.name
            product.replace(destination)
            old.discard(destination)
        for obsolete in old:
            obsolete.unlink()
    print(f"APK set matches asset contract: {len(files)} files in {len(splits)} asset splits")


if __name__ == "__main__":
    try:
        main()
    except guard.AssetContractError as error:
        raise SystemExit(f"Android package failed: {error}")
