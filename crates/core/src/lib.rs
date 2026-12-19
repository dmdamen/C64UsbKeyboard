//! Everything the C64 USB Keyboard decides without touching hardware: where
//! each key sits on the PCB and in the switch matrix, debouncing, and the USB
//! HID boot-keyboard reports that VICE's positional keymap expects.
//!
//! The firmware only drives the matrix rows, reads the column pins and sends
//! the reports this crate builds; the PCB generator places the switches from
//! [`layout::KEYS`] (via the `c64-usb-keyboard-layout` tool).
#![cfg_attr(not(test), no_std)]

pub mod debounce;
pub mod keyboard;
pub mod layout;
