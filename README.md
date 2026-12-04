[![crates.io](https://img.shields.io/crates/v/hazard3-rp-hc05.svg)](https://crates.io/crates/hazard3-rp-hc05)
[![docs.rs](https://docs.rs/hazard3-rp-hc05/badge.svg)](https://docs.rs/hazard3-rp-hc05)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE-MIT)

# hazard3-rp-hc05

An async `no_std` UART driver for the **HC-05 Bluetooth Classic (SPP) module**.
It provides a small, allocation-free API for sending and receiving text and
integer values on RP235x Hazard3 RISC-V cores or with the upstream Embassy HAL
on RP2040 and RP235x.

The driver handles UART communication and can optionally read the HC-05
`STATE` pin. It does not configure Bluetooth pairing, phone/PC settings, or
the module's AT-command mode.

## At a glance

- Async UART reads and writes.
- Line helpers using CRLF for output and LF-terminated input.
- Allocation-free `i16`, `u16`, and `u32` decimal formatting.
- Optional `STATE` pin connection status.
- `no_std` and `unsafe`-free.
- Select either the Hazard3 HAL or upstream Embassy.

## Hardware

Connect the HC-05 to the board's UART pins. Cross TX and RX, and share ground:

```text
RP2040 / RP235x                 HC-05
----------------                -----
UART TX (for example GP0)  ---> RXD
UART RX (for example GP1)  <--- TXD
3.3 V                      ---> VCC*
GND                        ---> GND
GPIO input (optional)      <--- STATE
```

`STATE` is high when the module reports an active Bluetooth connection. The
driver returns `true` from `is_connected()` when no `STATE` pin was provided,
because connection status cannot then be checked.

> **Electrical note:** HC-05 carrier boards differ. Check the voltage
> requirements of your exact module before connecting power or logic pins.
> Configure the UART to the module's current data-mode baud rate (commonly
> 9600 baud); AT mode may use a different baud rate.

## Add the dependency

### Hazard3 on RP2350 (default)

The default features select the Hazard3 HAL and RP235xa:

```toml
[dependencies]
hazard3-rp-hc05 = "0.2"
```

The application must also depend on and initialize the Hazard3 HAL and provide
its executor, linker setup, and other runtime configuration. For RP235xb, use:

```toml
[dependencies]
hazard3-rp-hc05 = { version = "0.2", default-features = false, features = ["hal-hazard3", "rp235xb"] }
embassy-rp = { package = "hazard3-rp", version = "0.2", features = ["rp235xb"] }
```

The HAL dependency is named `embassy-rp` above so application code can use the
same import path for either backend. Follow the
[Hazard3 Async guide](https://github.com/jorgeandrecastro/hazard3-async) for
board startup and executor setup.

### Upstream Embassy on RP2040

Disable the default Hazard3 feature and select the upstream HAL and chip in
both dependencies:

```toml
[dependencies]
hazard3-rp-hc05 = { version = "0.2", default-features = false, features = ["hal-upstream", "rp2040"] }
embassy-rp = { version = "0.10", features = ["rp2040"] }
```

For upstream Embassy on RP235xa or RP235xb, replace `rp2040` in both feature
lists with `rp235xa` or `rp235xb`, respectively. Select exactly one HAL and one
chip. The Hazard3 HAL supports RP235x only.

## Quick start

Once your HAL has initialized an async UART at the HC-05's configured baud
rate, create the driver and send a line:

```rust,ignore
use hazard3_rp_hc05::BluetoothHandler;

let mut bluetooth = BluetoothHandler::new(uart, None);
bluetooth.send_line("Hello from Rust!").await?;
```

To monitor the hardware connection state, pass an input configured for the
HC-05 `STATE` output instead of `None`.

## Complete Embassy example

This example shows the full UART setup for an RP2040 Embassy application. It
assumes the dependencies shown in [Upstream Embassy on RP2040](#upstream-embassy-on-rp2040)
and that the project already has a working Embassy executor and panic handler.
Connect the HC-05 to UART0 on GP0/GP1 and send `PING` followed by Enter from a
Bluetooth serial-terminal app; the board replies with `PONG`.

```rust,ignore
#![no_std]
#![no_main]

use embassy_executor::Spawner;
use embassy_rp::bind_interrupts;
use embassy_rp::peripherals::UART0;
use embassy_rp::uart::{Config as UartConfig, InterruptHandler, Uart};
use hazard3_rp_hc05::BluetoothHandler;

bind_interrupts!(struct Irqs {
    UART0_IRQ => InterruptHandler<UART0>;
});

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    let peripherals = embassy_rp::init(Default::default());

    let mut uart_config = UartConfig::default();
    uart_config.baudrate = 9_600;

    let uart = Uart::new(
        peripherals.UART0,
        peripherals.PIN_0, // UART TX -> HC-05 RXD
        peripherals.PIN_1, // UART RX <- HC-05 TXD
        Irqs,
        peripherals.DMA_CH0,
        peripherals.DMA_CH1,
        uart_config,
    );

    let mut bluetooth = BluetoothHandler::new(uart, None);
    let mut buffer = [0_u8; 32];

    loop {
        let length = bluetooth
            .read_line(&mut buffer)
            .await
            .expect("HC-05 UART read failed");

        if let Ok(command) = core::str::from_utf8(&buffer[..length]) {
            if command == "PING\n" || command == "PING\r\n" {
                bluetooth
                    .send_line("PONG")
                    .await
                    .expect("HC-05 UART write failed");
            }
        }
    }
}
```

The sample uses `expect` to stop on a UART error; ensure the application
provides a panic handler. Production firmware can instead report or recover
from UART errors using its own logging and recovery strategy.

## API

| Method | Behavior |
|---|---|
| `BluetoothHandler::new(uart, state_pin)` | Takes ownership of an async UART and an optional `STATE` input. |
| `is_connected()` | Reads `STATE`, or returns `true` when the pin is absent. |
| `send(message)` | Writes UTF-8 bytes without adding a line ending. |
| `send_line(message)` | Writes UTF-8 bytes followed by `\r\n`. |
| `send_i16(value)`, `send_u16(value)`, `send_u32(value)` | Writes a decimal integer without allocation. |
| `send_i16_line(value)`, `send_u16_line(value)` | Writes a decimal integer followed by `\r\n`. |
| `read(buffer)` | Waits until the buffer is completely filled or the UART reports an error. |
| `read_line(buffer)` | Reads through `\n`, or until the buffer is full. The returned length includes `\n` when received. |

`read_line` does not discard the remainder of a line when the buffer fills.
Use a sufficiently large buffer or consume the remaining bytes before reading
the next command.

All I/O methods return `Result<_, BluetoothError>`. The error currently wraps
the UART error reported by the selected HAL.

## Features

| Feature | Purpose |
|---|---|
| `hal-hazard3` | Use the Hazard3 HAL (RP235x only). |
| `hal-upstream` | Use upstream `embassy-rp`. |
| `rp2040` | Select the RP2040 chip for upstream Embassy. |
| `rp235xa` | Select the RP235xa chip. |
| `rp235xb` | Select the RP235xb chip. |
| `rp235x` | Alias for `rp235xa`. |

The default features are `hal-hazard3` and `rp235xa`. Exactly one HAL and one
chip must be selected. Do not mix types from the two HALs in one application.

## Compatibility

| Component | Version / support |
|---|---|
| `hazard3-rp` | `0.2` (RP235x RISC-V) |
| `embassy-rp` | `0.10` (RP2040 / RP235x) |
| Rust edition | 2024 |
| Standard library | Not required (`no_std`) |

## Dev tools

```bash
cargo doc --no-deps --no-default-features --features "hal-hazard3,rp235xa" --target riscv32imac-unknown-none-elf
cargo publish --dry-run
cargo publish

``

## License

Licensed under either of [Apache License 2.0](LICENSE-APACHE) or
[MIT License](LICENSE-MIT), at your option.
