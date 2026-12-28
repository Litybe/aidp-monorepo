#!/usr/bin/env python3
"""Tests de map_gate.py : `python scripts/test_map_gate.py`."""
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import map_gate  # noqa: E402

BASE = """== R1_10_arene  role=boss
  FAIL R-ERGO-06   bord S : ouverture en 58 de largeur 12 (attendu 4-8)
  WARN R-DETAIL-03 decor
=> 1 FAIL, 1 WARN.
"""
HEAD = """== R1_10_arene  role=boss
  FAIL R-ERGO-06   bord S : ouverture en 48 de largeur 12 (attendu 4-8)
== R2_01_descente  role=transit
  FAIL R-ERGO-06   bord N : ouverture en 48 de largeur 12 (attendu 4-8)
== Monde
=> 2 FAIL, 0 WARN.
"""
BODY = """## Critères d'acceptation
- CA-1
## FAIL attendus\r
- `R-ERGO-06` `R2_01_descente bord N` : passage imposé.

## Hors périmètre
- `x`
"""


class GateTest(unittest.TestCase):
    def test_moved_opening_is_preexisting_and_new_room_is_new(self):
        result = map_gate.classify(map_gate.parse(BASE), map_gate.parse(HEAD), [])
        self.assertEqual(len(result["preexisting"]), 1)
        self.assertEqual(len(result["new"]), 1)
        self.assertIn("R2_01_descente", result["new"][0])

    def test_issue_section_exempts_only_its_code_and_target(self):
        expected = map_gate.expected_from(BODY)
        self.assertEqual(expected, [("R-ERGO-06", "R2_01_descente bord N")])
        result = map_gate.classify(map_gate.parse(BASE), map_gate.parse(HEAD), expected)
        self.assertEqual((result["new"], len(result["expected"])), ([], 1))
        other = [("", "R-MONDE-06", "region R2 (8 salles) : 0 boucle")]
        self.assertEqual(len(map_gate.classify([], other, expected)["new"]), 1)

    def test_wider_opening_and_second_identical_fail_are_new(self):
        base = map_gate.parse(BASE)
        wider = [(base[0][0], base[0][1], base[0][2].replace("largeur 12", "largeur 20"))]
        self.assertEqual(len(map_gate.classify(base, wider, [])["new"]), 1)
        self.assertEqual(len(map_gate.classify(base, base * 2, [])["new"]), 1)

    def test_grown_region_is_preexisting_but_worse_measure_is_new(self):
        base = [("", "R-MONDE-06", "region R2 (8 salles) : 0 boucle"), ("Monde", "R-ERGO-07", "A / B (ecart 6)")]
        head = [("", "R-MONDE-06", "region R2 (14 salles) : 0 boucle"), ("Monde", "R-ERGO-07", "A / B (ecart 42)")]
        self.assertEqual(map_gate.classify(base, head, [])["new"], ["Monde R-ERGO-07 A / B (ecart 42)"])

    def test_exemption_target_matches_whole_words(self):
        head = [("R2_01_descente", "R-ERGO-06", "bord N"), ("", "R-MONDE-06", "region R20 : 0 boucle")]
        expected = [("R-ERGO-06", "R2"), ("R-MONDE-06", "region R2")]
        self.assertEqual(len(map_gate.classify([], head, expected)["new"]), 2)

    def test_unreadable_output_or_exemption_is_an_error(self):
        for output in ("Traceback", "=> 2 FAIL, 0 WARN."):
            with self.assertRaises(map_gate.GateError):
                map_gate.parse(output)
        with self.assertRaises(map_gate.GateError):
            map_gate.expected_from("## FAIL attendus\n- R-MONDE-06 sur R2\n")

    def test_table_and_empty_section(self):
        table = "## FAIL attendus\n| Code | Cible |\n|---|---|\n| `R-PROG-02` | `Dash` |\n"
        self.assertEqual(map_gate.expected_from(table), [("R-PROG-02", "Dash")])
        self.assertEqual(map_gate.expected_from("## FAIL attendus\nAucun.\n"), [])


if __name__ == "__main__":
    unittest.main()
