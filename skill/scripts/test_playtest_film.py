import os
import tempfile
import unittest

from PIL import Image

import playtest_film as film


def frame(x):
    im = Image.new("RGB", (768, 432), (160, 168, 178))
    im.paste((76, 76, 84), (0, 300, 768, 432))
    im.paste((200, 30, 30), (x, 260, x + 20, 300))
    return im


class FilmTests(unittest.TestCase):
    def test_content_box_ignores_background_and_ground(self):
        x0, y0, x1, y1 = film.content_box([frame(300), frame(400)])
        self.assertEqual((280, 440), (x0, x1))  # 144 px utiles, elargis au minimum de 160
        self.assertTrue(y0 <= 248 and y1 >= 312 and y1 < 432)

    def test_pick_keeps_first_and_last(self):
        self.assertEqual([0, 2, 4, 5, 7, 9], film.pick(list(range(10)), 6))
        self.assertEqual([1, 2], film.pick([1, 2], 6))

    def test_collect_writes_sheet_and_gif(self):
        with tempfile.TemporaryDirectory() as d:
            frames = os.path.join(d, film.RESULTS, "issue-1-ca1", "frames")
            os.makedirs(frames)
            for i in range(8):
                frame(300 + 10 * i).save(os.path.join(frames, "%04d.png" % i))
            films = film.collect(d, os.path.join(d, "out"))
            self.assertEqual(["issue-1-ca1"], [f["id"] for f in films])
            self.assertEqual(6, len(films[0]["images"]))
            with Image.open(films[0]["sheet"]) as sheet, Image.open(films[0]["gif"]) as gif:
                self.assertGreater(sheet.width, 1000)
                self.assertEqual(8, gif.n_frames)


if __name__ == "__main__":
    unittest.main()
