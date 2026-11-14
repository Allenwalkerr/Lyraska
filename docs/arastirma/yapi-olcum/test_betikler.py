"""Yapı karnesi betiklerinin saf kısımlarının testleri.

Kullanım (bu klasörden): python -m unittest test_betikler   (numpy gerekir; torch gerekmez)
"""

import hashlib
import json
import os
import tempfile
import unittest

import numpy as np

import esdeger_denetim
import ses_indir
import songformer_olc


class SesIndir(unittest.TestCase):
    def test_son_denemede_inen_dogru_dosya_basarili_sayilir(self):
        # Eski döngü dördüncü indirmeden sonra SHA'yı denetlemiyor ve dosyayı "indirilemedi" sayıyordu.
        with tempfile.TemporaryDirectory() as d:
            out = os.path.join(d, "a.mp3")
            good = b"dogru"
            calls = []

            def download(url, path):
                calls.append(url)
                with open(path, "wb") as f:
                    f.write(good if len(calls) == 4 else b"bozuk")

            want = hashlib.sha256(good).hexdigest()
            self.assertTrue(ses_indir.fetch_verified("u", out, want, download, tries=4))
            self.assertEqual(len(calls), 4)

    def test_hic_dogru_inmezse_basarisiz(self):
        with tempfile.TemporaryDirectory() as d:
            out = os.path.join(d, "a.mp3")

            def download(url, path):
                with open(path, "wb") as f:
                    f.write(b"bozuk")

            self.assertFalse(ses_indir.fetch_verified("u", out, "0" * 64, download, tries=3))

    def test_dogru_dosya_yeniden_indirilmez(self):
        with tempfile.TemporaryDirectory() as d:
            out = os.path.join(d, "a.mp3")
            with open(out, "wb") as f:
                f.write(b"x")

            def download(url, path):
                raise AssertionError("indirilmemeliydi")

            want = hashlib.sha256(b"x").hexdigest()
            self.assertTrue(ses_indir.fetch_verified("u", out, want, download))

    def test_kume_dosyasi_sha_denetimi(self):
        with tempfile.TemporaryDirectory() as d:
            p = os.path.join(d, "SongFormBench.jsonl")
            with open(p, "wb") as f:
                f.write(b"bozuk")
            with self.assertRaises(SystemExit):
                ses_indir.verify_bench(p)

    def test_lfs_listesi_eksikse_durur(self):
        rows = [{"audio_path": "data/audios/CN/a.mp3"}, {"audio_path": "data/audios/CN/b.mp3"}]
        with self.assertRaises(SystemExit):
            ses_indir.check_complete({"data/audios/CN/a.mp3": "x"}, rows)
        ses_indir.check_complete({"data/audios/CN/a.mp3": "x", "data/audios/CN/b.mp3": "y"}, rows)


class KapanmaNedeni(unittest.TestCase):
    def test_bilgi_yoksa_sarki_yeniden_denenir(self):
        self.assertEqual(songformer_olc.crash_decision(None), (False, None))

    def test_sigkill_bellek_sayilir(self):
        for code in (-9, 137):
            write, reason = songformer_olc.crash_decision(code)
            self.assertTrue(write)
            self.assertIn("bellek", reason)

    def test_windows_bellek_kodu(self):
        write, reason = songformer_olc.crash_decision(0xC0000017)
        self.assertTrue(write)
        self.assertIn("bellek", reason)

    def test_baska_cikis_bellek_sayilmaz(self):
        write, reason = songformer_olc.crash_decision(1)
        self.assertTrue(write)
        self.assertNotIn("bellek", reason)
        self.assertIn("1", reason)


class LogitKarsilastirma(unittest.TestCase):
    def test_en_buyuk_fark(self):
        with tempfile.TemporaryDirectory() as a, tempfile.TemporaryDirectory() as b:
            f = np.arange(12, dtype=np.float64).reshape(3, 4)
            np.savez(os.path.join(a, "S.npz"), function_logits=f, boundary_logits=np.zeros(3))
            g = f.copy()
            g[1, 2] += 0.25
            np.savez(os.path.join(b, "S.npz"), function_logits=g, boundary_logits=np.zeros(3) + 1e-6)
            rows = esdeger_denetim.compare_logits(a, b)
            self.assertEqual(len(rows), 1)
            name, func, bound = rows[0]
            self.assertEqual(name, "S")
            self.assertAlmostEqual(func, 0.25)
            self.assertAlmostEqual(bound, 1e-6)

    def test_bicim_farkliysa_sonsuz(self):
        with tempfile.TemporaryDirectory() as a, tempfile.TemporaryDirectory() as b:
            np.savez(os.path.join(a, "S.npz"), function_logits=np.zeros((3, 4)), boundary_logits=np.zeros(3))
            np.savez(os.path.join(b, "S.npz"), function_logits=np.zeros((2, 4)), boundary_logits=np.zeros(2))
            _, func, bound = esdeger_denetim.compare_logits(a, b)[0]
            self.assertEqual(func, float("inf"))


if __name__ == "__main__":
    unittest.main()
