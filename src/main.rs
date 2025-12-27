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
use std::io::{self, BufRead, BufReader};
use std::path::PathBuf;
use std::process::Command;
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
            status: "Press Enter to connect in right pane".to_string(),
            config_path,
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
}

fn main() -> Result<()> {
    // Setup terminal
    let mut terminal = setup_terminal()?;

    // Panic hook to restore terminal
    let original_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic_info| {
        let _ = restore_terminal();
        original_hook(panic_info);
    }));

    // Config path (Windows: %USERPROFILE%\.ssh\config)
    let user_profile = env::var("USERPROFILE")
        .context("USERPROFILE environment variable not set")?;
    let config_path = PathBuf::from(&user_profile).join(".ssh").join("config");

    // Load hosts
    let hosts = load_hosts(&config_path)
        .context("Failed to load SSH hosts from config")?;

    if hosts.is_empty() {
        println!("No valid Host entries found in {}", config_path.display());
        restore_terminal()?;
        return Ok(());
    }

    let mut app = App::new(hosts, config_path);

    // Main loop
    loop {
        terminal.draw(|frame| ui(frame, &mut app))?;

        if let Event::Key(key) = event::read()? {
            if key.kind == KeyEventKind::Press {
                match key.code {
                    KeyCode::Char('q') | KeyCode::Esc => break,
                    KeyCode::Char('j') | KeyCode::Down => app.next(),
                    KeyCode::Char('k') | KeyCode::Up => app.previous(),
                    KeyCode::Enter => {
                        if let Some(i) = app.state.selected() {
                            connect_to_host(&app.hosts[i], &mut app.status);
                        }
                    }
                    KeyCode::Char('e') => {
                        open_config_in_editor(&app.config_path);
                        app.status = "Config file opened in editor.\nPress any key to continue...".to_string();
                    }
                    _ => {}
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
        .split(f.area());

    // Left: Host list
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

    // Right: Status / Info
    let right = Paragraph::new(app.status.clone())
        .block(Block::default()
            .title("Status")
            .borders(Borders::ALL)
            .title_style(Style::default().fg(Color::Green)))
        .wrap(ratatui::widgets::Wrap::default());

    f.render_widget(right, chunks[1]);

    // Bottom help bar
    let help = Paragraph::new(
        Line::from(vec![
            Span::raw(" ↑↓ / j k "),
            Span::styled("navigate", Style::default().fg(Color::Yellow)),
            Span::raw("  •  "),
            Span::raw("Enter "),
            Span::styled("connect", Style::default().fg(Color::Yellow)),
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
        .constraints([Constraint::Min(0), Constraint::Length(1)])
        .split(f.size());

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
            // Save previous host if exists
            if let Some(h) = current_host.take() {
                hosts.push(h);
            }

            let rest = trimmed[4..].trim_start();
            if rest.starts_with('*') {
                continue; // skip wildcards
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

    // Add the last host
    if let Some(h) = current_host {
        hosts.push(h);
    }

    Ok(hosts)
}

fn connect_to_host(host: &Host, status: &mut String) -> Result<()> {
    // Build the ssh arguments
    let mut ssh_args: Vec<String> = Vec::new();

    let user_host = match (&host.user, &host.hostname) {
        (Some(user), Some(hostname)) => format!("{}@{}", user, hostname),
        (Some(user), None) => format!("{}@{}", user, host.name),
        (None, Some(hostname)) => hostname.clone(),
        (None, None) => host.name.clone(),
    };
    ssh_args.push(user_host);

    if let Some(id_file) = &host.identity_file {
        ssh_args.push("-i".to_string());
        ssh_args.push(id_file.clone());
    }

    // Update status message
    *status = format!("Opening new terminal pane for {}...\nCommand: ssh {}", host.name, ssh_args.join(" "));

    // Use Windows Terminal (wt) to create a fresh pane/tab
    let mut cmd = Command::new("wt");

    // Options:
    // - new-tab: opens in a new tab
    // - new-window: opens in a completely new window
    // - split-pane: opens in a split pane (like your original code)
    //
    // Recommendation: use "new-tab" for a fresh session in the same window
    cmd.args(["new-tab", "--title", &format!("SSH - {}", host.name)]);

    // Add the ssh command
    cmd.arg("ssh");
    cmd.args(&ssh_args);

    // Run the command
    match cmd.spawn() {
        Ok(mut child) => {
            // Give it a moment to open
            std::thread::sleep(std::time::Duration::from_millis(300));

            *status = format!(
                "New terminal tab opened for {}.\nUser: {:?}\nHostName: {:?}\nIdentityFile: {:?}",
                host.name, host.user, host.hostname, host.identity_file
            );

            // Optional: wait for the child to finish (not recommended for new-tab/new-window)
            // let _ = child.wait();
        }
        Err(e) => {
            *status = format!("Failed to open new terminal: {}\nTry running 'ssh {}' manually.", e, host.name);
        }
    }

    Ok(())
}

fn open_config_in_editor(path: &PathBuf) {
    let _ = Command::new("cmd")
        .args(["/C", "start", "", path.to_str().unwrap_or("")])
        .spawn();
}