use crate::host::Host;
use anyhow::{Context, Result};
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;

pub fn load_hosts(path: &PathBuf) -> Result<Vec<Host>> {
    let file = File::open(path)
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