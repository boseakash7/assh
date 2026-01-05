use crate::host::Host;
use std::error::Error;
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command};
use std::sync::mpsc::Sender;
use std::thread;
use std::time::Duration;

pub fn connect_to_host(host: &Host, tx: Sender<String>) {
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

    let _ = tx.send(format!(
        "Opening new terminal tab for {}...\nCommand: ssh {}",
        host.name,
        ssh_args.join(" ")
    ));

    let mut cmd = Command::new("wt");
    cmd.args(["new-tab", "--title", &format!("SSH - {}", host.name)]);
    cmd.arg("ssh");
    cmd.args(&ssh_args);

    match cmd.spawn() {
        Ok(mut _child) => {
            thread::sleep(Duration::from_millis(300));
            let _ = tx.send(format!(
                "New terminal tab opened for {}.\nUser: {:?}\nHostName: {:?}\nIdentityFile: {:?}",
                host.name, host.user, host.hostname, host.identity_file
            ));
        }
        Err(e) => {
            let _ = tx.send(format!(
                "Failed to open new terminal: {}\nTry running 'ssh {}' manually.",
                e, user_host
            ));
        }
    }
}

pub fn upload_file(host: &Host, tx: &Sender<String>) -> Result<(), Box<dyn Error>> {
    let local_path= host.file_to_copy.clone().unwrap_or(String::new());

    let local_path_buf = PathBuf::from(&local_path);
    if !local_path_buf.exists() || !local_path_buf.is_file() {
        let _ = tx.send(format!(
            "Error: File not found or not a file: {}",
            local_path
        ));
        return Ok(());
    }

    let user_host = match (&host.user, &host.hostname) {
        (Some(user), Some(hostname)) => format!("{}@{}", user, hostname),
        (Some(user), None) => format!("{}@{}", user, &host.name),
        (None, Some(hostname)) => hostname.clone(),
        (None, None) => host.name.clone(),
    };

    let remote_path = format!("{}:~/", user_host);
    let filename = local_path_buf
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("file");

    let _ = tx.send(format!(
        "Uploading {} to {}:~/{filename} ...",
        local_path, user_host
    ));

    let mut local_file = File::open(local_path)?;
    let file_size = local_file.metadata()?.len();
    
    let Some(sess) = & host.session else {
        return Ok(());
    };
    let sftp = sess.sftp()?;    
    let mut remote_file =  sftp.create(Path::new(&remote_path))?;

    let mut buffer = [0u8; 32_768]; // 32KB chunks
    let mut total_uploaded: u64 = 0;

    loop {
        let n = local_file.read(&mut buffer)?;
        if n == 0 {
            break;
        }

        remote_file.write_all(&buffer[..n])?;
        total_uploaded += n as u64;
        remote_file.flush()?; // Optional: ensure progress updates frequently
    }

    let _ = tx.send(format!(
        "Filesize: {}\nTotal Upload:{}", file_size, total_uploaded
    ));

    
    Ok(())
}

pub fn open_config_in_editor(path: &PathBuf) {
    let _ = Command::new("cmd")
        .args(["/C", "start", "", path.to_str().unwrap_or("")])
        .spawn();
}


fn parse_scp_progress(line: &str) -> Option<String> {
    let parts: Vec<&str> = line.split_whitespace().collect();
    if parts.len() < 7 {
        return None;
    }

    // Expected format: filename  percent%  transferred  speed  time  ETA
    let percent_str = parts.get(1)?; // "45%"
    let transferred = parts.get(2)?; // "10MB"
    let speed = parts.get(3)?;       // "2.5MB/s"
    let eta = parts.get(5)?;         // "00:01:23"

    let percent = percent_str.trim_end_matches('%').parse::<u32>().ok()?;

    Some(format!(
        "{}%  ({})  {}  ETA {}",
        percent, transferred, speed, eta
    ))
}