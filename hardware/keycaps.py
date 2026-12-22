"""Generates 3D-printable keycaps for the C64 USB Keyboard from hardware/build/layout.json.

Run it with FreeCAD's Python (`./dev keycaps` uses the FreeCAD flatpak):

    KEYCAPS_LAYOUT=<layout.json> KEYCAPS_OUT=<out dir> FreeCADCmd keycaps.py

(FreeCADCmd opens its arguments as documents, hence the environment.) Without
KEYCAPS_OUT nothing runs, so FreeCAD's console can import it to try one key.

Every key gets <slug>.stl (the cap) and <slug>-legend.stl (the legend inlay that
fills the pocket in the cap's top), plus keycaps.FCStd with the whole keyboard
assembled. Load a cap and its legend together in the slicer as one object with
two parts and give the legend its own filament, or print the cap alone for a
debossed legend you can fill with paint.

The profile is flat-topped and the same on every row (DSA-like), and the STLs
are print-ready: top face on the bed, stems pointing up, no supports. The
legends then sit in the first layers, so a colour change costs little.
Millimetres; the cap's centre is at (0, 0).
"""
import json
import math
import os

import FreeCAD
import Part
import MeshPart
import Mesh

U = 19.05  # key pitch
GAP = 0.9  # between neighbouring caps
HEIGHT = 7.4
TOP_INSET = 2.85  # per side, from the skirt to the top face (DSA)
BOTTOM_RADIUS = 1.0
TOP_RADIUS = 2.0
WALL = 1.5
TOP = 1.8  # top thickness, legend pocket included
LEGEND_DEPTH = 0.6
LEGEND_MARGIN = 1.6  # keeps legends off the top's rounded edge
FONT = "/usr/share/fonts/dejavu/DejaVuSansCondensed-Bold.ttf"  # has ← ↑ £ π ⇕ ⇔

# Cherry MX stem. The cross is the switch's 4.0 × 1.17 mm plus FDM clearance:
# print one cap first and tune these two if it is too tight or loose.
STEM_DIAMETER = 5.5
CROSS_LENGTH = 4.1
CROSS_WIDTH = 1.3
CROSS_DEPTH = 4.0
# Cherry stabilizer stems, from the key centre, by width in quarter units.
STABILIZERS = {8: (-11.938, 11.938), 25: (-50.0, 50.0)}

# Legend lines, top to bottom (shifted symbol above), and file name for each layout label.
LEGENDS = {
    "←": (["←"], "left-arrow"),
    "1": (["!", "1"], "1"), "2": (['"', "2"], "2"), "3": (["#", "3"], "3"),
    "4": (["$", "4"], "4"), "5": (["%", "5"], "5"), "6": (["&", "6"], "6"),
    "7": (["'", "7"], "7"), "8": (["(", "8"], "8"), "9": ([")", "9"], "9"),
    "0": (["0"], "0"),
    "+": (["+"], "plus"), "-": (["-"], "minus"), "£": (["£"], "pound"),
    "CLR/HOME": (["CLR", "HOME"], "clr-home"), "INST/DEL": (["INST", "DEL"], "inst-del"),
    "F1": (["f1", "f2"], "f1"), "F3": (["f3", "f4"], "f3"),
    "F5": (["f5", "f6"], "f5"), "F7": (["f7", "f8"], "f7"),
    "CTRL": (["CTRL"], "ctrl"), "@": (["@"], "at"), "*": (["*"], "star"),
    "↑": (["π", "↑"], "up-arrow"), "RESTORE": (["RESTORE"], "restore"),
    "RUN/STOP": (["RUN", "STOP"], "run-stop"), "SHIFT LOCK": (["SHIFT", "LOCK"], "shift-lock"),
    ":": (["[", ":"], "colon"), ";": (["]", ";"], "semicolon"), "=": (["="], "equals"),
    "RETURN": (["RETURN"], "return"), "C=": (["C="], "commodore"),
    "LSHIFT": (["SHIFT"], "shift-left"), "RSHIFT": (["SHIFT"], "shift-right"),
    ",": (["<", ","], "comma"), ".": ([">", "."], "period"), "/": (["?", "/"], "slash"),
    "CRSR UD": (["CRSR", "⇕"], "crsr-up-down"), "CRSR LR": (["CRSR", "⇔"], "crsr-left-right"),
    "SPACE": ([], "space"),
}


