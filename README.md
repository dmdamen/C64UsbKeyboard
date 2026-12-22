# C64 USB Keyboard

A mechanical keyboard with the Commodore 64 layout (Cherry MX switches) and a Raspberry Pi Pico, which
plugs into a PC over USB and drives a C64 emulator. It's built for VICE's positional keymap, so every key does
what its C64 legend says.

![PCB, top](docs/pcb-top.png)
![PCB, bottom](docs/pcb-bottom.png)

## How it works

- **Layout and key mapping** live in one place, the Rust crate `crates/core`: the 66 keys, their switch-matrix
  position (5 rows × 17 columns), the Pico pins, and the PC key each one sends. Its tests check every key
  against VICE's `C64/gtk3_pos.vkm`.
- **Firmware** (`firmware/`, Rust, RP2040): scans the matrix at 1 kHz, debounces each switch (5 ms) and sends
  USB HID boot-keyboard reports (6-key rollover). SHIFT LOCK latches left shift, like the C64's locking key;
  the Pico's LED shows when it is on.
- **PCB** (`hardware/generate.py`, KiCad 10): generated from the same layout, with switches, a diode per switch,
  the Pico and M3 mounting holes. It is routed deterministically (rows on the back, columns on the front) and
  must pass KiCad's DRC with no errors and no unconnected pads. Board: 368 × 140 mm, 2 layers.

| C64 key | PC key (VICE positional) | C64 key | PC key |
|---|---|---|---|
| ← | \` | RUN/STOP | Esc |
| + | - | : | ; |
| - | = | ; | ' |
| £ | End | = | Page Down |
| CLR/HOME | Home | RETURN | Enter |
| INST/DEL | Backspace | C= | Left Ctrl |
| CTRL | Tab | LSHIFT / RSHIFT | Left / Right Shift |
| @ | [ | CRSR ⇵ / ⇄ | Down / Right |
| * | ] | F1 F3 F5 F7 | F1 F3 F5 F7 |
| ↑ | \\ | RESTORE | Page Up |

Letters, digits and space send themselves; SHIFT + CRSR gives up/left, as on the C64.

## Parts

| Qty | Part |
|---|---|
| 1 | PCB: `hardware/build/c64-usb-keyboard-gerbers.zip` (any fab: 2 layers, 1.6 mm) |
| 1 | Raspberry Pi Pico (RP2040) + 2 × 20-pin 2.54 mm headers, mounted top side, USB to the left edge |
| 66 | Cherry MX-compatible switches, 5-pin (PCB mount) |
| 66 | 1N4148W diodes, SOD-123, on the back (cathode bar as on the silkscreen) |
| 1 + 1 | PCB-mount (screw-in) stabilizers: 2u (RETURN) and 6.25u (SPACE) |
| 66 | Keycaps: 56 × 1u, 8 × 1.5u (CTRL, RESTORE, both SHIFTs, F1/F3/F5/F7), 1 × 2u (RETURN), 1 × 6.25u (SPACE); 3D-printable ones below |
| 5 | M3 standoffs or screws for a case or bottom plate |

There is no switch plate. PCB-mount switches and screw-in stabilizers hold on their own.

### 3D-printed keycaps

`./dev keycaps` (`hardware/keycaps.py`, run by the FreeCAD flatpak) writes a flat-topped, DSA-like cap for
every key to `hardware/build/keycaps/`, with Cherry MX stems and stabilizer stems on RETURN and SPACE:
`<key>.stl` is the cap and `<key>-legend.stl` the 0.6 mm legend inlay. The STLs are print-ready (top face on
the bed, no supports). For two-colour legends, load a cap and its legend together as one object with two
parts and give the legend another filament; or print the cap alone and fill the debossed legend with paint.
`keycaps.FCStd` has the whole keyboard assembled. Print one cap first to check the stem fit and tune
`CROSS_LENGTH`/`CROSS_WIDTH` in the script if it is too tight or loose.

## Emulator setup (VICE)

1. Settings → Input devices → Keyboard: keymap type **Positional**.
2. Set the PC's keyboard layout to plain **US** while using it. VICE reads keys by the layout's symbols, so
   US-International dead keys (`'` and `` ` ``) or another layout swap some C64 keys.

## Build, test, flash

Everything runs in podman (`container/`); nothing is installed on the host.

```sh
./dev test        # fmt + clippy + tests with the 95% coverage gate
./dev check       # test + firmware + PCB DRC + mutation tests on the diff (before every commit)
./dev firmware    # target/c64-usb-keyboard.uf2
./dev flash       # hold BOOTSEL while plugging the Pico in, then run this (copies the UF2 to it)
./dev pcb         # hardware/build/: KiCad board, Gerbers + drill zip, renders
./dev layout      # the layout and matrix pins as JSON (run-local runs it on the host)
./dev mutants     # full mutation run of the core crate
```

Open `hardware/build/c64-usb-keyboard.kicad_pcb` in KiCad to inspect or tweak the board. Change the layout or the
pins in `crates/core/src/layout.rs`, not on the board: `./dev pcb` regenerates it.

USB ID: 1209:0001, the pid.codes test ID, fine for a private device.

## License

GPL-2.0-only. See [LICENSE](LICENSE).
