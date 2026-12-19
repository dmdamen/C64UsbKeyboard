#!/usr/bin/env python3
"""Generates the C64 USB Keyboard PCB from hardware/build/layout.json.

The layout and the matrix pins come from the Rust core crate (`./dev layout`),
so the firmware and the board cannot disagree. The board is routed
deterministically: rows run horizontally on B.Cu, columns run down the keys
on F.Cu and fan in to the Pico above the top row. KiCad's DRC (build.sh) is
the proof that the result is clean and fully connected.

Coordinates are millimetres, y down, (0, 0) at the top-left corner of the
top-left key; ORIGIN moves that onto the KiCad page.
"""

import json
import math
import sys

import pcbnew

U = 19.05  # one key unit
Q = U / 4  # layout.json positions and widths are in quarter units
ORIGIN = (40.0, 80.0)
FOOTPRINTS = "/usr/share/kicad/footprints/"
TRACK = 0.25
CLEARANCE = 0.2
LANE_PITCH = 0.6

# Switch footprints by key width (quarter units); 1.5u keys need no stabilizer.
SWITCH_FOOTPRINT = {4: "1.00u", 6: "1.50u", 8: "2.00u", 25: "6.25u"}
# In SW_Cherry_MX_*_PCB the footprint origin is pin 1; the key centre is here:
SWITCH_CENTRE_FROM_PIN1 = (-2.54, 5.08)
# Relative to the key centre: the diode sits right of the switch on B.Cu,
# anode level with pin 1, and the row trace runs below the centre hole.
DIODE_X = 7.2
ROW_TRACE_DY = 4.0
COL_DOWN_DX = -3.3  # columns leave pin 2 a little right of it, clear of the peg

# Raspberry Pi Pico header pad of each GPIO.
PICO_PAD = {
    0: 1, 1: 2, 2: 4, 3: 5, 4: 6, 5: 7, 6: 9, 7: 10, 8: 11, 9: 12, 10: 14, 11: 15, 12: 16, 13: 17,
    14: 19, 15: 20, 16: 21, 17: 22, 18: 24, 19: 25, 20: 26, 21: 27, 22: 29, 26: 31, 27: 32, 28: 34,
}
PICO_LEFT_MARGIN = 8.0  # board edge left of the keys; the Pico's USB end sits on it


def mm(x, y):
    return pcbnew.VECTOR2I(pcbnew.FromMM(ORIGIN[0] + x), pcbnew.FromMM(ORIGIN[1] + y))


def at(vec):
    return (pcbnew.ToMM(vec.x) - ORIGIN[0], pcbnew.ToMM(vec.y) - ORIGIN[1])


