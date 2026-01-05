use std::{net::TcpStream, path::Path};
use ssh2::Session;

use crate::host::Host;

pub fn connect_ssh(host: Host) -> Result<Session, String> {
    match TcpStream::connect(format!("{}:22", host.hostname.unwrap())) {
        Ok(tcp) => {
            let Ok(mut sess) = Session::new() else {
                return Err(format!("Failed to create session for host: {}", host.name));
            };
            sess.set_tcp_stream(tcp);
            let _ = sess.handshake();
            
            Ok(sess)
        },
        Err(e) => {
            return Err(format!("Error TcpStream: {}", e));
        }
    }
}

fn connect_with_password( sess: &Session, user: &str, pass: &str ) -> Result<(), String> {
    match sess.userauth_password(user, pass)  {        
        Ok(_) => {
            return Ok(());
        }
        Err(e) => {
            return Err(format!("Error connecting with password: {}", e));
        }
    }
}

fn connect_with_file(sess: &Session, user: &str, prvkey: &str) -> Result<(), String> {
    let conn = sess.userauth_pubkey_file(
        user, 
        None,
        Path::new(prvkey), None);

    match conn {
        Ok(_) => Ok(()),
        Err(e) => Err(format!("Error connecting with private key: {}\r\nError: {}", prvkey, e))
    }
}