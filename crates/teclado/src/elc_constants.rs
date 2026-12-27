pub(crate) const POWER_ANIMATION: u8 = 0x22;
pub(crate) const START_SERIES: u8 = 0x23;
pub(crate) const ADD_ACTION: u8 = 0x24;
pub(crate) const DIMMING: u8 = 0x26;

pub(crate) const START_NEW: u16 = 0x01;
pub(crate) const FINISH_SAVE: u16 = 0x02;
pub(crate) const REMOVE: u16 = 0x04;
pub(crate) const SET_DEFAULT: u16 = 0x06;

pub(crate) const COLOR: u8 = 0x00;
pub(crate) const MORPH: u8 = 0x02;

pub(crate) const AC_SLEEP: u16 = 0x5b;
pub(crate) const AC_CHARGED: u16 = 0x5c;
pub(crate) const AC_CHARGING: u16 = 0x5d;
pub(crate) const DC_SLEEP: u16 = 0x5e;
pub(crate) const DC_ON: u16 = 0x5f;
pub(crate) const DC_LOW: u16 = 0x60;

pub(crate) const DURATION_MAX: u16 = 0xffff;
pub(crate) const DURATION_BATTERY_LOW: u16 = 0xff;
pub(crate) const TEMPO_MIN: u16 = 0x01;

pub(crate) const ZONES_ALL: [u8; 4] = [0, 1, 2, 3];
