#![no_std]
#![no_main]
#![deny(
    clippy::mem_forget,
    reason = "mem::forget is generally not safe to do with esp_hal types, especially those \
    holding buffers for the duration of a data transfer."
)]

use esp_hal::clock::CpuClock;
use esp_hal::main;
use esp_hal::time::{Duration, Instant};
use esp_println::{print, println};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

// This creates a default app-descriptor required by the esp-idf bootloader.
// For more information see: <https://docs.espressif.com/projects/esp-idf/en/stable/esp32/api-reference/system/app_image_format.html#application-description>
esp_bootloader_esp_idf::esp_app_desc!();

#[main]
fn main() -> ! {
    // generator version: 0.5.0

    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let peripherals = esp_hal::init(config);

    let (input_pin, mut output_pins) = {
        let mut output_pins = [
            esp_hal::gpio::Output::new(
                peripherals.GPIO9,
                esp_hal::gpio::Level::Low,
                esp_hal::gpio::OutputConfig::default()
                    .with_drive_strength(esp_hal::gpio::DriveStrength::_5mA),
            ),
            esp_hal::gpio::Output::new(
                peripherals.GPIO6,
                esp_hal::gpio::Level::Low,
                esp_hal::gpio::OutputConfig::default()
                    .with_drive_strength(esp_hal::gpio::DriveStrength::_5mA),
            ),
        ];

        let input_pin = esp_hal::gpio::Input::new(
            peripherals.GPIO20,
            esp_hal::gpio::InputConfig::default().with_pull(esp_hal::gpio::Pull::Down),
        );

        output_pins.iter_mut().for_each(|p| {
            let _ = p.set_low();
        });
        (input_pin, output_pins)
    };

    output_pins[0].set_high();
    let mut output_pin = 0;

    const COL_POLL_TIME: u64 = 100;
    loop {
        let delay_start = Instant::now();
        let mut pressed = false;

        while delay_start.elapsed() < Duration::from_millis(COL_POLL_TIME) {
            match (input_pin.is_high(), pressed, output_pin) {
                (true, false, pin) => {
                    //Input pin is high but it has not been in pressed state before
                    match pin {
                        0 => {
                            print!("👍");
                        }
                        1 => {
                            print!("👎");
                        }
                        _ => unreachable!(),
                    }

                    pressed = true;
                }
                (false, true, _) => {
                    //Not pressed anymore
                    pressed = false;
                }
                _ => {}
            }
        }

        // Change output pin index
        output_pin = (output_pin + 1) % 2;

        // Toggle output pins
        for pin in output_pins.iter_mut() {
            pin.toggle();
        }
    }
}
