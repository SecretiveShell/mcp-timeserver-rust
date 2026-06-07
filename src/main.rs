mod relative_time;
mod resources;
mod server;
mod time;
mod tools;

use rmcp::{ServiceExt, transport::stdio};
use server::TimeServer;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let service = TimeServer.serve(stdio()).await?;
    service.waiting().await?;
    Ok(())
}
