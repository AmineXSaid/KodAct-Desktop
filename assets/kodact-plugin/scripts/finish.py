"""Check a Word, Excel or PowerPoint file and draw its preview, in one call.

    python finish.py FILE [--baseline ORIGINAL.docx] [--out-dir preview]

The last two steps of making a document were two calls: the check (`validate.py`, or for a
workbook `recalc_and_verify.py --in-place`), then `render_preview.py --grid`. Each call is a
turn of the model, which costs more time than the tools themselves, so this runs both and prints
one short summary: the check's verdict (and its errors), then the grid image to look at once.

A document's or deck's check runs while LibreOffice draws its preview. A workbook is
recalculated first, so the preview shows the computed values. Nothing is skipped or drawn
coarser than the two separate calls did: the same checks, the preview at 150 dpi (at 100 dpi a
table showed a rule that isn't in the file, 2026-12-14).

Exit status: 0 when the check passed, 1 when it failed (the preview is still drawn, to help
find what is wrong), 2 when the file can't be checked at all.
"""
from __future__ import annotations

import argparse
import subprocess
import sys
import threading
from pathlib import Path

HERE = Path(__file__).resolve().parent
SKILLS = HERE.parent / "skills"

KINDS = ("docx", "pptx", "xlsx")


def _run(args: list[str]) -> tuple[int, str]:
    done = subprocess.run(
        [sys.executable, *args], capture_output=True, text=True, timeout=300
    )
    return done.returncode, (done.stdout + done.stderr).strip()


def check_args(kind: str, target: Path, baseline: Path | None) -> list[str]:
    if kind == "docx":
        args = [str(SKILLS / "docx" / "scripts" / "validate.py"), str(target)]
        return args + (["--baseline", str(baseline)] if baseline else [])
    if kind == "pptx":
        return [str(SKILLS / "pptx" / "scripts" / "validate.py"), str(target)]
    return [str(SKILLS / "xlsx" / "scripts" / "recalc_and_verify.py"), str(target), "--in-place"]


def preview_args(kind: str, target: Path, out_dir: Path) -> list[str]:
    return [
        str(SKILLS / kind / "scripts" / "render_preview.py"),
        str(target),
        "--out-dir",
        str(out_dir),
        "--grid",
    ]


def summary(check: tuple[int, str], preview: tuple[int, str], out_dir: Path) -> str:
    code, said = check
    lines = [("Check PASSED" if code == 0 else "Check FAILED") + ":"]
    lines += ["  " + line for line in said.splitlines() if line.strip()][-40:]
    pcode, psaid = preview
    grids = sorted(out_dir.glob("grid-*.png"))
    pages = [p for p in out_dir.glob("*.png") if not p.name.startswith("grid-")]
    if pcode == 0 and grids:
        lines.append(f"Preview: {len(pages)} page(s). Look once at: " + ", ".join(map(str, grids)))
    else:
        lines.append("Preview NOT drawn (say so in the reply; don't try other renderers):")
        lines += ["  " + line for line in psaid.splitlines()[-8:]]
    return "\n".join(lines)


def main() -> int:
    parser = argparse.ArgumentParser(description="Check a .docx, .xlsx or .pptx and draw its preview.")
    parser.add_argument("file", type=Path)
    parser.add_argument("--baseline", type=Path, help="A redline's original (.docx)")
    parser.add_argument("--out-dir", type=Path, default=Path("preview"))
    args = parser.parse_args()

    kind = args.file.suffix.lower().lstrip(".")
    if kind not in KINDS:
        print(f"Not a .docx, .xlsx or .pptx: {args.file}", file=sys.stderr)
        return 2
    if not args.file.exists():
        print(f"No such file: {args.file}", file=sys.stderr)
        return 2

    if kind == "xlsx":
        # The preview shows what the recalculation computed.
        check = _run(check_args(kind, args.file, None))
        preview = _run(preview_args(kind, args.file, args.out_dir))
    else:
        result: dict[str, tuple[int, str]] = {}
        drawing = threading.Thread(
            target=lambda: result.__setitem__("p", _run(preview_args(kind, args.file, args.out_dir)))
        )
        drawing.start()
        check = _run(check_args(kind, args.file, args.baseline))
        drawing.join()
        preview = result.get("p", (1, "the preview did not run"))

    print(summary(check, preview, args.out_dir))
    return 0 if check[0] == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
