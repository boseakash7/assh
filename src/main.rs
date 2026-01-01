use anyhow::{ Context, Result };
use assh::ui::{self, ui};
use crossterm::event::{self, Event, KeyCode, KeyEventKind};

use assh::action::{connect_to_host};
use assh::app::App;
use assh::config::load_hosts;
use assh::terminal::{restore_terminal, setup_terminal};
use std::env;
use std::path::PathBuf;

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

    let mut app = App::new(hosts, config_path);

    loop {
        terminal.draw(|frame| ui(frame, &mut app))?;

        if let Event::Key(key) = event::read()? {
            if key.kind == KeyEventKind::Press {
                if app.search_mode {
                    match key.code {
                        KeyCode::Char(c) => app.handle_input_char(c),
                        KeyCode::Backspace => { let _ = app.input_buffer.pop(); },
                        KeyCode::Down => app.next(),
                        KeyCode::Up => app.previous(),              
                        KeyCode::Esc => {
                            app.stop_search();
                        }
                        _ => {}
                    }
                } else if app.input_mode {
                    match key.code {
                        KeyCode::Char(c) => app.handle_input_char(c),
                        KeyCode::Backspace => { let _ = app.input_buffer.pop(); }
                        KeyCode::Enter => app.finish_input(),                        
                        KeyCode::Esc => {
                            app.stop_input();
                        }
                        _ => {}
                    }
                } else {
                    match key.code {
                        KeyCode::Char('q') | KeyCode::Esc => break,
                        KeyCode::Down => app.next(),
                        KeyCode::Up => app.previous(),
                        KeyCode::Enter => {
                            if let Some(i) = app.state.selected() {
                                let selected_host = aqspp.hosts[i].clone();
                                connect_to_host(&selected_host, &mut app.status)?;
                            }
                        }
                        KeyCode::Char('s') => app.start_search(),
                        KeyCode::Char('e') => app.edit_config(),
                        KeyCode::Char('u') => {
                            if app.state.selected().is_some() {
                                app.start_input();
                            } else {
                                app.status = "Select a host first.".to_string();
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    restore_terminal()?;
    Ok(())
}