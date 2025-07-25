#![no_std]
#![no_main]
#![deny(
    clippy::mem_forget,
    reason = "mem::forget is generally not safe to do with esp_hal types, especially those \
    holding buffers for the duration of a data transfer."
)]

use core::sync::atomic::AtomicU8;

use embassy_executor::Spawner;
use embassy_time::{Duration, Timer};
use esp_hal::clock::CpuClock;
use esp_hal::timer::systimer::SystemTimer;
use static_cell::StaticCell;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

// This creates a default app-descriptor required by the esp-idf bootloader.
// For more information see: <https://docs.espressif.com/projects/esp-idf/en/stable/esp32/api-reference/system/app_image_format.html#application-description>
esp_bootloader_esp_idf::esp_app_desc!();

enum PrintEvent {
    ThumbsUp,
    ThumbsDown,
}

type EventChannel =
    embassy_sync::channel::Channel<embassy_sync::blocking_mutex::raw::NoopRawMutex, PrintEvent, 10>;
type EventSender<'a> = embassy_sync::channel::Sender<
    'a,
    embassy_sync::blocking_mutex::raw::NoopRawMutex,
    PrintEvent,
    10,
>;
type EventReciever<'a> = embassy_sync::channel::Receiver<
    'a,
    embassy_sync::blocking_mutex::raw::NoopRawMutex,
    PrintEvent,
    10,
>;

struct OutputCtx {}

static INPUT: static_cell::StaticCell<esp_hal::gpio::Input> = static_cell::StaticCell::new();
static OUTPUTS: static_cell::StaticCell<[esp_hal::gpio::Output; 2]> =
    static_cell::StaticCell::new();

static CHANNEL: static_cell::ConstStaticCell<EventChannel> =
    static_cell::ConstStaticCell::new(EventChannel::new());

#[esp_hal_embassy::main]
async fn main(spawner: Spawner) {
    // generator version: 0.5.0

    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let peripherals = esp_hal::init(config);

    let timer0 = SystemTimer::new(peripherals.SYSTIMER);
    esp_hal_embassy::init(timer0.alarm0);

    let input_pin = esp_hal::gpio::Input::new(
        peripherals.GPIO20,
        esp_hal::gpio::InputConfig::default().with_pull(esp_hal::gpio::Pull::Down),
    );
    let input_pin = INPUT.init(input_pin);

    let output_pins = {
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

        output_pins.iter_mut().for_each(|p| {
            p.set_low();
        });
        output_pins
    };

    let output_pins = OUTPUTS.init(output_pins);

    static CURRENT_OUTPUT_PIN: AtomicU8 = core::sync::atomic::AtomicU8::new(0);

    let channel = CHANNEL.take();

    let sender = channel.sender();
    let reciever = channel.receiver();

    spawner
        .spawn(process_input(input_pin, &CURRENT_OUTPUT_PIN, sender))
        .unwrap();

    spawner
        .spawn(output_pin_toggle(output_pins, &CURRENT_OUTPUT_PIN))
        .unwrap();

    loop {
        match reciever.receive().await {
            PrintEvent::ThumbsUp => {
                esp_println::print!("👍");
            }
            PrintEvent::ThumbsDown => {
                esp_println::print!("👎");
            }
        }
    }

    // for inspiration have a look at the examples at https://github.com/esp-rs/esp-hal/tree/esp-hal-v1.0.0-rc.0/examples/src/bin
}

#[embassy_executor::task]
async fn process_input(
    input: &'static mut esp_hal::gpio::Input<'static>,
    current_output_pin: &'static core::sync::atomic::AtomicU8,
    event_sender: EventSender<'static>,
) {
    let mut pressed = false;
    loop {
        input.wait_for_any_edge().await;
        match (
            input.is_high(),
            pressed,
            current_output_pin.load(core::sync::atomic::Ordering::Relaxed),
        ) {
            (true, false, pin) => {
                event_sender
                    .send(match pin {
                        0 => PrintEvent::ThumbsUp,
                        1 => PrintEvent::ThumbsDown,
                        _ => unreachable!(),
                    })
                    .await;
            }
            (false, true, _) => {
                pressed = false;
            }
            _ => {}
        }
    }
}

#[embassy_executor::task]
async fn output_pin_toggle(
    output_pins: &'static mut [esp_hal::gpio::Output<'static>; 2],
    current_output_pin: &'static core::sync::atomic::AtomicU8,
) {
    const COL_POLL_TIME: u64 = 100;

    let mut current_column_pin = 0;
    output_pins[0].set_high();

    loop {
        embassy_time::Timer::after_millis(COL_POLL_TIME).await;
        current_column_pin = (current_column_pin + 1) % 2;
        for pin in output_pins.iter_mut() {
            pin.toggle();
        }
        current_output_pin.store(current_column_pin, core::sync::atomic::Ordering::Relaxed);
    }
}
