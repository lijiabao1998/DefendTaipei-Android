#!/usr/bin/env python3
"""Compare two published builds on one fresh emulator, using the live capture UI."""
from __future__ import annotations

import argparse
import hashlib
import importlib.util
import json
from pathlib import Path
import re
import statistics
import subprocess

SCRIPTS = Path(__file__).resolve().parent
SPEC = importlib.util.spec_from_file_location('perf', SCRIPTS / 'emulator-performance-smoke.py')
perf = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(perf)
audio = perf.audio
VIEWPORT = (390, 844)
SAVE = SCRIPTS.parent / 'game/tests/fixtures/android-performance-save.json'


def prepare(apk: Path, save: bytes) -> None:
    audio.adb('shell', 'am', 'force-stop', audio.PKG)
    # Alternating revisions includes a downgrade of a debuggable, same-signer APK.
    if 'Success' not in audio.adb('install', '-r', '-d', str(apk)):
        raise RuntimeError(f'Installation failed for {apk.name}')
    audio.adb('shell', 'am', 'force-stop', audio.PKG)
    audio.adb('shell', 'run-as', audio.PKG, 'mkdir', '-p', 'files')
    settings = {'version': 1, 'language': 'en', 'day_hours': 4, 'performance': perf.EXPECTED_PREFERENCES}
    for name, raw in [(audio.SAVE, save), (audio.PREFS, json.dumps(settings).encode())]:
        command = f"run-as {audio.PKG} sh -c 'cat > files/{name}'"
        subprocess.run(['adb', 'shell', '-T', command], input=raw, check=True, timeout=60)
        assert audio.raw_private(name) == raw, f'Could not restore {name}'


def capture(apk: Path, out: Path, save: bytes) -> dict:
    out.mkdir()
    prepare(apk, save)
    try:
        audio.launch()
        audio.wait_log(r'DTUI flow=Title ', timeout=180)
        audio.wait_log(r'DTLOADING done job=Boot ', timeout=180)
        perf.wait_resolution(VIEWPORT)
        perf.tap_point(195, 599, r'DTUI action=Continue')
        audio.wait_log(r'DTUI flow=Playing ')
        audio.wait_log(r'DTLOADING done job=Continue failed=false')
        audio.wait_lifted()
        layout = perf.open_performance(perf.pause_settings(), 1)
        audio.tap(layout['capture'], r'DTSETTINGS action=capture_start')
        audio.wait_log(r'DTPERFORMANCE capture=waiting')
        perf.close_and_resume(layout)
        audio.wait_log(r'DTPERFORMANCE capture=recording', timeout=120)
        audio.screenshot(out, 'live', VIEWPORT)
        audio.wait_log(r'DTPERFORMANCE capture=complete ', timeout=240)
        audio.wait_log(r'DTPERFORMANCE report_saved=')
        raw = audio.raw_private(perf.REPORT)
        (out / perf.REPORT).write_bytes(raw)
        report = json.loads(raw)
        perf.validate_live_report(report, VIEWPORT)
        assert report['build_revision'].startswith(apk.stem.split('-')[-1]), apk.name
        print(apk.stem, report['summary'], flush=True)
        return report
    finally:
        audio.adb('shell', 'am', 'force-stop', audio.PKG)
        (out / 'logcat.txt').write_text(audio.adb('logcat', '-d'), encoding='utf-8')


def compare(reports: list[dict]) -> dict:
    first, second, third, fourth = reports
    assert first['build_revision'] == fourth['build_revision']
    assert second['build_revision'] == third['build_revision']
    assert first['build_revision'] != second['build_revision']
    for report in reports:
        assert report['interruptions'] == 0 and report['gpu'], 'Interrupted or unknown renderer'
        assert report['preferences_start'] == perf.EXPECTED_PREFERENCES
        for key in ('gpu', 'render_dimensions_start', 'render_dimensions_end', 'preferences_start'):
            assert first[key] == report[key], f'Incomparable {key}'
    # Give each 60-second run equal weight, including both orderings.
    result = {'gpu': first['gpu'], 'dimensions': first['render_dimensions_start']}
    for name, pair in [('baseline', [first, fourth]), ('candidate', [second, third])]:
        result[name] = {
            'revision': pair[0]['build_revision'],
            'rounds': [r['summary'] for r in pair],
            'mean_fps': statistics.mean(r['summary']['fps'] for r in pair),
        }
    result['fps_change_percent'] = 100 * (result['candidate']['mean_fps'] / result['baseline']['mean_fps'] - 1)
    return result


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('baseline', type=Path)
    parser.add_argument('candidate', type=Path)
    parser.add_argument('--out', required=True, type=Path)
    args = parser.parse_args()
    if audio.adb('shell', 'getprop', 'ro.kernel.qemu') != '1':
        raise RuntimeError('A disposable Android emulator is required')
    if audio.adb('shell', 'pm', 'list', 'packages', audio.PKG):
        raise RuntimeError('Use a clean emulator without an existing game installation')
    for path in (args.baseline, args.candidate):
        if not re.fullmatch(r'build-\d+-[0-9a-f]{7,40}\.apk', path.name) or not path.is_file():
            raise ValueError(f'Expected a release tag as the APK filename, got {path}')
    save = SAVE.read_bytes()
    args.out.mkdir(parents=True)
    audio.adb('shell', 'wm', 'size', '390x844')
    audio.adb('shell', 'wm', 'density', '160')
    audio.adb('shell', 'settings', 'put', 'system', 'accelerometer_rotation', '0')
    perf.rotate(False)
    # Dismiss the first-use Android fullscreen tutorial on the fresh test image.
    audio.adb('shell', 'settings', 'put', 'secure', 'immersive_mode_confirmations', 'confirmed')
    order = [args.baseline, args.candidate, args.candidate, args.baseline]
    reports = [capture(apk, args.out / f'{i}-{apk.stem}', save) for i, apk in enumerate(order, 1)]
    result = compare(reports)
    result['save_sha256'] = hashlib.sha256(save).hexdigest()
    (args.out / 'comparison.json').write_text(json.dumps(result, indent=2, allow_nan=False) + '\n')
    print(f"Same-emulator mean FPS change {result['fps_change_percent']:+.1f}%")


if __name__ == '__main__':
    main()
