use anyhow::{Context, Result};
use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind},
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
    ExecutableCommand,
};
use ratatui::{
    prelude::*,
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph},
};
use std::env;
use std::io::{self, BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

#[derive(Clone)]
struct Host {
    name: String,
    hostname: Option<String>,
    user: Option<String>,
    identity_file: Option<String>,
}

struct App {
    hosts: Vec<Host>,
    state: ListState,
    status: String,
    config_path: PathBuf,
    input_mode: bool,
    input_buffer: String,
}

impl App {
    fn new(hosts: Vec<Host>, config_path: PathBuf) -> Self {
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
            input_buffer: String::new(),
        }
    }

    fn next(&mut self) {
        let i = match self.state.selected() {
            Some(i) => if i >= self.hosts.len() - 1 { 0 } else { i + 1 },
            None => 0,
        };
        self.state.select(Some(i));
    }

    fn previous(&mut self) {
        let i = match self.state.selected() {
            Some(i) => if i == 0 { self.hosts.len() - 1 } else { i - 1 },
            None => 0,
        };
        self.state.select(Some(i));
    }

    fn start_input(&mut self) {
        self.input_mode = true;
        self.input_buffer.clear();
        self.status = "Enter local file path to upload (Esc to cancel):".to_string();
    }

    fn handle_input_char(&mut self, c: char) {
        self.input_buffer.push(c);
    }

    fn finish_input(&mut self) {
        let path = self.input_buffer.trim().to_string();
        if path.is_empty() {
            self.status = "Upload cancelled.".to_string();
        } else {
            if let Some(i) = self.state.selected() {
                let host = &self.hosts[i];
                let _ = upload_file(host, &path, &mut self.status);
            }
        }
        self.input_mode = false;
        self.input_buffer.clear();
    }
}

fn main() -> Result<()> {
    let mut terminal = setup_terminal()?;

    let original_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic_info| {
        let _ = restore_terminal();
        original_hook(panic_info);
    }));

    let user_profile = env::var("USERPROFILE")
        .context("USERPROFILE environment variable not set")?;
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
                if app.input_mode {
                    match key.code {
                        KeyCode::Char(c) => app.handle_input_char(c),
                        KeyCode::Backspace => { let _ = app.input_buffer.pop(); }
                        KeyCode::Enter => app.finish_input(),
                        KeyCode::Esc => {
                            app.input_mode = false;
                            app.status = "Upload cancelled.".to_string();
                        }
                        _ => {}
                    }
                } else {
                    match key.code {
                        KeyCode::Char('q') | KeyCode::Esc => break,
                        KeyCode::Char('s') | KeyCode::Down => app.next(),
                        KeyCode::Char('w') | KeyCode::Up => app.previous(),
                        KeyCode::Enter => {
                            if let Some(i) = app.state.selected() {
                                let selected_host = app.hosts[i].clone();
                                connect_to_host(&selected_host, &mut app.status);
                            }
                        }
                        KeyCode::Char('e') => {
                            open_config_in_editor(&app.config_path);
                            app.status = "Config file opened in editor.\nPress any key to continue...".to_string();
                        }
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

fn setup_terminal() -> Result<ratatui::Terminal<impl Backend>> {
    let mut stdout = io::stdout();
    enable_raw_mode()?;
    stdout.execute(EnterAlternateScreen)?;
    Ok(ratatui::Terminal::new(CrosstermBackend::new(stdout))?)
}

fn restore_terminal() -> Result<()> {
    let mut stdout = io::stdout();
    disable_raw_mode()?;
    stdout.execute(LeaveAlternateScreen)?;
    Ok(())
}

fn ui(f: &mut Frame, app: &mut App) {
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(40), Constraint::Percentage(60)])
        .split(Rect::new(0, 0, f.area().width, f.area().height - 1));

    let items: Vec<ListItem> = app.hosts.iter()
        .map(|h| ListItem::new(h.name.clone()))
        .collect();

    let list = List::new(items)
        .block(Block::default()
            .title("SSH Hosts from ~/.ssh/config")
            .borders(Borders::ALL)
            .title_style(Style::default().fg(Color::Cyan)))
        .highlight_style(Style::default().fg(Color::Black).bg(Color::Yellow))
        .highlight_symbol(">> ");

    f.render_stateful_widget(list, chunks[0], &mut app.state);

    let right_content = if app.input_mode {
        format!("{}\n> {}", app.status, app.input_buffer)
    } else {
        app.status.clone()
    };

    let right = Paragraph::new(right_content)
        .block(Block::default()
            .title("Status")
            .borders(Borders::ALL)
            .title_style(Style::default().fg(Color::Green)))
        .wrap(ratatui::widgets::Wrap::default());

    f.render_widget(right, chunks[1]);

    let help = Paragraph::new(
        Line::from(vec![
            Span::raw(" ↑↓ / w s "),
            Span::styled("navigate", Style::default().fg(Color::Yellow)),
            Span::raw("  •  "),
            Span::raw("Enter "),
            Span::styled("connect", Style::default().fg(Color::Yellow)),
            Span::raw("  •  "),
            Span::raw("u "),
            Span::styled("upload file", Style::default().fg(Color::Yellow)),
            Span::raw("  •  "),
            Span::raw("e "),
            Span::styled("edit config", Style::default().fg(Color::Yellow)),
            Span::raw("  •  "),
            Span::raw("q / Esc "),
            Span::styled("quit", Style::default().fg(Color::Yellow)),
        ]),
    )
    .alignment(Alignment::Center)
    .block(Block::default().borders(Borders::TOP));

    let bottom = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(2), Constraint::Max(2)])
        .split(f.area());

    f.render_widget(help, bottom[1]);
}

