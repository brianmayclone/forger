use forger_platform::net;

/// Only the own address is known, it stands first.
pub fn get_config(buf: &mut [u8; 24]) -> u32 {
    buf.fill(0);
    let Some(own) = net::own_address() else { return u32::MAX };
    buf[..4].copy_from_slice(&own);
    0
}

pub fn dns(name: &str, out: &mut [u8; 4]) -> u32 {
    net::resolve(name).map_or(u32::MAX, |ip| {
        *out = ip;
        0
    })
}

pub fn tcp_connect(ip: &[u8; 4], port: u16, timeout: u32) -> u32 {
    net::connect(*ip, port, timeout)
}

pub fn tcp_listen(port: u16, _backlog: u16) -> u32 {
    net::listen(port)
}

pub fn tcp_accept_nowait(listener: u32) -> (u32, [u8; 4], u16) {
    net::accept(listener).unwrap_or((u32::MAX, [0; 4], 0))
}

pub fn tcp_send(socket: u32, data: &[u8]) -> u32 {
    net::send(socket, data)
}

pub fn tcp_recv(socket: u32, buf: &mut [u8]) -> u32 {
    net::receive(socket, buf)
}

pub fn tcp_recv_available(socket: u32) -> u32 {
    net::waiting(socket)
}

pub fn tcp_close(socket: u32) -> u32 {
    net::close(socket);
    0
}

pub fn udp_bind(port: u16) -> u32 {
    if net::udp_bind(port) { 0 } else { u32::MAX }
}

pub fn udp_unbind(port: u16) -> u32 {
    net::udp_unbind(port);
    0
}

/// Sockets here never wait and may always ask everybody.
pub fn udp_set_opt(_port: u16, _opt: u32, _value: u32) -> u32 {
    0
}

pub fn udp_sendto(ip: &[u8; 4], port: u16, from: u16, data: &[u8], _flags: u32) -> u32 {
    net::udp_send(*ip, port, from, data)
}

pub fn udp_recvfrom(port: u16, buf: &mut [u8]) -> u32 {
    net::udp_receive(port, buf)
}
