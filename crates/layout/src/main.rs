//! Prints the key layout and matrix pins as JSON on stdout; hardware/generate.py
//! reads it to place the switches and wire the Pico.

fn main() {
    let mut json = String::new();
    c64_usb_keyboard_core::layout::write_json(&mut json).expect("formatting into a String");
    print!("{json}");
}
