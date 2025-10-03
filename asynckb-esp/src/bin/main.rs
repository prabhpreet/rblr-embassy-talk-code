#![no_std]
#![no_main]
#[macro_use]
extern crate core;
use core::prelude::rust_2021::*;
#[unsafe(export_name = "esp_app_desc")]
#[unsafe(link_section = ".rodata_desc.appdesc")]
pub static ESP_APP_DESC: ::esp_bootloader_esp_idf::EspAppDesc =
    ::esp_bootloader_esp_idf::EspAppDesc::new_internal(
        "0.1.0",
        "asynckb",
        ::esp_bootloader_esp_idf::BUILD_TIME,
        ::esp_bootloader_esp_idf::BUILD_DATE,
        ::esp_bootloader_esp_idf::ESP_IDF_COMPATIBLE_VERSION,
        0,
        u16::MAX,
        ::esp_bootloader_esp_idf::MMU_PAGE_SIZE,
    );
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
#[doc(hidden)]
#[doc(hidden)]
async fn ____embassy_main_task(spawner: Spawner) {
    {
        let (output_pins, input_pin) = init();
        let input_pin = INPUT.init(input_pin);
        let output_pins = OUTPUTS.init(output_pins);
        static CURRENT_OUTPUT_PIN: core::sync::atomic::AtomicU8 =
            core::sync::atomic::AtomicU8::new(0);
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
}
#[doc(hidden)]
fn __embassy_main(spawner: Spawner) -> ::embassy_executor::SpawnToken<impl Sized> {
    const POOL_SIZE: usize = 1;
    static POOL: ::embassy_executor::_export::TaskPoolRef =
        ::embassy_executor::_export::TaskPoolRef::new();
    unsafe {
        POOL.get::<_, POOL_SIZE>()
            ._spawn_async_fn(move || ____embassy_main_task(spawner))
    }
}
#[doc(hidden)]
unsafe fn __make_static<T>(t: &mut T) -> &'static mut T {
    ::core::mem::transmute(t)
}
#[allow(non_snake_case)]
#[export_name = "main"]
pub fn __risc_v_rt__main() -> ! {
    let mut executor = ::esp_hal_embassy::Executor::new();
    let executor = unsafe { __make_static(&mut executor) };
    executor.run(|spawner| {
        spawner.must_spawn(__embassy_main(spawner));
    })
}
const COL_POLL_TIME: u64 = 100;
#[doc(hidden)]
async fn __output_pin_toggle_task_task(
    output_pins: &'static mut [ESPOutput; 2],
    current_output_pin: &'static core::sync::atomic::AtomicU8,
) {
    output_pin_toggle::<COL_POLL_TIME, ESPOutput>(output_pins, current_output_pin).await
}
pub fn output_pin_toggle_task(
    output_pins: &'static mut [ESPOutput; 2],
    current_output_pin: &'static core::sync::atomic::AtomicU8,
) -> ::embassy_executor::SpawnToken<impl Sized> {
    const POOL_SIZE: usize = 1;
    static POOL: ::embassy_executor::_export::TaskPoolRef =
        ::embassy_executor::_export::TaskPoolRef::new();
    unsafe {
        POOL.get::<_, POOL_SIZE>()
            ._spawn_async_fn(move || __output_pin_toggle_task_task(output_pins, current_output_pin))
    }
}
#[doc(hidden)]
async fn __process_input_task_task(
    input: &'static mut ESPInput,
    current_output_pin: &'static core::sync::atomic::AtomicU8,
    event_sender: EventSender<'static>,
) {
    process_input(input, current_output_pin, event_sender).await
}
pub fn process_input_task(
    input: &'static mut ESPInput,
    current_output_pin: &'static core::sync::atomic::AtomicU8,
    event_sender: EventSender<'static>,
) -> ::embassy_executor::SpawnToken<impl Sized> {
    const POOL_SIZE: usize = 1;
    static POOL: ::embassy_executor::_export::TaskPoolRef =
        ::embassy_executor::_export::TaskPoolRef::new();
    unsafe {
        POOL.get::<_, POOL_SIZE>()._spawn_async_fn(move || {
            __process_input_task_task(input, current_output_pin, event_sender)
        })
    }
}
