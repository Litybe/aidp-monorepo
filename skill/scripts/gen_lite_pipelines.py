#!/usr/bin/env python3
"""Generator for single-stage `*-lite-<variant>` pipelines and flows.

Active variants are `sonnet` and `hydrogen` (opus/free and multi-stage originals are archived
under `templates/legacy/`). All remaining active lite pipelines and flows are hand-edited
(`HAND_EDITED`) so running this script never overwrites them or recreates archived files.

    python3 skill/scripts/gen_lite_pipelines.py [--check]
"""
import sys
from pathlib import Path

TEMPLATES = Path(__file__).resolve().parent.parent / "templates"

VARIANTS = {
    "sonnet": ("hermes-claude", "medium", "orchestrator Sonnet"),
    "hydrogen": ("hermes-agy", "medium", "orchestrator Gemini 4 hydrogen"),
}

HAND_EDITED = {
    "unity-implement-lite-sonnet",
    "unity-test-lite-sonnet",
    "unity-test-and-fix-lite-sonnet",
    "unity-review-fix-lite-hydrogen",
    "unity-review-fix-lite-sonnet",
    "merge-review-lite-hydrogen",
    "merge-review-lite-sonnet",
    "doc-write-lite-sonnet",
    "doc-review-fix-lite-hydrogen",
    "flows/game-full-lite-sonnet",
    "flows/game-test-code-lite-sonnet",
    "flows/game-bug-code-lite-sonnet",
    "flows/game-doc-lite",
}

SOURCES = {}
FLOWS = []


def main():
    check = "--check" in sys.argv
    missing = [name for name in sorted(HAND_EDITED) if not (TEMPLATES / f"{name}.yaml").exists()]
    if missing:
        for name in missing:
            print("missing:", f"{name}.yaml")
        sys.exit(1)
    if check:
        print(f"ok: {len(HAND_EDITED)} hand-edited lite templates present, 0 generated")
    else:
        print(f"skipped {len(HAND_EDITED)} hand-edited lite templates; 0 written")


if __name__ == "__main__":
    main()
