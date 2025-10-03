use asynckb_spin::emulator::{EmuInput, EmuOutput, init_emulator};
use embassy_executor::Spawner;

pub use asynckb::*;
use ratatui::buffer;

static INPUT: static_cell::StaticCell<EmuInput> = static_cell::StaticCell::new();
static OUTPUTS: static_cell::StaticCell<[EmuOutput; 2]> = static_cell::StaticCell::new();

static CHANNEL: static_cell::ConstStaticCell<EventChannel> =
    static_cell::ConstStaticCell::new(EventChannel::new());

#[embassy_executor::main]
async fn main(spawner: Spawner) {
    let (output_pins, [input_pin]) = init_emulator();

    static CURRENT_OUTPUT_PIN: core::sync::atomic::AtomicU8 = core::sync::atomic::AtomicU8::new(0);

    let channel = CHANNEL.take();

    let sender = channel.sender();
    let reciever = channel.receiver();

    let output_pins = OUTPUTS.init(output_pins);
    let input_pin = INPUT.init(input_pin);

    spawner
        .spawn(process_input_task(input_pin, &CURRENT_OUTPUT_PIN, sender))
        .unwrap();

    spawner
        .spawn(output_pin_toggle_task(output_pins, &CURRENT_OUTPUT_PIN))
        .unwrap();

    print_task(&reciever).await;
}

#[embassy_executor::task]
async fn process_input_task(
    input: &'static mut EmuInput,
    current_output_pin: &'static core::sync::atomic::AtomicU8,
    event_sender: EventSender<'static>,
) {
    process_input(input, current_output_pin, event_sender).await
}

#[embassy_executor::task]
async fn output_pin_toggle_task(
    output_pins: &'static mut [EmuOutput; 2],
    current_output_pin: &'static core::sync::atomic::AtomicU8,
) {
    const COL_POLL_TIME: u64 = 100;

    output_pin_toggle::<COL_POLL_TIME, _>(output_pins, current_output_pin).await
}