class Board:
    def __init__(self):
        self.board = pcbnew.BOARD()
        self.nets = {}
        # (x, y, radius, net, layers) for every pad and hole, to pick clear routes.
        self.obstacles = []
        self.segments = []  # (x1, y1, x2, y2, net, layer)

    def net(self, name):
        if name not in self.nets:
            n = pcbnew.NETINFO_ITEM(self.board, name)
            self.board.Add(n)
            self.nets[name] = n
        return self.nets[name]

    def footprint(self, lib, name, ref, value):
        fp = pcbnew.FootprintLoad(FOOTPRINTS + lib + ".pretty", name)
        if fp is None:
            sys.exit(f"footprint {lib}:{name} not found")
        fp.SetReference(ref)
        fp.SetValue(value)
        self.board.Add(fp)
        return fp

    def record_pads(self, fp):
        for p in fp.Pads():
            x, y = at(p.GetPosition())
            size = p.GetSize()
            radius = pcbnew.ToMM(max(size.x, size.y)) / 2
            layers = {"F", "B"} if p.GetAttribute() in (pcbnew.PAD_ATTRIB_PTH, pcbnew.PAD_ATTRIB_NPTH) else (
                {"B"} if fp.GetLayer() == pcbnew.B_Cu else {"F"})
            net = p.GetNetname() if p.GetAttribute() != pcbnew.PAD_ATTRIB_NPTH else None
            self.obstacles.append((x, y, radius, net, layers))

    def clear(self, path, net, layer):
        """Whether a track along `path` keeps clearance from every pad and track of other nets."""
        for (x1, y1), (x2, y2) in zip(path, path[1:]):
            for ox, oy, r, onet, layers in self.obstacles:
                if onet == net or layer not in layers:
                    continue
                if point_segment_distance(ox, oy, x1, y1, x2, y2) < r + TRACK / 2 + CLEARANCE + 0.05:
                    return False
            for sx1, sy1, sx2, sy2, snet, slayer in self.segments:
                if snet == net or slayer != layer:
                    continue
                if segment_distance((x1, y1, x2, y2), (sx1, sy1, sx2, sy2)) < TRACK + CLEARANCE + 0.05:
                    return False
        return True

    def track(self, path, net, layer):
        kicad_layer = pcbnew.F_Cu if layer == "F" else pcbnew.B_Cu
        for (x1, y1), (x2, y2) in zip(path, path[1:]):
            if (x1, y1) == (x2, y2):
                continue
            t = pcbnew.PCB_TRACK(self.board)
            t.SetStart(mm(x1, y1))
            t.SetEnd(mm(x2, y2))
            t.SetWidth(pcbnew.FromMM(TRACK))
            t.SetLayer(kicad_layer)
            t.SetNet(self.net(net))
            self.board.Add(t)
            self.segments.append((x1, y1, x2, y2, net, layer))

    def outline(self, left, top, right, bottom):
        corners = [(left, top), (right, top), (right, bottom), (left, bottom)]
        for (x1, y1), (x2, y2) in zip(corners, corners[1:] + corners[:1]):
            s = pcbnew.PCB_SHAPE(self.board)
            s.SetShape(pcbnew.SHAPE_T_SEGMENT)
            s.SetStart(mm(x1, y1))
            s.SetEnd(mm(x2, y2))
            s.SetLayer(pcbnew.Edge_Cuts)
            s.SetWidth(pcbnew.FromMM(0.1))
            self.board.Add(s)

    def text(self, s, x, y, size=1.5, layer=pcbnew.F_SilkS):
        t = pcbnew.PCB_TEXT(self.board)
        t.SetText(s)
        t.SetPosition(mm(x, y))
        t.SetLayer(layer)
        t.SetTextSize(pcbnew.VECTOR2I(pcbnew.FromMM(size), pcbnew.FromMM(size)))
        t.SetTextThickness(pcbnew.FromMM(size * 0.15))
        if layer == pcbnew.B_SilkS:
            t.SetMirrored(True)
        self.board.Add(t)


def point_segment_distance(px, py, x1, y1, x2, y2):
    dx, dy = x2 - x1, y2 - y1
    length2 = dx * dx + dy * dy
    t = 0 if length2 == 0 else max(0, min(1, ((px - x1) * dx + (py - y1) * dy) / length2))
    return math.hypot(px - (x1 + t * dx), py - (y1 + t * dy))


def segment_distance(a, b):
    # Tracks here are horizontal, vertical or short doglegs; end-point checks
    # plus a crossing test are exact for non-intersecting segments.
    if segments_cross(a, b):
        return 0
    return min(
        point_segment_distance(a[0], a[1], *b),
        point_segment_distance(a[2], a[3], *b),
        point_segment_distance(b[0], b[1], *a),
        point_segment_distance(b[2], b[3], *a),
    )


