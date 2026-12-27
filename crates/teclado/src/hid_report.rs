use std::time::Duration;

use anyhow::Result;
use rusb::{DeviceHandle, GlobalContext};

const REQUEST_TYPE_CLASS_OUT: u8 = 0x21;
const REQUEST_TYPE_CLASS_IN: u8 = 0xA1;
const SET_REPORT: u8 = 9;
const GET_REPORT: u8 = 1;
const OUTPUT_REPORT: u16 = 0x0200;
const INPUT_REPORT: u16 = 0x0100;
const TIMEOUT: Duration = Duration::from_secs(5);

pub(crate) fn hid_set_output_report(
    handle: &DeviceHandle<GlobalContext>,
    report: &[u8],
) -> Result<()> {
    handle.write_control(
        REQUEST_TYPE_CLASS_OUT,
        SET_REPORT,
        OUTPUT_REPORT,
        0,
        report,
        TIMEOUT,
    )?;
    Ok(())
}

pub(crate) fn hid_get_input_report(
    handle: &DeviceHandle<GlobalContext>,
    buffer: &mut [u8],
) -> Result<()> {
    handle.read_control(
        REQUEST_TYPE_CLASS_IN,
        GET_REPORT,
        INPUT_REPORT,
        0,
        buffer,
        TIMEOUT,
    )?;
    Ok(())
}
