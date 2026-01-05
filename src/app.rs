use crate::{
    action::{connect_to_host, open_config_in_editor},
    host::{self, Host}, message::Message,
};
use ratatui::widgets::ListState;
use std::{
    path::PathBuf,
    sync::mpsc::{Receiver, Sender, channel},
    thread,
};

#[derive(PartialEq)]
pub enum AppMode {
    Default,
    Search,
    Upload,
    Password,
}

pub struct App {
    pub hosts: Vec<Host>,
    pub state: ListState,
    pub status: String,
    pub config_path: PathBuf,
    pub search_mode: bool,
    pub input_buffer: String,
    pub mode: AppMode,
    pub tx: Sender<Message>
}

impl App {
    pub fn new(hosts: Vec<Host>, config_path: PathBuf, tx: Sender<Message>) -> Self {
        let mut state = ListState::default();
        if !hosts.is_empty() {
            state.select(Some(0));
        }
        Self {
            hosts,            
            state,
            status: "Press Enter to connect | u to upload file".to_string(),
            config_path,
            search_mode: false,
            input_buffer: String::new(),
            mode: AppMode::Default,
            tx
        }
    }

    // Reset to the first host selection
    // used in search to reset search to first.
    pub fn select_first(&mut self) {
        self.state.select(Some(0));
    }

    pub fn next(&mut self) {
        let i = match self.state.selected() {
            Some(i) => {
                if i >= self.hosts.len() - 1 {
                    0
                } else {
                    i + 1
                }
            }
            None => 0,
        };
        self.state.select(Some(i));
    }

    pub fn previous(&mut self) {
        let i = match self.state.selected() {
            Some(i) => {
                if i == 0 {
                    self.hosts.len() - 1
                } else {
                    i - 1
                }
            }
            None => 0,
        };
        self.state.select(Some(i));
    }

    pub fn start_input(&mut self) {
        self.mode = AppMode::Upload;
        // self.input_mode = true;
        self.input_buffer.clear();
        let _ = self.tx.send(
            Message::Text("Enter local file path to upload (Esc to cancel):".to_string())
        );
    }

    pub fn stop_input(&mut self) {
        self.mode = AppMode::Default;
        let _ = self.tx.send(
            Message::Text("Upload canceled".to_string())
        );
    }

    pub fn edit_config(&mut self) {
        open_config_in_editor(&self.config_path);
        let _ = self.tx.send(
            Message::Text("Config file opened in editor.\nPress any key to continue...".to_string()));
    }

    pub fn start_search(&mut self) {
        self.mode = AppMode::Search;
        self.input_buffer.clear();
    }

    pub fn stop_search(&mut self) {
        self.mode = AppMode::Default;
    }

    pub fn start_pass(&mut self) {
        self.mode = AppMode::Password;
        let _ = self.tx.send("Enter password.".to_string());
        self.input_buffer.clear();
    }

    pub fn stop_pass(&mut self) {
        self.mode = AppMode::Default;
        let _ = self.tx.send("Password Canceled".to_string());
    }

    pub fn handle_input_char(&mut self, c: char) {
        self.input_buffer.push(c);
    }

    pub fn finish_upload(&mut self) {
        match self.mode {
            AppMode::Upload => {
                if let Some(i) = self.state.selected() {
                    let host = &mut self.hosts[i];                    

                    host.file_to_copy = Some(self.input_buffer.trim().to_string());

                    // TODO: validate file name.

                    match host.connect() {
                        Ok(()) => {
                            if host.has_private_key() {
                                // "Upload started".to_string()
                            } else {
                                // Ask for password
                                self.start_pass();
                            };
                        }
                        Err(e) => {
                            let _ = self.tx.send(format!("Error ssh connect: {}", e));
                        }
                    };
                }
            },
            AppMode::Password => {
                let password = self.input_buffer.trim().to_string();
                // println!("{}", password);
                if let Some(i) = self.state.selected() {
                    let host = &mut self.hosts[i];                    
                    match host.connect_with_password(&password) {
                        Ok(_) => {
                            let h = host.clone();
                            self.start_upload( h, self.tx.clone());
                        },
                        Err(e) => {
                            let _ = self.tx.send(e);
                        }
                    }
                }
            },
            AppMode::Default | AppMode::Search => {
                let _ = self.tx.send("Not in upload mode.".to_string());
            }
        }

        self.input_buffer.clear();
    }

    pub fn connect(&mut self) {
        if let Some(i) = self.state.selected() {
            let selected_host: Host = self.hosts[i].clone();
            connect_to_host(&selected_host, self.tx.clone());
        }
    }

    // Private function goes here.
    fn start_upload(&mut self, host: Host, tx: Sender<String>) {
        thread::spawn(move || {
            if let Err(e) = crate::action::upload_file(&host, &tx) {
                let _ = tx.send(e.to_string());
            }
        });
    }
}
