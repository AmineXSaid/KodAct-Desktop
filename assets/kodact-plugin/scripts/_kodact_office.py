#!/usr/bin/env python3
"""Shared Windows-safe LibreOffice / Microsoft Office & pypdfium2 rendering helpers for KodAct skills."""

from __future__ import annotations

import os
from pathlib import Path
import shutil
import subprocess
import tempfile


def suppress_windows_error_dialogs() -> None:
    """Prevent child processes (e.g. soffice.exe) from showing modal Windows crash popups (0xc0000142)."""
    if os.name == "nt":
        try:
            import ctypes

            # SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX | SEM_NOOPENFILEERRORBOX
            ctypes.windll.kernel32.SetErrorMode(0x0001 | 0x0002 | 0x8000)
        except Exception:
            pass


def _prefer_console_soffice(path_str: str) -> str:
    p = Path(path_str)
    if os.name == "nt" and p.name.lower() == "soffice.exe":
        com = p.with_name("soffice.com")
        if com.is_file():
            return str(com)
    return str(p)


def find_soffice() -> str:
    """Locate LibreOffice, honoring KODACT_SOFFICE and KodAct's per-user install folder first."""
    named = os.environ.get("KODACT_SOFFICE")
    if named and Path(named).is_file():
        return _prefer_console_soffice(named)

    local_app = os.environ.get("LOCALAPPDATA")
    bundled = (
        str(Path(local_app) / "Programs" / "KodAct" / "libreoffice" / "program" / "soffice.exe")
        if local_app
        else None
    )

    candidates = [
        bundled,
        shutil.which("soffice.com") if os.name == "nt" else None,
        shutil.which("soffice"),
        shutil.which("libreoffice"),
        r"C:\Program Files\LibreOffice\program\soffice.com",
        r"C:\Program Files\LibreOffice\program\soffice.exe",
        r"C:\Program Files (x86)\LibreOffice\program\soffice.exe",
        "/Applications/LibreOffice.app/Contents/MacOS/soffice",
        "/usr/lib/libreoffice/program/soffice",
        "/opt/libreoffice/program/soffice",
    ]
    for candidate in candidates:
        if candidate and Path(candidate).is_file():
            return _prefer_console_soffice(candidate)
    raise FileNotFoundError(
        "LibreOffice (soffice) not found. Install LibreOffice or set KODACT_SOFFICE."
    )


def soffice_env_and_kwargs(soffice_bin: str) -> dict:
    """Build isolated environment & subprocess kwargs so soffice never hits DLL collisions on Windows."""
    suppress_windows_error_dialogs()
    env = os.environ.copy()
    env["SAL_DISABLESKIA"] = "1"
    env["SAL_DISABLE_OPENCL"] = "1"
    env["SAL_USE_VCLPLUGIN"] = "svp"

    kwargs: dict = {"env": env}
    prog_dir = Path(soffice_bin).resolve().parent
    if prog_dir.is_dir():
        kwargs["cwd"] = str(prog_dir)

    if os.name == "nt":
        sys_root = env.get("SystemRoot") or env.get("WINDIR") or r"C:\Windows"
        clean_dirs = [
            str(prog_dir),
            str(Path(sys_root) / "System32"),
            sys_root,
            str(Path(sys_root) / "System32" / "Wbem"),
        ]
        env["PATH"] = os.pathsep.join(clean_dirs)
        kwargs["creationflags"] = getattr(subprocess, "CREATE_NO_WINDOW", 0x08000000)

    return kwargs


def run_soffice(
    args: list[str], *, timeout: int = 120, check: bool = True
) -> subprocess.CompletedProcess[str]:
    soffice = find_soffice()
    kw = soffice_env_and_kwargs(soffice)
    return subprocess.run(
        [soffice, *args],
        check=check,
        capture_output=True,
        text=True,
        timeout=timeout,
        **kw,
    )


def _office_ps1_helper() -> Path | None:
    here = Path(__file__).resolve().parent / "office_to_pdf.ps1"
    return here if here.is_file() else None


