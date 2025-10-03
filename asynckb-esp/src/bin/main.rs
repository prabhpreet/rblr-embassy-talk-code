#![no_std]
#![no_main]

// This creates a default app-descriptor required by the esp-idf bootloader.
// For more information see: <https://docs.espressif.com/projects/esp-idf/en/stable/esp32/api-reference/system/app_image_format.html#application-description>
esp_bootloader_esp_idf::esp_app_desc!();

use asynckb::*;
use embassy_executor::Spawner;
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

static INPUT: static_cell::StaticCell<ESPInput> = static_cell::StaticCell::new();
static OUTPUTS: static_cell::StaticCell<[ESPOutput; 2]> = static_cell::StaticCell::new();

static CHANNEL: static_cell::ConstStaticCell<EventChannel> =
    static_cell::ConstStaticCell::new(EventChannel::new());

#[esp_hal_embassy::main]
async fn main(spawner: Spawner) {
    let (output_pins, input_pin) = init();

    let input_pin = INPUT.init(input_pin);

    let output_pins = OUTPUTS.init(output_pins);

    static CURRENT_OUTPUT_PIN: core::sync::atomic::AtomicU8 = core::sync::atomic::AtomicU8::new(0);

    let channel = CHANNEL.take();

    let sender = channel.sender();
    let reciever = channel.receiver();

    spawner
        .spawn(process_input_task(input_pin, &CURRENT_OUTPUT_PIN, sender))
        .unwrap();

    spawner
        .spawn(output_pin_toggle_task(output_pins, &CURRENT_OUTPUT_PIN))
        .unwrap();

    print_task(&reciever).await;
}

const COL_POLL_TIME: u64 = 100;
#[embassy_executor::task]
pub async fn output_pin_toggle_task(
    output_pins: &'static mut [ESPOutput; 2],
    current_output_pin: &'static core::sync::atomic::AtomicU8,
) {
    output_pin_toggle::<COL_POLL_TIME, ESPOutput>(output_pins, current_output_pin).await
}

#[embassy_executor::task]
pub async fn process_input_task(
    input: &'static mut ESPInput,
    current_output_pin: &'static core::sync::atomic::AtomicU8,
    event_sender: EventSender<'static>,
) {
    process_input(input, current_output_pin, event_sender).await
}
