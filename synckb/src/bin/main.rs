#![no_std]
#![no_main]
#![deny(
    clippy::mem_forget,
    reason = "mem::forget is generally not safe to do with esp_hal types, especially those \
    holding buffers for the duration of a data transfer."
)]

use core::cell::RefCell;
use esp_hal::clock::CpuClock;
use esp_hal::main;
use esp_hal::time::Duration;
use esp_hal::timer::PeriodicTimer;
use esp_println::print;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

esp_bootloader_esp_idf::esp_app_desc!();

enum Event {
    KeyPress,
    KeyRelease,
}

struct TimerInterruptCtx<'a> {
    outputs: [esp_hal::gpio::Output<'a>; 2],
    timer: PeriodicTimer<'a, esp_hal::Blocking>,
    current_output_idx: usize,
}

static INPUT: critical_section::Mutex<RefCell<Option<esp_hal::gpio::Input>>> =
    critical_section::Mutex::new(RefCell::new(None));
static QUEUE: heapless::mpmc::MpMcQueue<Event, 4> = heapless::mpmc::MpMcQueue::new();

// Context needed for timer interrupt
static TIMER_INT_CTX: critical_section::Mutex<RefCell<Option<TimerInterruptCtx>>> =
    critical_section::Mutex::new(RefCell::new(None));

#[main]
fn main() -> ! {
    // generator version: 0.5.0

    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let peripherals = esp_hal::init(config);

    let mut input_pin = esp_hal::gpio::Input::new(
        peripherals.GPIO20,
        esp_hal::gpio::InputConfig::default().with_pull(esp_hal::gpio::Pull::Down),
    );

    let mut output_pins = {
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

    const COL_POLL_TIME: u64 = 100;
    let timg0 = esp_hal::timer::timg::TimerGroup::new(peripherals.TIMG0);
    let mut periodic = esp_hal::timer::PeriodicTimer::new(timg0.timer0);

    // Set interrupt handlers
    esp_hal::gpio::Io::new(peripherals.IO_MUX).set_interrupt_handler(sense_input);
    periodic.set_interrupt_handler(toggle_output);

    output_pins[0].set_high();

    //Enable interrupts, share information with them
    critical_section::with(|cs| {
        input_pin.listen(esp_hal::gpio::Event::AnyEdge);
        periodic.enable_interrupt(true);
        periodic
            .start(Duration::from_millis(COL_POLL_TIME))
            .unwrap();
        INPUT.borrow_ref_mut(cs).replace(input_pin);
        TIMER_INT_CTX.borrow_ref_mut(cs).replace(TimerInterruptCtx {
            outputs: output_pins,
            timer: periodic,
            current_output_idx: 0,
        });
    });

    let mut pressed = false;

    loop {
        match (QUEUE.dequeue(), pressed) {
            (Some(Event::KeyPress), false) => {
                let Some(pin) = critical_section::with(|cs| {
                    TIMER_INT_CTX
                        .borrow_ref(cs)
                        .as_ref()
                        .map(|ctx| ctx.current_output_idx)
                }) else {
                    panic!("Failed to borrow timer")
                };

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
            (Some(Event::KeyRelease), true) => {
                //Not pressed anymore
                pressed = false;
            }
            _ => {}
        }
        esp_hal::riscv::asm::wfi();
    }
}

#[esp_hal::handler]
fn sense_input() {
    critical_section::with(|cs| {
        if let Some(input) = INPUT.borrow_ref_mut(cs).as_mut() {
            input.clear_interrupt();
            if input.is_high() {
                let _ = QUEUE.enqueue(Event::KeyPress);
            } else {
                let _ = QUEUE.enqueue(Event::KeyRelease);
            }
        }
    });
}

#[esp_hal::handler]
fn toggle_output() {
    critical_section::with(|cs| {
        if let Some(TimerInterruptCtx {
            outputs,
            timer,
            current_output_idx,
        }) = TIMER_INT_CTX.borrow_ref_mut(cs).as_mut()
        {
            timer.clear_interrupt();
            // Toggle output pins
            for pin in outputs.iter_mut() {
                pin.toggle();
            }
            *current_output_idx = (*current_output_idx + 1) % 2;
        }
    });
}
