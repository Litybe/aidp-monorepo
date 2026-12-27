#!/usr/bin/env python3
"""Read-only scan of a PR unified diff for leftovers/secrets, new .meta pairing, and GUID uniqueness."""

import argparse
import os
import re
import sys


PATTERNS = {
    "TODO/FIXME/HACK": re.compile(r"\b(TODO|FIXME|HACK|XXX)\b", re.IGNORECASE),
    "Debug.Log": re.compile(r"Debug\.Log"),
    "Console.Write": re.compile(r"Console\.Write"),
    "secret/token/key": re.compile(
        r"(api[_-]?key|secret|password|bearer\s+[a-z0-9]|ghp_|sk-)",
        re.IGNORECASE,
    ),
    "hardcoded_win_path": re.compile(
        r"[A-Za-z]:[/\\](Users|DevTools|AIDP|wt)[/\\]"
    ),
}


def parse_diff(diff_path: str):
    with open(diff_path, "r", encoding="utf-8", errors="replace") as f:
        text = f.read()

    added = []
    all_touched = set()
    new_files = set()
    deleted_files = []
    renamed_files = []
    modified_existing = []
    modified_sections = []
    guids = {}

    sections = re.split(r"(?=^diff --git )", text, flags=re.M)
    for section in sections:
        if not section.startswith("diff --git "):
            continue
        lines = section.splitlines(keepends=True)
        header = lines[0].strip()
        m = re.match(r"^diff --git a/(.+) b/(.+)$", header)
        a_path, b_path = (m.group(1), m.group(2)) if m else (None, None)
        if a_path and b_path and a_path != b_path:
            renamed_files.append((a_path, b_path))

        cur_file = b_path
        is_new = False
        is_deleted = False
        prev_minus = None
        for line in lines[1:]:
            if line.startswith("new file mode"):
                is_new = True
            elif line.startswith("deleted file mode"):
                is_deleted = True
            elif line.startswith("--- "):
                prev_minus = line.strip()
            elif line.startswith("+++ b/"):
                cur_file = line[6:].strip()
                all_touched.add(cur_file)
                if prev_minus == "--- /dev/null":
                    is_new = True
                prev_minus = None
            elif line.startswith("+++ /dev/null"):
                is_deleted = True
                prev_minus = None
            elif line.startswith("+") and not line.startswith("+++"):
                val = line[1:]
                added.append((cur_file, val))
                if cur_file and cur_file.endswith(".meta") and val.startswith("guid: "):
                    guid = val[6:].strip()
                    guids.setdefault(guid, []).append(cur_file)

        if is_new and cur_file:
            new_files.add(cur_file)
        elif is_deleted:
            deleted_files.append(a_path or cur_file)
        elif cur_file:
            modified_existing.append(cur_file)
            modified_sections.append(section)

    return added, all_touched, new_files, guids, deleted_files, renamed_files, modified_existing, modified_sections


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Scan a PR diff for leftovers, secrets, file changes, new-file .meta pairing, and GUID uniqueness."
    )
    parser.add_argument("--diff", required=True, help="Path to the saved PR unified diff file.")
    parser.add_argument(
        "--assets",
        default=None,
        help="Optional path to the repo Assets directory for local GUID uniqueness scanning.",
    )
    parser.add_argument(
        "--write-modified",
        default=None,
        help="Optional output path to save only the diff sections for modified existing files.",
    )
    args = parser.parse_args()

    if not os.path.isfile(args.diff):
        print(f"ERROR: diff file not found: {args.diff}", file=sys.stderr)
        return 2

    (
        added,
        all_touched,
        new_files,
        guids,
        deleted_files,
        renamed_files,
        modified_existing,
        modified_sections,
    ) = parse_diff(args.diff)

    print("=== FILE SUMMARY ===")
    print(f"Deleted: {len(deleted_files)}")
    for f in deleted_files:
        print(f"  DELETED: {f}")
    print(f"Renamed: {len(renamed_files)}")
    for a, b in renamed_files:
        print(f"  RENAMED: {a} -> {b}")
    print(f"Modified existing: {len(modified_existing)}")
    for f in modified_existing:
        print(f"  MODIFIED: {f}")
    if args.write_modified:
        with open(args.write_modified, "w", encoding="utf-8") as mf:
            mf.write("".join(modified_sections))
        print(f"Saved modified-existing patch to {args.write_modified}")

    print("\n=== LEFTOVER/SECRET SCAN ===")
    found = False
    for cur_file, text in added:
        for name, pat in PATTERNS.items():
            if pat.search(text):
                print(f"[{name}] {cur_file}: {text.strip()}")
                found = True
    if not found:
        print("None found.")

    print(f"\n=== META GUIDS ({len(guids)} unique in PR) ===")
    for guid, files in guids.items():
        if len(files) > 1:
            print(f"DUPLICATE IN PR: {guid} -> {files}")

    if args.assets:
        if not os.path.isdir(args.assets):
            print(f"ERROR: assets dir not found: {args.assets}", file=sys.stderr)
            return 2
        counts = {g: [] for g in guids}
        for root, _, filenames in os.walk(args.assets):
            for fn in filenames:
                if not fn.endswith(".meta"):
                    continue
                path = os.path.join(root, fn)
                try:
                    with open(path, "r", encoding="utf-8", errors="ignore") as mf:
                        for _ in range(5):
                            ml = mf.readline()
                            if not ml:
                                break
                            if ml.startswith("guid: "):
                                mg = ml[6:].strip()
                                if mg in counts:
                                    counts[mg].append(os.path.relpath(path, args.assets))
                                break
                except OSError:
                    pass

        collisions = 0
        for guid, hits in counts.items():
            if len(hits) != 1:
                print(f"GUID CHECK ISSUE: {guid} -> count={len(hits)} {hits}")
                collisions += 1
        if collisions == 0:
            print(f"All {len(guids)} new .meta GUIDs appear EXACTLY ONCE in {args.assets}.")
    elif guids:
        print("Pass --assets <AssetsDir> to verify uniqueness against the checkout.")

    print("\n=== NEW FILE <-> META PAIRING ===")
    candidates = sorted(f for f in new_files if not f.endswith(".meta") and f.startswith("Assets/"))
    if not candidates:
        print("No new files under Assets/.")
    else:
        for f in candidates:
            status = "OK" if (f + ".meta" in all_touched) else "MISSING META"
            print(f"{status}: {f}")

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
