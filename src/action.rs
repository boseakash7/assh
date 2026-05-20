use crate::host::Host;
use crate::message::{Message, send_message, send_text};
use std::error::Error;
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::thread;
use std::time::{Duration, Instant};

pub fn connect_to_host(host: &Host, tx: &Sender<Message>) {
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

    send_text(tx, format!(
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
            send_text(tx, format!(
                    "New terminal tab opened for {}.\nUser: {:?}\nHostName: {:?}\nIdentityFile: {:?}",
                    host.name, host.user, host.hostname, host.identity_file
                ));
        }
        Err(e) => {
            send_text(tx, format!(
                    "Failed to open new terminal: {}\nTry running 'ssh {}' manually.",
                    e, user_host
                ));
        }
    }
}

pub fn upload_file(host: &Host, tx: &Sender<Message>, cancel: Arc<AtomicBool>) -> Result<(), Box<dyn Error>> {    
    let local_path_buf = host.file_to_copy.clone().unwrap_or_default();

    let user_host = match (&host.user, &host.hostname) {
        (Some(user), Some(hostname)) => format!("{}@{}", user, hostname),
        (Some(user), None) => format!("{}@{}", user, &host.name),
        (None, Some(hostname)) => hostname.clone(),
        (None, None) => host.name.clone(),
    };
    let local_path = local_path_buf.to_str().unwrap();

    let mut local_file = File::open(&local_path)?;
    let file_size = local_file.metadata()?.len();

    let Some(sess) = &host.session else {
        return Ok(());
    };
    let sftp = sess.sftp()?;
    let remote_cwd: PathBuf = sftp.realpath(Path::new(".")).unwrap_or_else(|_| PathBuf::from("/"));

    let filename = local_path_buf
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("file");
    let remote_path = remote_cwd.join(filename);    

    send_text(tx, format!(
        "Uploading {} to {}:{} ...",
        local_path, user_host, remote_path.display()
    ));

    let mut remote_file = sftp.create(&remote_path)?;
    let mut buffer = [0u8; 64 * 1024]; // 64KB buffer
    let mut total_uploaded: u64 = 0;

    // For speed calculation
    let start_time = Instant::now();
    let mut last_update_time = start_time;
    let mut last_uploaded: u64 = 0;

    loop {

        if cancel.load(Ordering::Relaxed) {
            return Err(format!("Upload is now canceled.").into());
        }

        let n = local_file.read(&mut buffer)?;
        if n == 0 {
            break;
        }

        remote_file.write_all(&buffer[..n])?;
        total_uploaded += n as u64;

        let now = Instant::now();
        let elapsed_since_last = (now - last_update_time).as_secs_f64();

        // Update UI every ~0.5 seconds to avoid spamming
        if elapsed_since_last >= 0.5 || total_uploaded == file_size {
                     
            let recent_speed = if elapsed_since_last > 0.0 {
                (total_uploaded - last_uploaded) as f64 / elapsed_since_last / 1024.0
            } else {
                0 as f64
            };

            let percentage = if file_size > 0 {
                (total_uploaded as f64 / file_size as f64 * 100.0).round() as u64
            } else {
                100
            };

            let speed_str = if recent_speed >= 1024.0 {
                format!("{:.1} MB/s", recent_speed / 1024.0)
            } else {
                format!("{:.1} KB/s", recent_speed)
            };

            send_text(tx, format!(
                "UPLOADING\n\n\
                Source: {}\n\
                Destination: {}:{}\n\n\
                Progress: {}% ({:.2} / {:.2} MB)\n\
                Speed: {}",
                local_path,
                user_host,
                remote_path.display(),
                percentage,
                total_uploaded as f64 / 1_048_576.0,
                file_size as f64 / 1_048_576.0,
                speed_str
            ));

            last_update_time = now;
            last_uploaded = total_uploaded;
        }

        remote_file.flush()?; // Optional, but helps with real-time feedback on some servers
    }

    // Final 100% message
    send_text(tx, format!(
        "UPLOAD COMPLETE\n\n{} → {}:{}\n100% ({:.2} MB)",
        local_path,
        user_host,
        remote_path.display(),
        file_size as f64 / 1_048_576.0
    ));
    send_message(tx, Message::UploadCompleted);

    Ok(())
}

pub fn open_config_in_editor(path: &PathBuf) {
    let _ = Command::new("cmd")
        .args(["/C", "start", "", path.to_str().unwrap_or("")])
        .spawn();
}
