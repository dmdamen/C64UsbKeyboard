#!/usr/bin/env bash
# Runs in the KiCad container (./dev pcb): generates the board from
# build/layout.json, fails on any DRC error or unconnected pad, then exports
# fab outputs and renders.
set -euo pipefail
cd "$(dirname "$0")"
out=build
pcb=$out/c64-usb-keyboard.kicad_pcb
export HOME=/tmp  # kicad-cli writes its settings there

python3 generate.py $out/layout.json $pcb

kicad-cli pcb drc --severity-error --format json -o $out/drc.json $pcb > /dev/null
python3 - $out/drc.json <<'PY'
import json, sys
r = json.load(open(sys.argv[1]))
problems = r.get("violations", []) + r.get("unconnected_items", [])
for v in problems[:40]:
    where = "; ".join(f"{i['description']} @ ({i['pos']['x']:.2f},{i['pos']['y']:.2f})" for i in v.get("items", []))
    print(f"DRC {v['type']}: {v['description']} -- {where}")
print(f"DRC: {len(r.get('violations', []))} errors, {len(r.get('unconnected_items', []))} unconnected")
sys.exit(1 if problems else 0)
PY

rm -rf $out/gerbers && mkdir -p $out/gerbers
kicad-cli pcb export gerbers -o $out/gerbers/ $pcb > /dev/null
kicad-cli pcb export drill -o $out/gerbers/ $pcb > /dev/null
(cd $out/gerbers && rm -f ../c64-usb-keyboard-gerbers.zip && python3 -m zipfile -c ../c64-usb-keyboard-gerbers.zip *)
kicad-cli pcb render --side top --width 2400 --height 960 --zoom 2.4 -o $out/top.png $pcb > /dev/null
kicad-cli pcb render --side bottom --width 2400 --height 960 --zoom 2.4 -o $out/bottom.png $pcb > /dev/null
ls -l $out/c64-usb-keyboard-gerbers.zip $out/*.png
