// Copyright (C) 2026 Jorge Andre Castro

//! # hasard-rp-hc05
//!
//! An async `no_std` UART driver for the **HC-05 Bluetooth Classic (SPP)
//! module**, on RP235x Hasard RISC-V cores.
//!
//! The driver sends and receives UART bytes, offers line-oriented helpers,
//! formats common integer types without allocation, and can optionally read
//! the HC-05 `STATE` pin to report its connection status. It does not configure
//! Bluetooth pairing or the HC-05 AT-command interface.
//!
//! ## Feature selection
//!
//! The default feature selects `rp235xa`. Select exactly one chip:
//! `rp235xa` or `rp235xb`.
//!
//! ## Quick start
//!
//! Configure a UART with the same baud rate as the HC-05 (normally 9600 baud),
//! then pass it to [`BluetoothHandler::new`]:
//!
//! ```rust,ignore
//! let mut bluetooth = BluetoothHandler::new(uart, None);
//! bluetooth.send_line("Hello from Rust!").await?;
//! ```
//!
//! Applications must provide the runtime, interrupt setup, linker script, and
//! board-specific UART configuration required by `hasard-rp`.

#![no_std]
#![forbid(unsafe_code)]

#[cfg(not(any(feature = "rp235xa", feature = "rp235xb")))]
compile_error!("Select a chip: rp235xa or rp235xb.");
#[cfg(all(feature = "rp235xa", feature = "rp235xb"))]
compile_error!("Select exactly one chip: rp235xa or rp235xb.");

use hasard_rp::gpio::Input;
use hasard_rp::mode::Async;
use hasard_rp::uart::{Error as UartError, Uart};

/// Errors returned by the HC-05 UART driver.
#[derive(Debug)]
pub enum BluetoothError {
    /// An error reported by the Hasard UART.
    Uart(UartError),
}

impl From<UartError> for BluetoothError {
    fn from(error: UartError) -> Self {
        Self::Uart(error)
    }
}

/// Async UART driver for an HC-05 Bluetooth Classic module.
///
/// The driver owns the UART and, optionally, an input connected to the
/// module's `STATE` pin.
pub struct BluetoothHandler<'d> {
    uart: Uart<'d, Async>,
    state_pin: Option<Input<'d>>,
}

impl<'d> BluetoothHandler<'d> {
    /// Creates a driver from an asynchronously configured UART and optional
    /// HC-05 `STATE` input.
    ///
    /// Configure the UART to match the module's data-mode baud rate before
    /// calling this method. Many HC-05 modules use 9600 baud by default.
    pub fn new(uart: Uart<'d, Async>, state_pin: Option<Input<'d>>) -> Self {
        Self { uart, state_pin }
    }

    /// Returns whether the HC-05 reports an active Bluetooth connection.
    ///
    /// When a `STATE` input was supplied, its high level is treated as
    /// connected. Without that pin, this method returns `true` because the
    /// connection status cannot be observed.
    pub fn is_connected(&self) -> bool {
        self.state_pin.as_ref().map(Input::is_high).unwrap_or(true)
    }

    /// Writes a UTF-8 message to the UART without adding a line ending.
    pub async fn send(&mut self, message: &str) -> Result<(), BluetoothError> {
        self.uart.write(message.as_bytes()).await?;
        Ok(())
    }

    /// Writes a UTF-8 message followed by `\r\n`.
    pub async fn send_line(&mut self, message: &str) -> Result<(), BluetoothError> {
        self.send(message).await?;
        self.send("\r\n").await
    }

    /// Writes a signed 16-bit integer as decimal ASCII without allocation.
    pub async fn send_i16(&mut self, value: i16) -> Result<(), BluetoothError> {
        let mut buffer = itoa::Buffer::new();
        self.send(buffer.format(value)).await
    }

    /// Writes a signed 16-bit integer as decimal ASCII followed by `\r\n`.
    pub async fn send_i16_line(&mut self, value: i16) -> Result<(), BluetoothError> {
        self.send_i16(value).await?;
        self.send("\r\n").await
    }

    /// Writes an unsigned 16-bit integer as decimal ASCII without allocation.
    pub async fn send_u16(&mut self, value: u16) -> Result<(), BluetoothError> {
        let mut buffer = itoa::Buffer::new();
        self.send(buffer.format(value)).await
    }

    /// Writes an unsigned 16-bit integer as decimal ASCII followed by `\r\n`.
    pub async fn send_u16_line(&mut self, value: u16) -> Result<(), BluetoothError> {
        self.send_u16(value).await?;
        self.send("\r\n").await
    }

    /// Writes an unsigned 32-bit integer as decimal ASCII without allocation.
    pub async fn send_u32(&mut self, value: u32) -> Result<(), BluetoothError> {
        let mut buffer = itoa::Buffer::new();
        self.send(buffer.format(value)).await
    }

    /// Reads exactly `buffer.len()` bytes from the UART.
    ///
    /// This method waits until the buffer is full or the UART reports an
    /// error. For newline-terminated input, use [`read_line`](Self::read_line).
    pub async fn read(&mut self, buffer: &mut [u8]) -> Result<(), BluetoothError> {
        self.uart.read(buffer).await?;
        Ok(())
    }

    /// Reads bytes until a line feed (`\n`) is received or `buffer` is full.
    ///
    /// The returned length includes the line feed when one was received. If
    /// the buffer fills first, the full buffer length is returned and the
    /// remainder of the line is left in the UART.
    pub async fn read_line(&mut self, buffer: &mut [u8]) -> Result<usize, BluetoothError> {
        for index in 0..buffer.len() {
            let mut byte = [0_u8; 1];
            self.uart.read(&mut byte).await?;
            buffer[index] = byte[0];

            if byte[0] == b'\n' {
                return Ok(index + 1);
            }
        }

        Ok(buffer.len())
    }
}
