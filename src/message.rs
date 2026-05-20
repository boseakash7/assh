use std::sync::mpsc::Sender;

pub enum Message {
    UpdateUI,    
    Text(String),
    Uploading,
    UploadCanceled,
    UploadCompleted
}

pub fn update_ui(tx: &Sender<Message>) {
    send_message(tx, Message::UpdateUI);
}

pub fn send_text(tx: &Sender<Message>, message: String) {
    send_message(tx, Message::Text(message));    
    update_ui(tx);
}

pub fn send_message(tx: &Sender<Message>, message: Message) {
    let _ = tx.send(message);   
}