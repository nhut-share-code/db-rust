use std::net::{SocketAddr, TcpListener, TcpStream};
use std::time::Duration;

/// Checks whether a local TCP port is free to bind on `127.0.0.1`.
pub fn is_port_available(port: u16) -> bool {
    // First check if anything is actively accepting connections on loopback.
    let addr: SocketAddr = ([127, 0, 0, 1], port).into();
    if TcpStream::connect_timeout(&addr, Duration::from_millis(80)).is_ok() {
        return false;
    }

    // Attempt to bind to verify the OS does not have an exclusive listener on the port.
    TcpListener::bind(addr).is_ok()
}

/// Finds the next available port starting from `preferred_port`.
pub fn suggest_available_port(preferred_port: u16) -> Option<u16> {
    (preferred_port..=u16::MAX).find(|&p| is_port_available(p))
}
