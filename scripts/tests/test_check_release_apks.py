"""Release APK gate regressions; builds tiny stand-in APKs, no SDK or device is required."""

import importlib.util
from pathlib import Path
import tempfile
import unittest
import zipfile

ROOT = Path(__file__).resolve().parents[2]
FIXTURE = ROOT / 'android' / 'test-signing'
SPEC = importlib.util.spec_from_file_location('check_release_apks', FIXTURE / 'check_release_apks.py')
release = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(release)
EXPECTED = (FIXTURE / 'certificate.sha256').read_text().strip()


def write_artifact(folder: Path, abi: str, libraries=None, signer=EXPECTED) -> None:
    folder.mkdir(parents=True, exist_ok=True)
    if libraries is None:
        libraries = [f'lib/{release.ABIS[abi]}/{release.LIBRARY}']
    with zipfile.ZipFile(folder / f'DefendTaipei-{abi}-debug.apk', 'w') as archive:
        archive.writestr('AndroidManifest.xml', b'manifest')
        for name in libraries:
            archive.writestr(name, b'library')
    (folder / f'apk-test-signature-{abi}.txt').write_text(release.REPORT_PREFIX + signer + '\n')


class ReleaseApkTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name)

    def tearDown(self):
        self.temp.cleanup()

    def run_gate(self):
        return release.main([str(FIXTURE / 'certificate.sha256'), str(self.root / 'arm64'), str(self.root / 'x86_64')])

    def test_verified_artifacts_pass(self):
        write_artifact(self.root / 'arm64', 'arm64')
        write_artifact(self.root / 'x86_64', 'x86_64')
        self.assertEqual(self.run_gate(), 0)

    def test_wrong_signer_is_refused(self):
        write_artifact(self.root / 'arm64', 'arm64', signer='0' * 64)
        write_artifact(self.root / 'x86_64', 'x86_64')
        self.assertEqual(self.run_gate(), 1)

    def test_wrong_or_extra_native_library_is_refused(self):
        for libraries in ([f'lib/x86_64/{release.LIBRARY}'],
                          [f'lib/arm64-v8a/{release.LIBRARY}', f'lib/x86_64/{release.LIBRARY}'],
                          []):
            with self.subTest(libraries=libraries):
                write_artifact(self.root / 'arm64', 'arm64', libraries=libraries)
                write_artifact(self.root / 'x86_64', 'x86_64')
                self.assertEqual(self.run_gate(), 1)

    def test_missing_apk_or_report_is_refused(self):
        write_artifact(self.root / 'arm64', 'arm64')
        (self.root / 'x86_64').mkdir()
        self.assertEqual(self.run_gate(), 1)

    def test_non_zip_apk_is_refused(self):
        write_artifact(self.root / 'arm64', 'arm64')
        write_artifact(self.root / 'x86_64', 'x86_64')
        (self.root / 'x86_64' / 'DefendTaipei-x86_64-debug.apk').write_bytes(b'not an apk')
        self.assertEqual(self.run_gate(), 1)


if __name__ == '__main__':
    unittest.main()
