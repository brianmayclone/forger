//! TCP and UDP behind numbers, as the calls of anyOS have them.

use std::collections::HashMap;
use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpListener, TcpStream, ToSocketAddrs, UdpSocket};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

/// Stands for an error in all calls.
pub const FAILED: u32 = u32::MAX;
/// The other side has closed the connection.
pub const ENDED: u32 = u32::MAX - 1;

enum Tcp {
    Stream(TcpStream),
    Listener(TcpListener),
}

type Table<K, V> = OnceLock<Mutex<HashMap<K, Arc<V>>>>;
static TCP: Table<u32, Tcp> = OnceLock::new();
static UDP: Table<u16, UdpSocket> = OnceLock::new();

fn find<K: std::hash::Hash + Eq, V>(table: &Table<K, V>, key: K) -> Option<Arc<V>> {
    table.get_or_init(Default::default).lock().ok()?.get(&key).cloned()
}

fn keep(socket: Tcp) -> u32 {
    static NEXT: AtomicU32 = AtomicU32::new(1);
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    let Ok(mut table) = TCP.get_or_init(Default::default).lock() else { return FAILED };
    table.insert(number, Arc::new(socket));
    number
}

fn keep_stream(stream: TcpStream) -> u32 {
    let _ = stream.set_nodelay(true);
    if stream.set_nonblocking(true).is_err() { FAILED } else { keep(Tcp::Stream(stream)) }
}

pub fn resolve(name: &str) -> Option<[u8; 4]> {
    (name, 0).to_socket_addrs().ok()?.find_map(|a| match a {
        SocketAddr::V4(a) => Some(a.ip().octets()),
        _ => None,
    })
}

/// The address of this computer in its network. Sends nothing.
pub fn own_address() -> Option<[u8; 4]> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    match socket.local_addr().ok()? {
        SocketAddr::V4(a) => Some(a.ip().octets()),
        _ => None,
    }
}

pub fn connect(ip: [u8; 4], port: u16, timeout: u32) -> u32 {
    let timeout = Duration::from_millis(if timeout == 0 { 10_000 } else { timeout as u64 });
    TcpStream::connect_timeout(&SocketAddrV4::new(ip.into(), port).into(), timeout).map_or(FAILED, keep_stream)
}

pub fn listen(port: u16) -> u32 {
    match TcpListener::bind((Ipv4Addr::UNSPECIFIED, port)) {
        Ok(l) if l.set_nonblocking(true).is_ok() => keep(Tcp::Listener(l)),
        _ => FAILED,
    }
}

pub fn accept(listener: u32) -> Option<(u32, [u8; 4], u16)> {
    let socket = find(&TCP, listener)?;
    let Tcp::Listener(listener) = &*socket else { return None };
    let (stream, SocketAddr::V4(from)) = listener.accept().ok()? else { return None };
    match keep_stream(stream) {
        FAILED => None,
        number => Some((number, from.ip().octets(), from.port())),
    }
}

/// Waits until everything is on its way.
pub fn send(number: u32, mut data: &[u8]) -> u32 {
    let all = data.len() as u32;
    let Some(socket) = find(&TCP, number) else { return FAILED };
    let Tcp::Stream(stream) = &*socket else { return FAILED };
    while !data.is_empty() {
        match (&*stream).write(data) {
            Ok(0) => return FAILED,
            Ok(n) => data = &data[n..],
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(e) if e.kind() == ErrorKind::WouldBlock => {
                // Whoever closes this socket ends the wait too.
                if find(&TCP, number).is_none() {
                    return FAILED;
                }
                std::thread::sleep(Duration::from_millis(1));
            }
            Err(_) => return FAILED,
        }
    }
    all
}

pub fn waiting(number: u32) -> u32 {
    let Some(socket) = find(&TCP, number) else { return FAILED };
    let Tcp::Stream(stream) = &*socket else { return FAILED };
    let mut buf = [0; 4096];
    match stream.peek(&mut buf) {
        Ok(0) => ENDED,
        Ok(n) => n as u32,
        Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) => 0,
        Err(_) => FAILED,
    }
}