def legend_for(label):
    if label in LEGENDS:
        return LEGENDS[label]
    if len(label) == 1 and label.isalpha():
        return [label], label.lower()
    raise KeyError(f"no legend for key {label!r}")


def rounded_rect(w, d, r, z):
    """A closed w × d wire with corner radius r, centred on the z axis at height z."""
    x, y = w / 2, d / 2
    v = FreeCAD.Vector
    edges = []
    corners = [(x - r, y - r, 0), (-x + r, y - r, 90), (-x + r, -y + r, 180), (x - r, -y + r, 270)]
    for i, (cx, cy, a) in enumerate(corners):
        c = Part.makeCircle(r, v(cx, cy, z), v(0, 0, 1), a, a + 90)
        edges.append(c.Edges[0])
        nx, ny, _ = corners[(i + 1) % 4]
        a2 = math.radians(a + 90)
        start = v(cx + r * math.cos(a2), cy + r * math.sin(a2), z)
        end_a = math.radians(a + 90)
        end = v(nx + r * math.cos(end_a), ny + r * math.sin(end_a), z)
        edges.append(Part.makeLine(start, end))
    return Part.Wire(Part.__sortEdges__(edges))


def frustum(w, d, z0, z1, inset_per_mm, r0, r1):
    """A rounded box tapering inwards by inset_per_mm per side for every mm of height."""
    shrink = 2 * inset_per_mm * (z1 - z0)
    return Part.makeLoft([rounded_rect(w, d, r0, z0), rounded_rect(w - shrink, d - shrink, r1, z1)], True, True)


def stem(x, z_top):
    cyl = Part.makeCylinder(STEM_DIAMETER / 2, z_top, FreeCAD.Vector(x, 0, 0))
    a = Part.makeBox(CROSS_LENGTH, CROSS_WIDTH, CROSS_DEPTH + 1, FreeCAD.Vector(x - CROSS_LENGTH / 2, -CROSS_WIDTH / 2, -1))
    b = Part.makeBox(CROSS_WIDTH, CROSS_LENGTH, CROSS_DEPTH + 1, FreeCAD.Vector(x - CROSS_WIDTH / 2, -CROSS_LENGTH / 2, -1))
    return cyl.cut(a.fuse(b))


def text_faces(text, size):
    chars = Part.makeWireString(text, FONT, size, 0)
    faces = [Part.makeFace(wires, "Part::FaceMakerBullseye") for wires in chars if wires]
    return Part.makeCompound(faces)


def legend_faces(lines, width, depth):
    """The legend as faces on z = 0, centred and scaled to fit width × depth."""
    if not lines:
        return None
    if all(len(s) == 1 for s in lines):
        size = 5.5 if len(lines) == 1 else 4.2
    else:
        size = 3.2
    pitch = 1.45
    for _ in range(20):
        rows = [text_faces(s, size) for s in lines]
        total = size * pitch * (len(lines) - 1) + max(r.BoundBox.YLength for r in rows)
        widest = max(r.BoundBox.XLength for r in rows)
        if widest <= width and total <= depth:
            break
        size *= 0.93
    out = []
    for i, r in enumerate(rows):
        bb = r.BoundBox
        # Baselines evenly spaced and the block centred; each line centred on its own ink.
        y = (len(lines) - 1) / 2 * size * pitch - i * size * pitch - size * 0.36
        r.translate(FreeCAD.Vector(-bb.Center.x, y, 0))
        out.extend(r.Faces)
    return Part.makeCompound(out)


