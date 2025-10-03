#![no_std]

#[no_mangle]
fn __rprint(s: &str) {
    esp_println::print!("{}", s);
}

mod lib {
    core::include!("../../asynckb/src/lib.rs");
}

pub use lib::*;

pub struct ESPInput(esp_hal::gpio::Input<'static>);
impl From<esp_hal::gpio::Input<'static>> for ESPInput {
    fn from(value: esp_hal::gpio::Input<'static>) -> Self {
        Self(value)
    }
}

impl MatrixInput for ESPInput {
    fn is_high(&self) -> bool {
        self.0.is_high()
    }
    async fn wait_for_any_edge(&mut self) {
        self.0.wait_for_any_edge().await
    }
}

pub struct ESPOutput(esp_hal::gpio::Output<'static>);

impl From<esp_hal::gpio::Output<'static>> for ESPOutput {
    fn from(value: esp_hal::gpio::Output<'static>) -> Self {
        Self(value)
    }
}

impl MatrixOutput for ESPOutput {
    fn set_high(&mut self) {
        self.0.set_high();
    }
    fn set_low(&mut self) {
        self.0.set_low();
    }
}

pub fn init() -> ([ESPOutput; 2], ESPInput) {
    use esp_hal::clock::CpuClock;
    use esp_hal::init;
    use esp_hal::timer::systimer::SystemTimer;

    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let peripherals = esp_hal::init(config);

    let timer0 = SystemTimer::new(peripherals.SYSTIMER);
    esp_hal_embassy::init(timer0.alarm0);

    let input_pin = ESPInput(esp_hal::gpio::Input::new(
        peripherals.GPIO20,
        esp_hal::gpio::InputConfig::default().with_pull(esp_hal::gpio::Pull::Down),
    ));

    let output_pins = {
        let mut output_pins: [ESPOutput; 2] = [
            esp_hal::gpio::Output::new(
                peripherals.GPIO9,
                esp_hal::gpio::Level::Low,
                esp_hal::gpio::OutputConfig::default()
                    .with_drive_strength(esp_hal::gpio::DriveStrength::_5mA),
            )
            .into(),
            esp_hal::gpio::Output::new(
                peripherals.GPIO6,
                esp_hal::gpio::Level::Low,
                esp_hal::gpio::OutputConfig::default()
                    .with_drive_strength(esp_hal::gpio::DriveStrength::_5mA),
            )
            .into(),
        ];

        output_pins.iter_mut().for_each(|p| {
            p.set_low();
        });
        output_pins
    };

    (output_pins, input_pin)
}
