use crate::host::Host;
use anyhow::Result;
use ratatui::buffer::Buffer;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;
use std::thread;
use std::time::Duration;

pub fn connect_to_host(host: &Host, status: &mut String) -> Result<()> {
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
        Ok(mut _child) => {
            thread::sleep(Duration::from_millis(300));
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

pub fn upload_file(host: &Host, local_path: &str, tx: Sender<String>) -> Result<()> {
    let local_path_buf = PathBuf::from(local_path);
    if !local_path_buf.exists() || !local_path_buf.is_file() {
        tx.send(format!("Error: File not found or not a file: {}", local_path)).unwrap();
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

    tx.send(format!("Uploading {} to {}:~/ ...", local_path, user_host)).unwrap();

    // *status = format!("Uploading {} to {}:~/ ...", local_path, user_host);

    match cmd.output() {
        Ok(output) if output.status.success() => {
            let verbose = String::from_utf8_lossy(&output.stdout);
            tx.send(format!(
                "Upload successful!\n{} → {}:~/{}\n\n{}",
                local_path,
                user_host,
                local_path_buf.file_name().unwrap_or_default().to_string_lossy(),
                verbose
            )).unwrap();
        }
        Ok(output) => {
            let err = String::from_utf8_lossy(&output.stderr);
            tx.send(format!("Upload failed:\n{}", err.trim())).unwrap();
        }
        Err(e) => {
            tx.send(format!("Failed to execute scp: {}", e)).unwrap();
        }
    }

    Ok(())
}

pub fn open_config_in_editor(path: &PathBuf) {
    let _ = Command::new("cmd")
        .args(["/C", "start", "", path.to_str().unwrap_or("")])
        .spawn();
}