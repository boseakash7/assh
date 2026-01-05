use anyhow::{ Context, Result };
use assh::message::Message;
use assh::ui::{self, ui};
use crossterm::event::{self, Event, KeyCode, KeyEventKind};

use assh::action::{connect_to_host};
use assh::app::{App, AppMode};
use assh::config::load_hosts;
use assh::terminal::{restore_terminal, setup_terminal};
use std::env;
use std::path::PathBuf;
use std::sync::mpsc::channel;

fn main() -> Result<()> {
    let mut terminal = setup_terminal()?;

    let original_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic_info| {
        let _ = restore_terminal();
        original_hook(panic_info);
    }));

    let user_profile = env::var("USERPROFILE")
        .expect("USERPROFILE environment variable not set");
    let config_path = PathBuf::from(&user_profile).join(".ssh").join("config");

    let hosts = load_hosts(&config_path)
        .context("Failed to load SSH hosts from config")?;

    if hosts.is_empty() {
        println!("No valid Host entries found in {}", config_path.display());
        restore_terminal()?;
        return Ok(());
    }

    let (tx, rx) = channel::<Message>();
    let mut app = App::new(hosts, config_path, tx);

    loop {
       

        if let Event::Key(key) = event::read()? {
            if key.kind == KeyEventKind::Press {
                match app.mode {
                    AppMode::Password => {
                        match key.code {
                            KeyCode::Char(c) => {
                                app.handle_input_char(c);
                            },
                            KeyCode::Backspace => {
                                let _ = app.input_buffer.pop();
                            },
                            KeyCode::Enter => {
                                app.finish_upload();
                            },
                            KeyCode::Esc => {
                                app.stop_pass();
                            }
                            _ => {}
                        }
                    },
                    AppMode::Search => {
                        match key.code {
                            KeyCode::Char(c) => {
                                app.handle_input_char(c);
                                app.select_first();
                            },
                            KeyCode::Backspace => {
                                app.select_first();
                                let _ = app.input_buffer.pop();
                            },
                            KeyCode::Enter => app.connect(),
                            KeyCode::Down => app.next(),
                            KeyCode::Up => app.previous(),
                            KeyCode::Esc => {
                                app.stop_search();
                            }
                            _ => {}
                        }
                    },
                    AppMode::Upload => {
                        match key.code {
                            KeyCode::Char(c) => {
                                app.handle_input_char(c);
                            },
                            KeyCode::Backspace => { let _ = app.input_buffer.pop(); }
                            KeyCode::Enter => app.finish_upload(),
                            KeyCode::Esc => {
                                app.stop_input();
                            }
                            _ => {}
                        }
                    },
                    AppMode::Default => {
                        match key.code {
                            KeyCode::Char('q') | KeyCode::Esc => break,
                            KeyCode::Down => app.next(),
                            KeyCode::Up => app.previous(),
                            KeyCode::Enter => app.connect(),
                            KeyCode::Char('s') => app.start_search(),
                            KeyCode::Char('e') => app.edit_config(),
                            KeyCode::Char('u') => {
                                if app.state.selected().is_some() {
                                    app.start_input();
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
    }

    restore_terminal()?;
    Ok(())
}