def segments_cross(a, b):
    def orient(p, q, r):
        v = (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
        return (v > 1e-9) - (v < -1e-9)

    p1, p2, p3, p4 = (a[0], a[1]), (a[2], a[3]), (b[0], b[1]), (b[2], b[3])
    return orient(p1, p2, p3) * orient(p1, p2, p4) < 0 and orient(p3, p4, p1) * orient(p3, p4, p2) < 0


def pad(fp, number):
    for p in fp.Pads():
        if p.GetNumber() == str(number):
            return at(p.GetPosition())
    sys.exit(f"{fp.GetReference()} has no pad {number}")


def place_keys(b, layout):
    keys = []
    for i, k in enumerate(layout["keys"], start=1):
        cx, cy = (k["x"] + k["w"] / 2) * Q, (k["y"] + 0.5) * U
        row, col = k["row"], k["col"]
        sw = b.footprint("Button_Switch_Keyboard", f"SW_Cherry_MX_{SWITCH_FOOTPRINT[k['w']]}_PCB", f"SW{i}", k["label"])
        sw.SetPosition(mm(cx - SWITCH_CENTRE_FROM_PIN1[0], cy - SWITCH_CENTRE_FROM_PIN1[1]))
        sw.Value().SetVisible(False)
        sw.Reference().SetVisible(False)

        d = b.footprint("Diode_SMD", "D_SOD-123", f"D{i}", "1N4148W")
        d.SetLayerAndFlip(pcbnew.B_Cu)
        d.SetPosition(mm(cx + DIODE_X, cy - 3.5))
        # Anode (pad 2) up, level with switch pin 1; cathode (pad 1) down.
        for angle in (90, -90, 270, -270):
            d.SetOrientationDegrees(angle)
            if pad(d, 2)[1] < pad(d, 1)[1]:
                break
        d.Reference().SetVisible(False)
        d.Value().SetVisible(False)

        link = f"D{i}_A"
        for p in sw.Pads():
            if p.GetNumber() == "1":
                p.SetNet(b.net(link))
            elif p.GetNumber() == "2":
                p.SetNet(b.net(f"COL{col}"))
        for p in d.Pads():
            p.SetNet(b.net(link if p.GetNumber() == "2" else f"ROW{row}"))
        b.record_pads(sw)
        b.record_pads(d)
        keys.append({"label": k["label"], "row": row, "col": col, "cx": cx, "cy": cy, "sw": sw, "d": d, "link": link})
    return keys


def route_keys(b, keys):
    """Switch pin 1 to diode anode, and diode cathode down to the row trace."""
    for k in keys:
        p1, anode, cathode = pad(k["sw"], 1), pad(k["d"], 2), pad(k["d"], 1)
        b.track([p1, (anode[0], p1[1]), anode], k["link"], "B")
        b.track([cathode, (cathode[0], k["cy"] + ROW_TRACE_DY)], f"ROW{k['row']}", "B")


def route_rows(b, keys, bus_x):
    """Each row: one B.Cu trace under its keys, out to its bus line right of the board."""
    for row in sorted({k["row"] for k in keys}):
        ks = [k for k in keys if k["row"] == row]
        y = ks[0]["cy"] + ROW_TRACE_DY
        left = min(pad(k["d"], 1)[0] for k in ks)
        b.track([(left, y), (bus_x[row], y)], f"ROW{row}", "B")


def route_columns(b, keys):
    """Each column on F.Cu: down from pin 2 of one key to pin 2 of the next row's key."""
    for col in sorted({k["col"] for k in keys}):
        ks = sorted((k for k in keys if k["col"] == col), key=lambda k: k["row"])
        for upper, lower in zip(ks, ks[1:]):
            top, bottom = pad(upper["sw"], 2), pad(lower["sw"], 2)
            down_x = upper["cx"] + COL_DOWN_DX
            boundary = (upper["cy"] + lower["cy"]) / 2
            for dy in (0, 1.4, -1.4, 2.0, -2.0):
                jog = boundary + dy
                path = [top, (down_x, top[1] + 0.7), (down_x, jog), (bottom[0], jog), bottom]
                if b.clear(path, f"COL{col}", "F"):
                    b.track(path, f"COL{col}", "F")
                    break
            else:
                sys.exit(f"no clear route for COL{col} from {upper['label']} to {lower['label']}")


def place_pico(b, keys_top):
    pico = b.footprint("Module", "RaspberryPi_Pico_Common_THT", "U1", "Raspberry Pi Pico")
    # USB end to the left board edge: pin 1 (GP0) bottom-left, pin 40 top-left.
    for angle in (90, -90, 180, 0):
        pico.SetOrientationDegrees(angle)
        (x1, y1), (x40, y40), (x20, _) = pad(pico, 1), pad(pico, 40), pad(pico, 20)
        if abs(x1 - x40) < 0.01 and y1 > y40 and x20 > x1:
            break
    # Pin 1 sits 1.37 mm in from the Pico's USB end; the bottom header row
    # 1.61 mm in from its long edge, with room for the column lanes below it.
    x1, y1 = pad(pico, 1)
    dx, dy = -PICO_LEFT_MARGIN + 1.37 - x1, keys_top - 13.0 - y1
    pico.Move(pcbnew.VECTOR2I(pcbnew.FromMM(dx), pcbnew.FromMM(dy)))
    b.record_pads(pico)
    return pico


def route_pico(b, keys, pico, pins, bus_x):
    rows_pins, cols_pins = pins["rows"], pins["cols"]
    nets = {gpio: f"COL{c}" for c, gpio in enumerate(cols_pins)} | {gpio: f"ROW{r}" for r, gpio in enumerate(rows_pins)}
    for gpio, net in nets.items():
        for p in pico.Pads():
            if p.GetNumber() == str(PICO_PAD[gpio]):
                p.SetNet(b.net(net))
    bottom_y = pad(pico, PICO_PAD[cols_pins[0]])[1]
    top_y = pad(pico, PICO_PAD[rows_pins[0]])[1]
    by_col = {}
    for k in keys:
        if k["row"] == 0:
            by_col[k["col"]] = k
    # Columns wired to the bottom header: lane c sits higher the larger c is,
    # so no column crosses another (pins and keys both run left to right).
    bottom = [c for c, gpio in enumerate(cols_pins) if abs(pad(pico, PICO_PAD[gpio])[1] - bottom_y) < 0.01]
    for c in bottom:
        lane = -1.2 - LANE_PITCH * c
        start, target = pad(by_col[c]["sw"], 2), pad(pico, PICO_PAD[cols_pins[c]])
        b.track([start, (start[0], lane), (target[0], lane), target], f"COL{c}", "F")
    # Any other column comes up the right of the Pico and in along the top header row.
    for c in set(range(len(cols_pins))) - set(bottom):
        start, target = pad(by_col[c]["sw"], 2), pad(pico, PICO_PAD[cols_pins[c]])
        b.track([start, (start[0], target[1]), target], f"COL{c}", "F")
    # Rows: bus lines on B.Cu up the right edge, lanes above the Pico, down to
    # the top header. Row 0 has the lowest lane and the rightmost pin.
    for row, gpio in enumerate(rows_pins):
        lane = top_y - 2.6 - LANE_PITCH * row
        y = next(k["cy"] for k in keys if k["row"] == row) + ROW_TRACE_DY
        target = pad(pico, PICO_PAD[gpio])
        b.track([(bus_x[row], y), (bus_x[row], lane), (target[0], lane), target], f"ROW{row}", "B")
    return top_y - 2.6 - LANE_PITCH * (len(rows_pins) - 1)


def mounting_holes(b, holes):
    for i, (x, y) in enumerate(holes, start=1):
        h = b.footprint("MountingHole", "MountingHole_3.2mm_M3", f"H{i}", "M3")
        h.SetPosition(mm(x, y))
        h.Reference().SetVisible(False)
        h.Value().SetVisible(False)
        b.record_pads(h)


def main(layout_path, out_path):
    with open(layout_path) as f:
        layout = json.load(f)
    pins = {"rows": layout["rows"], "cols": layout["cols"]}
    b = Board()
    keys = place_keys(b, layout)
    right_edge = max((k["x"] + k["w"]) * Q for k in layout["keys"])
    bus_x = [right_edge + 1.5 + LANE_PITCH * r for r in range(len(pins["rows"]))]
    pico = place_pico(b, 0.0)

    route_keys(b, keys)
    route_rows(b, keys, bus_x)
    route_columns(b, keys)
    board_top = route_pico(b, keys, pico, pins, bus_x) - 3.0

    bottom = (max(k["y"] for k in layout["keys"]) + 1) * U
    right = bus_x[-1] + 8.0
    # Corners and the strip between the keys and the Pico, clear of every trace.
    mounting_holes(b, [(-4.0, bottom - 4.0), (right - 4.0, bottom - 4.0), (100.0, -20.0), (250.0, -20.0),
                       (right - 4.0, -20.0)])
    b.outline(-PICO_LEFT_MARGIN, board_top, right, bottom + 6.0)
    b.text("C64 USB Keyboard", 160.0, -26.0, 2.0)
    b.text("C64 USB Keyboard  rows: B.Cu  cols: F.Cu  diodes: 1N4148W SOD-123", 175.0, bottom + 3.0, 1.2, pcbnew.B_SilkS)

    ds = b.board.GetDesignSettings()
    ds.SetCopperLayerCount(2)
    b.board.Save(out_path)
    print(f"{len(keys)} keys, {len(b.segments)} track segments -> {out_path}")
    print(f"board {right + PICO_LEFT_MARGIN:.1f} x {bottom + 6.0 - board_top:.1f} mm")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
