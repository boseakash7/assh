use std::env;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Write};
use std::process::{Command};
use std::path::PathBuf;

const MAX_NAME: usize = 128;

#[derive(Clone)]
struct Host {
    name: String,
}

fn main() -> io::Result<()> {
    // Get USERPROFILE environment variable
    let user_profile = env::var("USERPROFILE")
        .map_err(|e| io::Error::new(io::ErrorKind::NotFound, format!("USERPROFILE not set: {}", e)))?;

    let config_path = PathBuf::from(&user_profile).join(".ssh").join("config");

    // Load hosts
    let hosts = load_hosts(&config_path)?;

    if hosts.is_empty() {
        println!("No valid Host entries found in config: {}", config_path.display());
        return Ok(());
    }

    // Sort hosts alphabetically
    let mut hosts = hosts;
    hosts.sort_by(|a, b| a.name.cmp(&b.name));

    // Main menu loop
    loop {
        println!("\nAvailable SSH hosts:");
        println!("----------------------------------------");
        for (i, host) in hosts.iter().enumerate() {
            println!("{:2}) {}", i + 1, host.name);
        }
        println!("----------------------------------------");

        println!("\nOptions:");
        println!("  Enter a number (1-{}) to connect", hosts.len());
        println!("  Enter 'e' to edit config file ({})", config_path.display());
        println!("  Enter '0' or 'q' to quit");
        print!("\nYour choice: ");
        io::stdout().flush()?;

        let mut input = String::new();
        io::stdin().read_line(&mut input)?;
        let input = input.trim();

        match input {
            // Quit
            "0" | "q" | "Q" => {
                println!("Goodbye!");
                return Ok(());
            }

            // Edit config
            "e" | "E" => {
                println!("Opening config file in default editor...");
                // On Windows, "start" opens the file with the default program (usually Notepad)
                let _ = Command::new("cmd")
                    .args(["/C", "start", "", config_path.to_str().unwrap()])
                    .spawn();
                println!("Config file opened. Changes will be picked up on next run.");
                continue;
            }

            _ => {
                // Try to parse as number
                match input.parse::<usize>() {
                    Ok(num) if num == 0 => {
                        println!("Goodbye!");
                        return Ok(());
                    }
                    Ok(num) if num >= 1 && num <= hosts.len() => {
                        let selected = &hosts[num - 1].name;
                        println!("\nConnecting to {}...", selected);

                        let status = Command::new("ssh")
                            .arg(selected)
                            .status();

                        match status {
                            Ok(exit_status) => {
                                if !exit_status.success() {
                                    if let Some(code) = exit_status.code() {
                                        println!("SSH exited with code {}", code);
                                    } else {
                                        println!("SSH terminated by signal");
                                    }
                                }
                            }
                            Err(e) => {
                                eprintln!("Failed to start SSH: {}", e);
                            }
                        }

                        println!("\nPress Enter to return to menu...");
                        let _ = io::stdin().read_line(&mut String::new());
                    }
                    _ => {
                        println!("Invalid choice. Must be between 1 and {} or 'e'/'q'.", hosts.len());
                    }
                }
            }
        }
    }
}

fn load_hosts(path: &std::path::Path) -> io::Result<Vec<Host>> {
    let file = match File::open(path) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("Error: Could not open SSH config at {}: {}", path.display(), e);
            return Err(e);
        }
    };

    let reader = BufReader::new(file);
    let mut hosts = Vec::new();

    for line_result in reader.lines() {
        let line = match line_result {
            Ok(l) => l,
            Err(e) => return Err(e),
        };

        let trimmed = line.trim();

        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }

        if trimmed.starts_with("Host ") || trimmed.starts_with("Host\t") {
            // Skip the "Host" keyword
            let rest = trimmed[4..].trim_start();

            // Skip wildcard hosts
            if rest.starts_with('*') {
                continue;
            }

            // Take the first word after "Host"
            if let Some(host_name) = rest.split_whitespace().next() {
                if !host_name.is_empty() && host_name.len() <= MAX_NAME {
                    hosts.push(Host {
                        name: host_name.to_string(),
                    });
                }
            }
        }
    }

    Ok(hosts)
}