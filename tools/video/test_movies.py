"""Tests of mesen.py and movies.py that need no Mesen: python3 test_movies.py"""
import os
import subprocess
import sys
import tempfile
import unittest

import mesen

HERE = os.path.dirname(os.path.abspath(__file__))


class Movies(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.path = lambda name: os.path.join(folder.name, name)

    def pads(self, frames):
        with open(self.path("pads"), "w") as file:
            file.writelines("%02X %02X\n" % frame for frame in frames)
        return self.path("pads")

    def test_a_movie_has_the_buttons_that_were_written(self):
        # Every way to hold a pad that isn't refused, on both.
        held = [byte for byte in range(256) if byte & 0x30 != 0x30 and byte & 0xC0 != 0xC0]
        frames = [(0, 0)] + list(zip(held, reversed(held)))
        mesen.write(self.pads(frames), self.path("a.mmo"))
        self.assertEqual(mesen.read(self.path("a.mmo")), frames)

    def test_the_inputs_that_the_user_has_come_back(self):
        for name in ("game4-mesen.pads", "whole-mesen.pads"):
            pads = os.path.join(HERE, "inputs", name)
            mesen.write(pads, self.path("a.mmo"))
            with open(pads) as file:
                self.assertEqual("".join("%02X %02X\n" % frame for frame in mesen.read(self.path("a.mmo"))), file.read())

    def test_what_mesen_would_drop_is_refused(self):
        for frames in ([(0, 0), (0x30, 0)], [(0, 0), (0, 0xC1)], [(1, 0), (0, 0)], []):
            with self.assertRaises(SystemExit):
                mesen.write(self.pads(frames), self.path("a.mmo"))
            self.assertFalse(os.path.exists(self.path("a.mmo")))

    def test_nothing_checked_is_no_success(self):
        mesen.write(self.pads([(0, 0)] * 3), self.path("a.mmo"))
        run = lambda *words, **more: subprocess.run([sys.executable, os.path.join(HERE, "movies.py"), self.path("a.mmo"), *words], capture_output=True, env=dict(os.environ, **more)).returncode
        self.assertNotEqual(run(), 0, "no Mesen")
        self.assertNotEqual(run("core", "--", "luma", "1", "0-1"), 0, "without the number that has to agree")
        # A tool that does nothing and says that all went well.
        self.assertNotEqual(run("core", CONTRA="true"), 0, "our core ran no frame")


if __name__ == "__main__":
    unittest.main()
