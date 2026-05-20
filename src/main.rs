mod protocol;
mod db;
mod tools;
mod handler;

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};



#[tokio::main]
async fn main() {
    let pool = db::create_pool().await;
    let stdin = tokio::io::stdin();
    let mut stdout = tokio::io::stdout();
    let mut reader = BufReader::new(stdin);

    let mut line = String::new();
    loop {
        line.clear();
        let bytes_read = reader.read_line(&mut line).await.expect("Failed to read line");
        if bytes_read == 0 {
            break; // EOF
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;  // skip blank lines
        }
         // Build a response (None means it was a notification — no reply needed)
        let response = handler::handle(trimmed,&pool).await;

        if let Some(resp) = response {
            let mut out = serde_json::to_string(&resp)
                .expect("serialization can't fail for our types");

            out.push('\n');  // MCP requires newline-delimited output

            stdout.write_all(out.as_bytes()).await.expect("failed to write to stdout");
            stdout.flush().await.expect("failed to flush stdout");
        }
    }


}