pub fn receive(number: u32, buf: &mut [u8]) -> u32 {
    let Some(socket) = find(&TCP, number) else { return FAILED };
    let Tcp::Stream(stream) = &*socket else { return FAILED };
    (&*stream).read(buf).map_or(FAILED, |n| n as u32)
}

pub fn close(number: u32) {
    if let Ok(mut table) = TCP.get_or_init(Default::default).lock() {
        table.remove(&number);
    }
}

pub fn udp_bind(port: u16) -> bool {
    let Ok(socket) = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, port)) else { return false };
    let ready = socket.set_nonblocking(true).and_then(|_| socket.set_broadcast(true)).is_ok();
    let Ok(mut table) = UDP.get_or_init(Default::default).lock() else { return false };
    ready && table.insert(port, Arc::new(socket)).is_none()
}

pub fn udp_unbind(port: u16) {
    if let Ok(mut table) = UDP.get_or_init(Default::default).lock() {
        table.remove(&port);
    }
}

pub fn udp_send(to: [u8; 4], to_port: u16, from: u16, data: &[u8]) -> u32 {
    let sent = find(&UDP, from).and_then(|s| s.send_to(data, SocketAddrV4::new(to.into(), to_port)).ok());
    sent.map_or(FAILED, |n| n as u32)
}

/// Address, port and size stand before the content.
pub fn udp_receive(port: u16, buf: &mut [u8]) -> u32 {
    let Some(socket) = find(&UDP, port).filter(|_| buf.len() > 8) else { return FAILED };
    match socket.recv_from(&mut buf[8..]) {
        Ok((n, SocketAddr::V4(from))) => {
            buf[..4].copy_from_slice(&from.ip().octets());
            buf[4..6].copy_from_slice(&from.port().to_le_bytes());
            buf[6..8].copy_from_slice(&(n as u16).to_le_bytes());
            8 + n as u32
        }
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn until<T>(mut ready: impl FnMut() -> Option<T>) -> T {
        for _ in 0..500 {
            if let Some(v) = ready() {
                return v;
            }
            std::thread::sleep(Duration::from_millis(4));
        }
        panic!("nothing came");
    }

    #[test]
    fn a_conversation() {
        let server = listen(47_811);
        assert_ne!(server, FAILED);
        assert!(accept(server).is_none());
        let there = connect([127, 0, 0, 1], 47_811, 2000);
        let (here, ip, _) = until(|| accept(server));
        assert_eq!(ip, [127, 0, 0, 1]);
        assert_eq!(waiting(here), 0);
        // More than the system buffers, so sending has to wait.
        let big = vec![7; 6 << 20];
        let all = big.len();
        let sender = std::thread::spawn(move || send(there, &big));
        let (mut got, mut buf) = (0, vec![0; 65536]);
        while got < all {
            until(|| (waiting(here) != 0).then_some(()));
            got += receive(here, &mut buf) as usize;
        }
        assert_eq!(sender.join().unwrap(), all as u32);
        close(there);
        until(|| (waiting(here) == ENDED).then_some(()));
        close(here);
        close(server);
        assert_eq!(waiting(here), FAILED);
    }

    #[test]
    fn a_question() {
        assert!(udp_bind(47_812) && udp_bind(47_813));
        assert!(!udp_bind(47_812));
        let mut buf = [0; 32];
        assert_eq!(udp_receive(47_813, &mut buf), 0);
        assert_eq!(udp_send([127, 0, 0, 1], 47_813, 47_812, b"hello"), 5);
        let n = until(|| Some(udp_receive(47_813, &mut buf)).filter(|n| *n > 0));
        assert_eq!((n, &buf[8..13]), (13, &b"hello"[..]));
        assert_eq!(u16::from_le_bytes([buf[4], buf[5]]), 47_812);
        udp_unbind(47_812);
        assert!(udp_bind(47_812));
    }
}
