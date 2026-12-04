use socket2::{Domain, Protocol, SockAddr, Socket, Type};
use std::net::{Ipv4Addr, SocketAddrV4};
use std::time::Duration;
fn main() {
    let sock = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::ICMPV4)).unwrap();
    let mut errs = std::collections::HashMap::new();
    for i in 1..=254u8 {
        let p = constellation_core::icmp::echo_request(0x1111, i as u16);
        if let Err(e) = sock.send_to(&p, &SockAddr::from(SocketAddrV4::new(Ipv4Addr::new(192,168,1,i), 0))) {
            *errs.entry(format!("{:?}", e.kind())).or_insert(0) += 1;
        }
    }
    println!("erreurs d'envoi: {errs:?}");
    sock.set_read_timeout(Some(Duration::from_millis(100))).unwrap(); let end = std::time::Instant::now() + Duration::from_millis(1500); let mut ok = std::collections::HashSet::new();
    let mut buf = [std::mem::MaybeUninit::<u8>::uninit(); 1500];
    let mut n = 0;
    while std::time::Instant::now() < end { let Ok((len, from)) = sock.recv_from(&mut buf) else { continue }; n += 1; let d: &[u8] = unsafe { std::slice::from_raw_parts(buf.as_ptr().cast(), len) }; if constellation_core::icmp::parse_echo_reply(d).is_some() { ok.insert(from.as_socket_ipv4().unwrap().ip().clone()); } if n < 5 { let d: &[u8] = unsafe { std::slice::from_raw_parts(buf.as_ptr().cast(), len) }; println!("{:?} len {len} head {:02x?}", from.as_socket_ipv4(), &d[..28.min(len)]); } }
    println!("{n} paquets reçus, {} hôtes ont répondu", ok.len());
}