def convert_office_to_pdf(input_path: Path, out_dir: Path, timeout: int = 120) -> Path:
    """Convert .docx / .pptx / .xlsx to PDF in out_dir via Microsoft Office (when configured) or LibreOffice."""
    out_dir.mkdir(parents=True, exist_ok=True)
    pdf_path = out_dir / f"{input_path.stem}.pdf"
    route = (os.environ.get("KODACT_OFFICE_RENDER") or "").strip().lower()

    helper = _office_ps1_helper()
    ps = shutil.which("powershell") or shutil.which("pwsh")
    if os.name == "nt" and helper and ps and route in ("office", "powerpoint", "word", "excel", ""):
        if route in ("office", "powerpoint", "word", "excel"):
            try_office = True
        else:
            probe = subprocess.run(
                [ps, "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(helper), "-Probe"],
                capture_output=True,
                text=True,
                timeout=25,
                creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0x08000000),
            )
            try_office = probe.returncode == 0 and bool(probe.stdout.strip())
        if try_office:
            r = subprocess.run(
                [
                    ps,
                    "-NoProfile",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-File",
                    str(helper),
                    str(input_path.resolve()),
                    str(pdf_path.resolve()),
                ],
                capture_output=True,
                text=True,
                timeout=timeout,
                creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0x08000000),
            )
            if r.returncode == 0 and pdf_path.is_file():
                return pdf_path
            if route in ("office", "powerpoint", "word", "excel"):
                try:
                    find_soffice()
                except FileNotFoundError:
                    raise RuntimeError(
                        f"Microsoft Office could not convert {input_path.name}: {r.stderr.strip() or r.returncode}"
                    )

    if route == "none":
        raise RuntimeError("Office rendering is disabled (KODACT_OFFICE_RENDER=none).")

    with tempfile.TemporaryDirectory() as lo_profile:
        profile_uri = Path(lo_profile).resolve().as_uri()
        run_soffice(
            [
                f"-env:UserInstallation={profile_uri}",
                "--headless",
                "--norestore",
                "--nolockcheck",
                "--convert-to",
                "pdf",
                "--outdir",
                str(out_dir.resolve()),
                str(input_path.resolve()),
            ],
            timeout=timeout,
            check=True,
        )

    if not pdf_path.is_file():
        raise RuntimeError(f"Expected PDF was not generated: {pdf_path}")
    return pdf_path


def render_pdf_to_pngs(
    pdf_path: Path, out_dir: Path, prefix: str = "page", dpi: int = 150
) -> list[Path]:
    """Render PDF pages to <prefix>-<N>.png using Poppler pdftoppm or pypdfium2 fallback."""
    out_dir.mkdir(parents=True, exist_ok=True)
    for stale in out_dir.glob(f"{prefix}-*.png"):
        stale.unlink(missing_ok=True)

    pdftoppm = shutil.which("pdftoppm")
    if pdftoppm:
        kw = {}
        if os.name == "nt":
            kw["creationflags"] = getattr(subprocess, "CREATE_NO_WINDOW", 0x08000000)
        subprocess.run(
            [pdftoppm, "-png", "-r", str(dpi), str(pdf_path), str(out_dir / prefix)],
            check=True,
            capture_output=True,
            text=True,
            timeout=120,
            **kw,
        )
        pngs = sorted(out_dir.glob(f"{prefix}-*.png"))
        if pngs:
            return pngs

    try:
        import pypdfium2 as pdfium
    except ImportError as exc:
        raise FileNotFoundError(
            "Neither Poppler 'pdftoppm' nor Python 'pypdfium2' is available to render PNG previews."
        ) from exc

    doc = pdfium.PdfDocument(str(pdf_path))
    pngs: list[Path] = []
    try:
        total = len(doc)
        pad_w = len(str(max(1, total)))
        scale = dpi / 72.0
        for idx in range(total):
            page = doc[idx]
            try:
                bitmap = page.render(scale=scale)
                pil_img = bitmap.to_pil()
                out_file = out_dir / f"{prefix}-{idx + 1:0{pad_w}d}.png"
                pil_img.save(out_file)
                pngs.append(out_file)
            finally:
                page.close()
    finally:
        doc.close()

    if not pngs:
        raise RuntimeError("PDF contained 0 renderable pages.")
    return pngs


