import os
import tempfile
import unittest
from unittest import mock

import pr_media


class PrMediaTests(unittest.TestCase):
    def test_upload_replaces_an_existing_file_and_returns_the_markdown_line(self):
        calls = []

        def fake(path, method="GET", body=None):
            calls.append((path, method, body))
            return {"sha": "abc"} if method == "GET" else {}

        with tempfile.TemporaryDirectory() as d, mock.patch.object(pr_media, "gh", fake):
            path = os.path.join(d, "issue-1-ca2.gif")
            with open(path, "wb") as handle:
                handle.write(b"GIF")
            line = pr_media.upload("o/r", 7, path)
        self.assertEqual("![issue-1-ca2](https://github.com/o/r/blob/playtest-media/pr-7/issue-1-ca2.gif?raw=true)", line)
        self.assertEqual(("PUT", "abc", "R0lG"), (calls[1][1], calls[1][2]["sha"], calls[1][2]["content"]))


if __name__ == "__main__":
    unittest.main()
