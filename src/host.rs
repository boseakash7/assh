use std::{fmt::format, net::TcpStream, path::{Path, PathBuf}};


use ssh2::Session;

#[derive(Clone)]
pub struct Host {
    pub name: String,    
    pub hostname: Option<String>,
    pub port: Option<String>,
    pub user: Option<String>,
    pub identity_file: Option<String>,
    pub password: Option<String>,
    pub session: Option<Session>,
    pub file_to_copy: Option<PathBuf>
}

impl Host {
    pub fn new(
        name: String,
        hostname: Option<String>,
        user: Option<String>,
        identity_file: Option<String>
    ) -> Host {
        Host {
            name,
            hostname,
            user,
            identity_file,
            password: None,
            port: None,
            session: None,
            file_to_copy: None
        }
    }

    pub fn has_private_key(&self) -> bool {
        if let Some(_) = self.identity_file {
            true
        }else {
            false
        }
    }

    pub fn connect(&mut self) -> Result<(), String> {
        if self.hostname == None {
            return Err(format!("Host name nor found: {}", self.name));
        }

        let hostname = self.hostname.clone().unwrap();
        match TcpStream::connect(format!("{}:22", hostname)) {
            Ok(tcp) => {
                let Ok(mut sess) = Session::new() else {
                    return Err(format!("Failed to create session for host: {}", self.name));
                };
                sess.set_tcp_stream(tcp);
                let _ = sess.handshake();
                self.session = Some(sess);

                Ok(())
            },
            Err(e) => {
                return Err(format!("Error TcpStream: {}", e));
            }
        }
    }

    pub fn connect_with_password( &self, pass: &str ) -> Result<(), String> {
        if let Some(sess) = &self.session {
            if let Some(user) = &self.user {
                match sess.userauth_password(user, pass)  {        
                    Ok(_) => {
                        return Ok(());
                    }
                    Err(e) => {
                        return Err(format!("Error connecting with password: {}", e));
                    }
                }
            }
           
           return Err("Invalid user detected.".to_string());
        }

        Err("Invalid session detected.".to_string())
    }

    pub fn connect_with_file( &self, ) -> Result<(), String> {
        if let Some(sess) = &self.session {
            if let Some(user) = &self.user && let Some(key) = &self.identity_file{
                match sess.userauth_pubkey_file(user, None, Path::new(key), None) {
                    Ok(_) => {
                        return Ok(());
                    },
                    Err(e) => {
                        return Err(format!("Error connecting with private key: {}\r\nError: {}", key, e));
                    }
                }
            }
            
            return Err("Invalid user detected.".to_string());
        }

        Err("Invalid session detected.".to_string())
    }
}