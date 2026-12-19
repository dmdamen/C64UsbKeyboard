//! RP2040 firmware: scans the 5x17 switch matrix at 1 kHz and sends USB HID
//! boot-keyboard reports. What the keys mean lives in c64-usb-keyboard-core;
//! this file is only pins and USB.
//!
//! Wiring (see hardware/): each switch connects its column to its row through
//! a diode whose cathode faces the row. Columns have pull-ups; the firmware
//! pulls one row low at a time and reads which columns follow it down.
#![no_std]
#![no_main]

use c64_usb_keyboard_core::keyboard::{Keyboard, Report};
use c64_usb_keyboard_core::layout::{COL_PINS, ROW_PINS, ROWS, columns_from_gpio};
use embedded_hal::digital::{OutputPin, PinState};
use panic_halt as _;
use rp2040_hal::gpio::FunctionSioOutput;
use rp2040_hal::{self as hal, Clock, pac};
use usb_device::class_prelude::UsbBusAllocator;
use usb_device::prelude::*;
use usbd_hid::descriptor::{KeyboardReport, SerializedDescriptor};
use usbd_hid::hid_class::HIDClass;

/// Second-stage bootloader for the Pico's W25Q16 flash.
#[unsafe(link_section = ".boot2")]
#[used]
pub static BOOT2: [u8; 256] = rp2040_boot2::BOOT_LOADER_W25Q080;

const XTAL_FREQ_HZ: u32 = 12_000_000;
/// pid.codes test VID/PID, free for private, non-distributed devices.
const USB_VID_PID: UsbVidPid = UsbVidPid(0x1209, 0x0001);
/// Time for a row's level to reach the column inputs before they are read.
const SETTLE_US: u32 = 5;
const SCAN_PERIOD_US: u64 = 1_000;

#[hal::entry]
fn main() -> ! {
    let mut pac = pac::Peripherals::take().unwrap();
    let mut watchdog = hal::Watchdog::new(pac.WATCHDOG);
    let clocks = hal::clocks::init_clocks_and_plls(
        XTAL_FREQ_HZ,
        pac.XOSC,
        pac.CLOCKS,
        pac.PLL_SYS,
        pac.PLL_USB,
        &mut pac.RESETS,
        &mut watchdog,
    )
    .unwrap();
    let timer = hal::Timer::new(pac.TIMER, &mut pac.RESETS, &clocks);
    let sio = hal::Sio::new(pac.SIO);
    let pins = hal::gpio::Pins::new(pac.IO_BANK0, pac.PADS_BANK0, sio.gpio_bank0, &mut pac.RESETS);

    // GP0-GP21 by number, all starting as pulled-up inputs, so the pin lists
    // in the core crate are the only place that says which GPIO is a row or
    // a column.
    macro_rules! inputs {
        ($($gpio:ident),*) => { [$(Some(pins.$gpio.into_pull_up_input().into_dyn_pin())),*] };
    }
    let mut gpios = inputs!(
        gpio0, gpio1, gpio2, gpio3, gpio4, gpio5, gpio6, gpio7, gpio8, gpio9, gpio10, gpio11, gpio12, gpio13, gpio14,
        gpio15, gpio16, gpio17, gpio18, gpio19, gpio20, gpio21
    );
    let mut take = |gpio: u8| gpios[gpio as usize].take().expect("matrix pin used twice or not wired");
    for &gpio in &COL_PINS {
        take(gpio); // stays a pulled-up input
    }
    let mut rows = ROW_PINS.map(|gpio| {
        let mut row = take(gpio)
            .try_into_function::<FunctionSioOutput>()
            .unwrap_or_else(|_| panic!("GP{gpio} cannot be an SIO output"));
        row.set_high().unwrap();
        row
    });
    let mut led = pins.gpio25.into_push_pull_output();

    let usb_bus = UsbBusAllocator::new(hal::usb::UsbBus::new(
        pac.USBCTRL_REGS,
        pac.USBCTRL_DPRAM,
        clocks.usb_clock,
        true,
        &mut pac.RESETS,
    ));
    let mut hid = HIDClass::new(&usb_bus, KeyboardReport::desc(), 1);
    let mut usb = UsbDeviceBuilder::new(&usb_bus, USB_VID_PID)
        .strings(&[StringDescriptors::default()
            .manufacturer("dmdamen")
            .product("C64 USB Keyboard")
            .serial_number("C64KB-1")])
        .unwrap()
        .device_class(0)
        .build();

    let settle_cycles = clocks.system_clock.freq().to_MHz() * SETTLE_US;
    let mut keyboard = Keyboard::new();
    let mut pending: Option<Report> = None;
    let mut next_scan = timer.get_counter();
    loop {
        usb.poll(&mut [&mut hid]);

        if let Some(report) = pending
            && hid.push_input(&to_hid(report)).is_ok()
        {
            pending = None;
        }

        let now = timer.get_counter();
        if now < next_scan {
            continue;
        }
        next_scan = now + hal::fugit::MicrosDurationU64::micros(SCAN_PERIOD_US);

        let mut raw = [0; ROWS];
        for (row, pin) in raw.iter_mut().zip(&mut rows) {
            pin.set_low().unwrap();
            hal::arch::delay(settle_cycles);
            *row = columns_from_gpio(hal::Sio::read_bank0());
            pin.set_high().unwrap();
        }
        if let Some(report) = keyboard.update(&raw) {
            // A newer state replaces one the host has not taken yet: only the
            // latest matters for a keyboard.
            pending = Some(report);
        }
        led.set_state(PinState::from(keyboard.shift_locked())).unwrap();
    }
}

fn to_hid(r: Report) -> KeyboardReport {
    KeyboardReport { modifier: r[0], reserved: r[1], leds: 0, keycodes: [r[2], r[3], r[4], r[5], r[6], r[7]] }
}
