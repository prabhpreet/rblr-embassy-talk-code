#[macro_use]
extern crate std;
pub use asynckb::*;
use asynckb_spin::emulator::{EmuInput, EmuOutput, init_emulator};
use embassy_executor::Spawner;
use ratatui::buffer;
use std::prelude::rust_2024::*;
static INPUT: static_cell::StaticCell<EmuInput> = static_cell::StaticCell::new();
static OUTPUTS: static_cell::StaticCell<[EmuOutput; 2]> = static_cell::StaticCell::new();
static CHANNEL: static_cell::ConstStaticCell<EventChannel> =
    static_cell::ConstStaticCell::new(EventChannel::new());
#[doc(hidden)]
fn ____embassy_main_task(spawner: Spawner) -> impl ::core::future::Future<Output = ()> {
    #[allow(clippy::future_not_send)]
    async fn ____embassy_main_task_inner_function(spawner: Spawner) {
        let (output_pins, [input_pin]) = init_emulator();
        static CURRENT_OUTPUT_PIN: core::sync::atomic::AtomicU8 =
            core::sync::atomic::AtomicU8::new(0);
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
    { ____embassy_main_task_inner_function(spawner) }
}
#[allow(clippy::future_not_send)]
fn __embassy_main(spawner: Spawner) -> ::embassy_executor::SpawnToken<impl Sized> {
    const fn __task_pool_get<F, Args, Fut>(
        _: F,
    ) -> &'static ::embassy_executor::raw::TaskPool<Fut, POOL_SIZE>
    where
        F: ::embassy_executor::_export::TaskFn<Args, Fut = Fut>,
        Fut: ::core::future::Future + 'static,
    {
        unsafe { &*POOL.get().cast() }
    }
    const POOL_SIZE: usize = 1;
    static POOL: ::embassy_executor::_export::TaskPoolHolder<
        {
            ::embassy_executor::_export::task_pool_size::<_, _, _, POOL_SIZE>(____embassy_main_task)
        },
        {
            ::embassy_executor::_export::task_pool_align::<_, _, _, POOL_SIZE>(
                ____embassy_main_task,
            )
        },
    > = unsafe {
        ::core::mem::transmute(::embassy_executor::_export::task_pool_new::<
            _,
            _,
            _,
            POOL_SIZE,
        >(____embassy_main_task))
    };
    unsafe {
        __task_pool_get(____embassy_main_task)
            ._spawn_async_fn(move || ____embassy_main_task(spawner))
    }
}
fn main() -> ! {
    unsafe fn __make_static<T>(t: &mut T) -> &'static mut T {
        ::core::mem::transmute(t)
    }
    let mut executor = ::embassy_executor::Executor::new();
    let executor = unsafe { __make_static(&mut executor) };
    executor.run(|spawner| {
        spawner.must_spawn(__embassy_main(spawner));
    })
}
#[doc(hidden)]
fn __process_input_task_task(
    input: &'static mut EmuInput,
    current_output_pin: &'static core::sync::atomic::AtomicU8,
    event_sender: EventSender<'static>,
) -> impl ::core::future::Future<Output = ()> {
    async fn __process_input_task_task_inner_function(
        input: &'static mut EmuInput,
        current_output_pin: &'static core::sync::atomic::AtomicU8,
        event_sender: EventSender<'static>,
    ) {
        process_input(input, current_output_pin, event_sender).await
    }
    { __process_input_task_task_inner_function(input, current_output_pin, event_sender) }
}
fn process_input_task(
    input: &'static mut EmuInput,
    current_output_pin: &'static core::sync::atomic::AtomicU8,
    event_sender: EventSender<'static>,
) -> ::embassy_executor::SpawnToken<impl Sized> {
    const fn __task_pool_get<F, Args, Fut>(
        _: F,
    ) -> &'static ::embassy_executor::raw::TaskPool<Fut, POOL_SIZE>
    where
        F: ::embassy_executor::_export::TaskFn<Args, Fut = Fut>,
        Fut: ::core::future::Future + 'static,
    {
        unsafe { &*POOL.get().cast() }
    }
    const POOL_SIZE: usize = 1;
    static POOL: ::embassy_executor::_export::TaskPoolHolder<
        {
            ::embassy_executor::_export::task_pool_size::<_, _, _, POOL_SIZE>(
                __process_input_task_task,
            )
        },
        {
            ::embassy_executor::_export::task_pool_align::<_, _, _, POOL_SIZE>(
                __process_input_task_task,
            )
        },
    > = unsafe {
        ::core::mem::transmute(::embassy_executor::_export::task_pool_new::<
            _,
            _,
            _,
            POOL_SIZE,
        >(__process_input_task_task))
    };
    unsafe {
        __task_pool_get(__process_input_task_task)._spawn_async_fn(move || {
            __process_input_task_task(input, current_output_pin, event_sender)
        })
    }
}
#[doc(hidden)]
fn __output_pin_toggle_task_task(
    output_pins: &'static mut [EmuOutput; 2],
    current_output_pin: &'static core::sync::atomic::AtomicU8,
) -> impl ::core::future::Future<Output = ()> {
    async fn __output_pin_toggle_task_task_inner_function(
        output_pins: &'static mut [EmuOutput; 2],
        current_output_pin: &'static core::sync::atomic::AtomicU8,
    ) {
        const COL_POLL_TIME: u64 = 100;
        output_pin_toggle::<COL_POLL_TIME, _>(output_pins, current_output_pin).await
    }
    { __output_pin_toggle_task_task_inner_function(output_pins, current_output_pin) }
}
fn output_pin_toggle_task(
    output_pins: &'static mut [EmuOutput; 2],
    current_output_pin: &'static core::sync::atomic::AtomicU8,
) -> ::embassy_executor::SpawnToken<impl Sized> {
    const fn __task_pool_get<F, Args, Fut>(
        _: F,
    ) -> &'static ::embassy_executor::raw::TaskPool<Fut, POOL_SIZE>
    where
        F: ::embassy_executor::_export::TaskFn<Args, Fut = Fut>,
        Fut: ::core::future::Future + 'static,
    {
        unsafe { &*POOL.get().cast() }
    }
    const POOL_SIZE: usize = 1;
    static POOL: ::embassy_executor::_export::TaskPoolHolder<
        {
            ::embassy_executor::_export::task_pool_size::<_, _, _, POOL_SIZE>(
                __output_pin_toggle_task_task,
            )
        },
        {
            ::embassy_executor::_export::task_pool_align::<_, _, _, POOL_SIZE>(
                __output_pin_toggle_task_task,
            )
        },
    > = unsafe {
        ::core::mem::transmute(::embassy_executor::_export::task_pool_new::<
            _,
            _,
            _,
            POOL_SIZE,
        >(__output_pin_toggle_task_task))
    };
    unsafe {
        __task_pool_get(__output_pin_toggle_task_task)
            ._spawn_async_fn(move || __output_pin_toggle_task_task(output_pins, current_output_pin))
    }
}
