use crate::{action::open_config_in_editor, host::Host};
use ratatui::widgets::ListState;
use std::{path::PathBuf, sync::mpsc::{self, Sender, channel}, thread};

pub struct App {
    pub hosts: Vec<Host>,
    pub state: ListState,
    pub status: String,
    pub config_path: PathBuf,
    pub input_mode: bool,
    pub search_mode: bool,
    pub input_buffer: String,
}

impl App {
    pub fn new(hosts: Vec<Host>, config_path: PathBuf) -> Self {
        let mut state = ListState::default();
        if !hosts.is_empty() {
            state.select(Some(0));
        }
        Self {
            hosts,
            state,
            status: "Press Enter to connect | u to upload file".to_string(),
            config_path,
            input_mode: false,
            search_mode: false,
            input_buffer: String::new(),
        }
    }

    pub fn next(&mut self) {
        let i = match self.state.selected() {
            Some(i) => if i >= self.hosts.len() - 1 { 0 } else { i + 1 },
            None => 0,
        };
        self.state.select(Some(i));
    }

    pub fn previous(&mut self) {
        let i = match self.state.selected() {
            Some(i) => if i == 0 { self.hosts.len() - 1 } else { i - 1 },
            None => 0,
        };
        self.state.select(Some(i));
    }

    pub fn start_input(&mut self) {
        self.input_mode = true;
        self.input_buffer.clear();
        self.status = "Enter local file path to upload (Esc to cancel):".to_string();
    }

    pub fn stop_input(&mut self) {
        self.input_mode = false;
        self.status = "Upload canceled".to_string();
    }

    pub fn edit_config(&mut self) {
        open_config_in_editor(&self.config_path);
        self.status = "Config file opened in editor.\nPress any key to continue...".to_string();
    }

    pub fn start_search(&mut self) {
        self.search_mode = true;
        self.input_buffer.clear();
    }

    pub fn stop_search(&mut self) {
        self.search_mode = false;        
    }

    pub fn handle_input_char(&mut self, c: char) {
        self.input_buffer.push(c);
    }

    pub fn finish_input(&mut self) {
        let path = self.input_buffer.trim().to_string();
        if path.is_empty() {
            self.status = "Upload cancelled.".to_string();
        } else {
            if let Some(i) = self.state.selected() {
                let host = &self.hosts[i];
                self.status = "Upload started".to_string();
                let (sender, receiver) = channel::<String>();
                self.start_upload(host.clone(), path.clone(), sender);

                for response in receiver {
                    self.status = response;
                }

            }
        }
        self.input_mode = false;
        self.input_buffer.clear();
    }

    // Private function goes here.
    fn start_upload(&self, host: Host, path: String, tx: Sender<String>) {
        let handle = thread::spawn(move || {            
            let _ = crate::action::upload_file(&host, &path, tx);
        });
    }

}