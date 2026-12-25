//! Channels between programs. Here is no desktop of anyOS that would tell of
//! another language, so nobody sends and nothing arrives.

pub fn evt_chan_create(_name: &str) -> u32 {
    0
}

pub fn evt_chan_subscribe(_channel: u32, _filter: u32) -> u32 {
    0
}

pub fn evt_chan_emit(_channel: u32, _event: &[u32; 5]) {}

pub fn evt_chan_poll(_channel: u32, _subscriber: u32, _event: &mut [u32; 5]) -> bool {
    false
}
