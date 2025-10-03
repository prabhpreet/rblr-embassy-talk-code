extern "Rust" {
    fn __rprint(s: &str);
}

pub fn print(s: &str) {
    unsafe {
        __rprint(s);
    }
}
pub enum PrintEvent {
    ThumbsUp,
    ThumbsDown,
}

pub trait MatrixInput {
    fn is_high(&self) -> bool;
    fn wait_for_any_edge(&mut self) -> impl core::future::Future<Output = ()>;
}

pub trait MatrixOutput {
    fn set_high(&mut self);
    fn set_low(&mut self);
}

pub const EVENT_CHANNEL_SIZE: usize = 10;

pub type EventChannel = embassy_sync::channel::Channel<
    embassy_sync::blocking_mutex::raw::NoopRawMutex,
    PrintEvent,
    EVENT_CHANNEL_SIZE,
>;

pub type EventSender<'a> = embassy_sync::channel::Sender<
    'a,
    embassy_sync::blocking_mutex::raw::NoopRawMutex,
    PrintEvent,
    EVENT_CHANNEL_SIZE,
>;

pub type EventReceiver<'a> = embassy_sync::channel::Receiver<
    'a,
    embassy_sync::blocking_mutex::raw::NoopRawMutex,
    PrintEvent,
    EVENT_CHANNEL_SIZE,
>;

pub async fn process_input<I: MatrixInput>(
    input: &'static mut I,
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

pub async fn output_pin_toggle<const P: u64, O: MatrixOutput>(
    output_pins: &'static mut [O; 2],
    current_output_pin: &'static core::sync::atomic::AtomicU8,
) {
    let mut current_column_pin = 0;
    output_pins[0].set_high();

    loop {
        embassy_time::Timer::after_millis(P).await;
        current_column_pin = (current_column_pin + 1) % 2;
        for (index, pin) in output_pins.iter_mut().enumerate() {
            let index = index as u8;
            if index == current_column_pin {
                pin.set_high();
            } else {
                pin.set_low();
            }
        }
        current_output_pin.store(current_column_pin, core::sync::atomic::Ordering::Relaxed);
    }
}

pub async fn print_task<'a>(reciever: &EventReceiver<'a>) {
    loop {
        match reciever.receive().await {
            PrintEvent::ThumbsUp => {
                print("👍");
            }
            PrintEvent::ThumbsDown => {
                print("👎");
            }
        }
    }
}
