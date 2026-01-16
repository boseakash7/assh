use crate::{
    action::{connect_to_host, open_config_in_editor},
    host::{self, Host},
    message::{Message, send_message, send_text, update_ui},
};
use ratatui::widgets::ListState;
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, Sender, channel},
    },
    thread,
};

#[derive(PartialEq, Clone)]
pub enum AppMode {
    Default,
    Search,
    Upload,
    Password,
    Uploading,
}

pub struct App {
    pub hosts: Vec<Host>,
    pub state: ListState,
    pub status: String,
    pub config_path: PathBuf,
    pub input_buffer: String,
    pub mode: AppMode,
    pub tx: Sender<Message>,
    pub stop_upload: Arc<AtomicBool>,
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
            input_buffer: String::new(),
            mode: AppMode::Default,
            tx,
            stop_upload: Arc::new(AtomicBool::new(false)),
        }
    }

    // Reset to the first host selection
    // used in search to reset search to first.
    pub fn select_first(&mut self) {
        self.state.select(Some(0));
        update_ui(&self.tx);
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
        update_ui(&self.tx);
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
        update_ui(&self.tx);
    }

    pub fn start_input(&mut self) {
        self.mode = AppMode::Upload;
        self.input_buffer.clear();
        send_text(
            &self.tx,
            "Enter local file path or drag and drop here to upload (Esc to cancel):".to_string(),
        );
    }

    pub fn stop_input(&mut self) {
        self.mode = AppMode::Default;
        let _ = self.tx.send(Message::Text("Upload canceled".to_string()));
    }

    pub fn edit_config(&mut self) {
        open_config_in_editor(&self.config_path);
        send_text(
            &self.tx,
            "Config file opened in editor.".to_string(),
        );
    }

    pub fn start_search(&mut self) {
        self.mode = AppMode::Search;
        self.input_buffer.clear();
        update_ui(&self.tx);
    }

    pub fn stop_search(&mut self) {
        self.mode = AppMode::Default;
        update_ui(&self.tx);
    }

    pub fn start_pass(&mut self) {
        self.mode = AppMode::Password;
        self.input_buffer.clear();
        send_text(&self.tx, "Enter password.".to_string());
    }

    pub fn stop_pass(&mut self) {
        self.mode = AppMode::Default;
        send_text(&self.tx, "Password Canceled".to_string());
    }

    pub fn cancel_upload(&mut self) {
        self.stop_upload.store(true, Ordering::Relaxed);
        self.mode = AppMode::Default;
    }

    pub fn handle_input_char(&mut self, c: char) {
        self.input_buffer.push(c);
        update_ui(&self.tx);
    }

    pub fn finish_upload(&mut self) {
        let Some(idx) = self.state.selected() else {
            return send_text(&self.tx, "No host selected".to_string());
        };

        match self.mode {
            AppMode::Upload => {

                // Set the stop upload to false
                self.stop_upload.store(false, Ordering::Relaxed);

                let path = self.sanitize_path(&self.input_buffer.trim().to_string());
                
                // Now check the file exits or not
                let local_file = PathBuf::from(path);
                if !local_file.exists() || !local_file.is_file() {
                    return send_text(&self.tx, format!("Please enter a valid file name."));
                }

                // return send_text(&self.tx, format!("File name is valid."));

                let host = &mut self.hosts[idx];
                host.file_to_copy = Some(local_file);
                
                if let Err(e) = host.connect() {
                    return send_text(&self.tx, format!("SSH connection failed: {e}"));
                }

                if host.has_private_key() {
                    if let Err(e) = host.connect_with_file() {
                        return send_text(&self.tx, format!("Private key auth failed: {e}"));
                    }
                    let h = host.clone();
                    self.start_upload(h, self.tx.clone());
                } else {
                    self.start_pass();
                }
            }

            AppMode::Password => {
                let password = self.input_buffer.trim().to_string();

                let host = &mut self.hosts[idx];
                if let Err(e) = host.connect_with_password(&password) {
                    send_text(&self.tx, format!("Password auth failed: {e}"));
                    return;
                }

                let h = host.clone();
                self.start_upload(h, self.tx.clone());
            }

            _ => send_text(
                &self.tx,
                "Operation not available in current mode".to_string(),
            ),
        }
    }

    pub fn connect(&mut self) {
        if let Some(i) = self.state.selected() {
            let selected_host: Host = self.hosts[i].clone();
            connect_to_host(&selected_host, &self.tx);
        }
    }

    // Private function goes here.
    fn start_upload(&mut self, host: Host, tx: Sender<Message>) {
        let cancel = self.stop_upload.clone();
        send_message(&tx, Message::Uploading);
        thread::spawn(move || {
            if let Err(e) = crate::action::upload_file(&host, &tx, cancel) {
                send_message(&tx, Message::UploadCanceled);

                // also send the text.
                send_text(&tx, e.to_string());
            }
        });
    }

    fn sanitize_path(&self, raw: &str) -> String {
        // Trim whitespace
        let mut s = raw.trim().to_string();

        // Remove leading PowerShell call operator "&"
        if s.starts_with("&") {
            s = s.trim_start_matches("&").trim().to_string();
        }

        // Strip surrounding quotes (single or double)
        if (s.starts_with('"') && s.ends_with('"')) || (s.starts_with('\'') && s.ends_with('\'')) {
            s = s[1..s.len()-1].to_string();
        }

        s
    }


}