def keycap(w_quarters, lines):
    """(cap, legend or None) for a key w_quarters/4 units wide, top face at z = HEIGHT."""
    width = w_quarters / 4 * U - GAP
    depth = U - GAP
    slope = TOP_INSET / HEIGHT
    outer = frustum(width, depth, 0, HEIGHT, slope, BOTTOM_RADIUS, TOP_RADIUS)
    # Extend the cavity below the skirt so the cut does not leave a coplanar sliver.
    ceiling = HEIGHT - TOP
    inner = frustum(width - 2 * WALL + 2 * slope, depth - 2 * WALL + 2 * slope, -1, ceiling, slope,
                    max(BOTTOM_RADIUS - WALL, 0.3), max(TOP_RADIUS - WALL, 0.3))
    cap = outer.cut(inner)
    for x in (0,) + STABILIZERS.get(w_quarters, ()):
        cap = cap.fuse(stem(x, ceiling + 0.2))
    cap = cap.removeSplitter()

    top_w, top_d = width - 2 * TOP_INSET, depth - 2 * TOP_INSET
    faces = legend_faces(lines, top_w - 2 * LEGEND_MARGIN, top_d - 2 * LEGEND_MARGIN)
    if faces is None:
        return cap, None
    faces.translate(FreeCAD.Vector(0, 0, HEIGHT - LEGEND_DEPTH))
    legend = Part.makeCompound([f.extrude(FreeCAD.Vector(0, 0, LEGEND_DEPTH)) for f in faces.Faces])
    legend = legend.common(outer)
    return cap.cut(legend), legend


def print_ready(shape):
    """Flipped so the top face lies on the bed at z = 0."""
    s = shape.copy()
    s.rotate(FreeCAD.Vector(0, 0, 0), FreeCAD.Vector(1, 0, 0), 180)
    s.translate(FreeCAD.Vector(0, 0, HEIGHT))
    return s


def export_stl(shape, path):
    mesh = MeshPart.meshFromShape(Shape=shape, LinearDeflection=0.01, AngularDeflection=0.1, Relative=False)
    mesh.write(path)


def main(layout_path, out_dir):
    keys = json.load(open(layout_path))["keys"]
    os.makedirs(out_dir, exist_ok=True)
    doc = FreeCAD.newDocument("keycaps")
    seen = set()
    for k in keys:
        lines, slug = legend_for(k["label"])
        assert slug not in seen, f"two keys named {slug}"
        seen.add(slug)
        cap, legend = keycap(k["w"], lines)
        assert cap.isValid() and cap.Solids, f"{slug}: invalid cap"
        export_stl(print_ready(cap), os.path.join(out_dir, f"{slug}.stl"))
        if legend is not None:
            assert legend.isValid() and legend.Volume > 0, f"{slug}: invalid legend"
            assert cap.common(legend).Volume < 1e-3, f"{slug}: legend overlaps cap"
            export_stl(print_ready(legend), os.path.join(out_dir, f"{slug}-legend.stl"))
        # Assembled on the keyboard: x right, y up, rows going down.
        at = FreeCAD.Vector((k["x"] + k["w"] / 2) / 4 * U, -(k["y"] + 0.5) * U, 0)
        for shape, name in ((cap, slug), (legend, f"{slug}-legend")):
            if shape is not None:
                obj = doc.addObject("Part::Feature", name.replace("-", "_"))
                obj.Label = name
                obj.Shape = shape
                obj.Placement.Base = at
        bb = cap.BoundBox
        print(f"{slug:16} {bb.XLength:6.2f} × {bb.YLength:5.2f} × {bb.ZLength:4.2f} mm"
              f"  cap {cap.Volume / 1000:5.2f} cm³" + (f"  legend {legend.Volume:5.1f} mm³" if legend else ""))
    doc.saveAs(os.path.join(out_dir, "keycaps.FCStd"))
    print(f"{len(keys)} keycaps in {out_dir}")


if "KEYCAPS_OUT" in os.environ:
    main(os.environ["KEYCAPS_LAYOUT"], os.environ["KEYCAPS_OUT"])