def _excel_recalc(src: Path, out: Path, timeout: int) -> bool:
    """Windows with Excel: Excel itself recalculates and saves (office_to_pdf.ps1 -Recalc). False
    when Excel isn't there or failed, so LibreOffice is tried next."""
    helper = _office_ps1_helper()
    ps = shutil.which("powershell") or shutil.which("pwsh")
    route = (os.environ.get("KODACT_OFFICE_RENDER") or "").strip().lower()
    if os.name != "nt" or not helper or not ps or route in ("libreoffice", "none"):
        return False
    r = subprocess.run(
        [ps, "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(helper),
         str(src.resolve()), str(out.resolve()), "-Recalc"],
        capture_output=True, text=True, timeout=timeout,
        creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0x08000000),
    )
    return r.returncode == 0 and out.is_file()


def recalc_xlsx(src: Path, out: Path, timeout: int = 120) -> Path:
    """Recalculate every formula of an .xlsx and write it, with its values, to `out` (which may be
    `src`). Excel on Windows when it is installed, else LibreOffice with a throwaway profile.

    openpyxl saves formulas without values, so a workbook it wrote shows empty cells in viewers and
    can't be checked for #DIV/0! until something computes it: this is that step."""
    src, out = Path(src), Path(out)
    out.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        tmp_path = Path(tmp)
        work = tmp_path / "in.xlsx"
        shutil.copyfile(src, work)
        result = tmp_path / "recalculated.xlsx"
        if not _excel_recalc(work, result, timeout):
            profile = (tmp_path / "profile").resolve().as_uri()
            conv = tmp_path / "out"
            run_soffice(
                [f"-env:UserInstallation={profile}", "--headless", "--norestore", "--nolockcheck",
                 "--calc", "--convert-to", "xlsx:Calc MS Excel 2007 XML", "--outdir", str(conv.resolve()),
                 str(work.resolve())],
                timeout=timeout, check=True,
            )
            if not (conv / "in.xlsx").is_file():
                raise RuntimeError("LibreOffice wrote no recalculated workbook")
            # LibreOffice's own save drops what it doesn't keep (a Table's style and banding,
            # 2026-12-13): only the values it computed go back, into the file as it was.
            try:
                merge_values(work, conv / "in.xlsx", result)
            except Exception:  # an odd file: LibreOffice's whole save, as before
                shutil.move(str(conv / "in.xlsx"), result)
        shutil.copyfile(result, out)
    return out


_SHEET_NS = "{http://schemas.openxmlformats.org/spreadsheetml/2006/main}"
_REL_NS = "{http://schemas.openxmlformats.org/officeDocument/2006/relationships}"


def _sheet_parts(z) -> dict:
    """Sheet name -> its part (`xl/worksheets/sheet1.xml`), through the workbook's relationships."""
    import xml.etree.ElementTree as ET

    book = ET.fromstring(z.read("xl/workbook.xml"))
    rels = ET.fromstring(z.read("xl/_rels/workbook.xml.rels"))
    targets = {r.get("Id"): r.get("Target") for r in rels}
    out = {}
    for sh in book.iter(f"{_SHEET_NS}sheet"):
        t = targets.get(sh.get(f"{_REL_NS}id"), "")
        out[sh.get("name")] = t.lstrip("/") if t.startswith("/") else "xl/" + t
    return out


def _computed(z, part: str, shared: list) -> dict:
    """Cell -> (type, text) for each formula cell of a part LibreOffice wrote: n, str, b or e."""
    import xml.etree.ElementTree as ET

    out = {}
    for c in ET.fromstring(z.read(part)).iter(f"{_SHEET_NS}c"):
        if c.find(f"{_SHEET_NS}f") is None:
            continue
        v = c.find(f"{_SHEET_NS}v")
        t = c.get("t", "n")
        text = "" if v is None or v.text is None else v.text
        if t == "s":
            t, text = "str", shared[int(text)] if text.isdigit() and int(text) < len(shared) else ""
        out[c.get("r")] = (t if t in ("n", "str", "b", "e") else "str", text)
    return out


