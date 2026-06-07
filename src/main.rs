use rmcp::{tool, tool_router, ServiceExt, transport::stdio};

#[derive(Clone)]
struct Calculator;

#[tool_router(server_handler)]
impl Calculator {
    #[tool(description = "Return the current time in UTC")]
    fn current_time(&self) -> String {
        chrono::Utc::now().to_rfc3339()
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let service = Calculator.serve(stdio()).await?;
    service.waiting().await?;
    Ok(())
}