fn load_hosts(path: &PathBuf) -> Result<Vec<Host>> {
    let file = std::fs::File::open(path)
        .context(format!("Could not open {}", path.display()))?;

    let reader = BufReader::new(file);
    let mut hosts = Vec::new();
    let mut current_host: Option<Host> = None;

    for line_result in reader.lines() {
        let line = line_result?;
        let trimmed = line.trim();

        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }

        if trimmed.to_lowercase().starts_with("host ") || trimmed.starts_with("Host\t") {
            if let Some(h) = current_host.take() {
                hosts.push(h);
            }

            let rest = trimmed[4..].trim_start();
            if rest.starts_with('*') {
                continue;
            }

            if let Some(host_name) = rest.split_whitespace().next() {
                if host_name.is_empty() {
                    continue;
                }
                current_host = Some(Host {
                    name: host_name.to_string(),
                    hostname: None,
                    user: None,
                    identity_file: None,
                });
            }
        } else if let Some(host) = current_host.as_mut() {
            if trimmed.to_lowercase().starts_with("hostname ") {
                let value = trimmed[9..].trim().trim_matches('"');
                host.hostname = Some(value.to_string());
            } else if trimmed.to_lowercase().starts_with("user ") {
                let value = trimmed[5..].trim();
                host.user = Some(value.to_string());
            } else if trimmed.to_lowercase().starts_with("identityfile ") {
                let value = trimmed[13..].trim().trim_matches('"');
                host.identity_file = Some(value.to_string());
            }
        }
    }

    if let Some(h) = current_host {
        hosts.push(h);
    }

    Ok(hosts)
}

fn connect_to_host(host: &Host, status: &mut String) -> Result<()> {
    let user_host = match (&host.user, &host.hostname) {
        (Some(user), Some(hostname)) => format!("{}@{}", user, hostname),
        (Some(user), None) => format!("{}@{}", user, host.name),
        (None, Some(hostname)) => hostname.clone(),
        (None, None) => host.name.clone(),
    };

    let mut ssh_args: Vec<String> = vec![user_host.clone()];

    if let Some(id_file) = &host.identity_file {
        ssh_args.push("-i".to_string());
        ssh_args.push(id_file.clone());
    }

    *status = format!("Opening new terminal tab for {}...\nCommand: ssh {}", host.name, ssh_args.join(" "));

    let mut cmd = Command::new("wt");
    cmd.args(["new-tab", "--title", &format!("SSH - {}", host.name)]);
    cmd.arg("ssh");
    cmd.args(&ssh_args);

    match cmd.spawn() {
        Ok(mut child) => {
            std::thread::sleep(Duration::from_millis(300));
            *status = format!(
                "New terminal tab opened for {}.\nUser: {:?}\nHostName: {:?}\nIdentityFile: {:?}",
                host.name, host.user, host.hostname, host.identity_file
            );
        }
        Err(e) => {
            *status = format!("Failed to open new terminal: {}\nTry running 'ssh {}' manually.", e, user_host);
        }
    }

    Ok(())
}

fn upload_file(host: &Host, local_path: &str, status: &mut String) -> Result<()> {
    let local_path_buf = PathBuf::from(local_path);
    if !local_path_buf.exists() || !local_path_buf.is_file() {
        *status = format!("Error: File not found or not a file: {}", local_path);
        return Ok(());
    }

    let user_host = match (&host.user, &host.hostname) {
        (Some(user), Some(hostname)) => format!("{}@{}", user, hostname),
        (Some(user), None) => format!("{}@{}", user, host.name),
        (None, Some(hostname)) => hostname.clone(),
        (None, None) => host.name.clone(),
    };

    let remote_path = format!("{}:~/", user_host);

    let mut cmd = Command::new("scp");
    if let Some(id_file) = &host.identity_file {
        cmd.arg("-i").arg(id_file);
    }
    cmd.arg(local_path);
    cmd.arg(&remote_path);
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());

    *status = format!("Uploading {} to {}:~/ ...", local_path, user_host);

    match cmd.output() {
        Ok(output) if output.status.success() => {
            *status = format!(
                "Upload successful!\n{} → {}:~/{}",
                local_path,
                user_host,
                local_path_buf.file_name().unwrap_or_default().to_string_lossy()
            );
        }
        Ok(output) => {
            let err = String::from_utf8_lossy(&output.stderr);
            *status = format!("Upload failed:\n{}", err.trim());
        }
        Err(e) => {
            *status = format!("Failed to execute scp: {}", e);
        }
    }

    Ok(())
}

fn open_config_in_editor(path: &PathBuf) {
    let _ = Command::new("cmd")
        .args(["/C", "start", "", path.to_str().unwrap_or("")])
        .spawn();
}