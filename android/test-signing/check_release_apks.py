#!/usr/bin/env python3
"""Check the APK artifacts of one CI run before they are published as a release.

The release job downloads the artifacts that the android and emulator jobs of the
same run uploaded, so they were built from that run's commit. This check confirms
each one is the file CI signed and verified: its signature report names the
expected public development signer, and the APK packages exactly the one native
library for its ABI.

Usage: check_release_apks.py CERTIFICATE_SHA256_FILE ARM64_DIR X86_64_DIR
"""

from __future__ import annotations

import hashlib
from pathlib import Path
import sys
import zipfile

LIBRARY = 'libdefend_taipei_android.so'
ABIS = {'arm64': 'arm64-v8a', 'x86_64': 'x86_64'}
REPORT_PREFIX = 'APK development signer verified: '


def check_apk(folder: Path, abi: str, expected_signer: str) -> str:
    """Return the APK's SHA-256 after checking its signature report and native library."""
    apk = folder / f'DefendTaipei-{abi}-debug.apk'
    report = folder / f'apk-test-signature-{abi}.txt'
    if not apk.is_file() or not report.is_file():
        raise ValueError(f'{abi}: missing {apk.name} or {report.name}')
    lines = [line.strip() for line in report.read_text(encoding='utf-8').splitlines() if line.strip()]
    if lines != [REPORT_PREFIX + expected_signer]:
        raise ValueError(f'{abi}: signature report does not name the expected signer: {lines}')
    try:
        with zipfile.ZipFile(apk) as archive:
            names = archive.namelist()
            broken = archive.testzip()
    except zipfile.BadZipFile as error:
        raise ValueError(f'{abi}: not a readable APK: {error}') from error
    if broken is not None:
        raise ValueError(f'{abi}: corrupt entry {broken}')
    if 'AndroidManifest.xml' not in names:
        raise ValueError(f'{abi}: no AndroidManifest.xml')
    libraries = sorted(name for name in names if name.startswith('lib/'))
    if libraries != [f'lib/{ABIS[abi]}/{LIBRARY}']:
        raise ValueError(f'{abi}: expected only lib/{ABIS[abi]}/{LIBRARY}, found {libraries}')
    return hashlib.sha256(apk.read_bytes()).hexdigest()


def main(argv: list[str]) -> int:
    if len(argv) != 3:
        print(__doc__.strip().splitlines()[-1], file=sys.stderr)
        return 2
    expected = Path(argv[0]).read_text(encoding='utf-8').strip()
    try:
        for abi, folder in zip(ABIS, argv[1:]):
            print(abi, check_apk(Path(folder), abi, expected))
    except ValueError as error:
        print(error, file=sys.stderr)
        return 1
    return 0


if __name__ == '__main__':
    raise SystemExit(main(sys.argv[1:]))