def merge_values(original: Path, computed: Path, out: Path) -> None:
    """`original` with each formula cell's cached value taken from `computed` (LibreOffice's save of
    it): the formulas, styles, Tables, validations, charts and every other part stay as written."""
    import re
    import zipfile
    import xml.etree.ElementTree as ET
    from xml.sax.saxutils import escape

    with zipfile.ZipFile(computed) as zc:
        shared = []
        if "xl/sharedStrings.xml" in zc.namelist():
            for si in ET.fromstring(zc.read("xl/sharedStrings.xml")).iter(f"{_SHEET_NS}si"):
                shared.append("".join(t.text or "" for t in si.iter(f"{_SHEET_NS}t")))
        values = {name: _computed(zc, part, shared) for name, part in _sheet_parts(zc).items()}
    cell = re.compile(r"<c\b([^>]*?)(?<!/)>(.*?)</c>", re.S)

    def fill(sheet_values):
        def one(m):
            attrs, inner = m.group(1), m.group(2)
            if "<f" not in inner:
                return m.group(0)
            ref = re.search(r'\br="([A-Z]+[0-9]+)"', attrs)
            got = sheet_values.get(ref.group(1)) if ref else None
            if got is None:
                return m.group(0)
            kind, text = got
            attrs = re.sub(r'\s+t="[^"]*"', "", attrs) + ("" if kind == "n" else f' t="{kind}"')
            inner = re.sub(r"<v>.*?</v>|<v/>|<is>.*?</is>", "", inner, flags=re.S)
            return f"<c{attrs}>{inner}<v>{escape(text)}</v></c>"
        return one

    with zipfile.ZipFile(original) as zo:
        parts = _sheet_parts(zo)
        by_part = {parts[n]: values.get(n, {}) for n in parts}
        with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as zw:
            for info in zo.infolist():
                data = zo.read(info.filename)
                if info.filename in by_part and by_part[info.filename]:
                    xml = data.decode("utf-8")
                    data = cell.sub(fill(by_part[info.filename]), xml).encode("utf-8")
                zw.writestr(info, data)


def contact_sheets(pngs: list[Path], out_dir: Path, label, cols: int = 3, rows: int = 4,
                   tile_w: int = 520) -> list[Path]:
    """Pages side by side on `grid-N.png` sheets, each under a banner (`label(i)`, i from 0).

    Every page keeps its own shape: tiles are as tall as the tallest page needs at `tile_w`, and
    each page is scaled to fit its tile, centred, never stretched (a landscape section among
    portrait pages showed squashed into a portrait tile, 2026-11-26)."""
    from PIL import Image, ImageDraw

    if not pngs:
        return []
    sizes = []
    for p in pngs:
        with Image.open(p) as im:
            sizes.append(im.size)
    tile_h = max(int(tile_w * h / max(1, w)) for w, h in sizes)
    tile_h = min(tile_h, int(tile_w * 1.5))
    banner_h, pad = 28, 16
    per_sheet = cols * rows
    sheets: list[Path] = []
    for start in range(0, len(pngs), per_sheet):
        batch = pngs[start:start + per_sheet]
        used_rows = (len(batch) + cols - 1) // cols
        sheet = Image.new("RGB", (pad + cols * (tile_w + pad), pad + used_rows * (tile_h + banner_h + pad)),
                          (241, 245, 249))
        draw = ImageDraw.Draw(sheet)
        for idx, img_path in enumerate(batch):
            r, c = divmod(idx, cols)
            x = pad + c * (tile_w + pad)
            y = pad + r * (tile_h + banner_h + pad)
            draw.rectangle([x, y, x + tile_w, y + banner_h], fill=(15, 23, 42))
            draw.text((x + 10, y + 7), label(start + idx), fill=(255, 255, 255))
            with Image.open(img_path) as im:
                w, h = im.size
                k = min(tile_w / w, tile_h / h)
                thumb = im.convert("RGB").resize((max(1, int(w * k)), max(1, int(h * k))))
            sheet.paste(thumb, (x + (tile_w - thumb.width) // 2, y + banner_h + (tile_h - thumb.height) // 2))
            draw.rectangle([x, y, x + tile_w, y + banner_h + tile_h], outline=(148, 163, 184), width=1)
        out_path = out_dir / f"grid-{len(sheets) + 1}.png"
        sheet.save(out_path)
        sheets.append(out_path)
    return sheets
