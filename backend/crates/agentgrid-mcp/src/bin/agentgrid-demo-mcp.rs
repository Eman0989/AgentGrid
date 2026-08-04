use rmcp::{
    ServiceExt, handler::server::wrapper::Parameters, model::CallToolResult, schemars::JsonSchema,
    tool, tool_router, transport::stdio,
};
use serde::Deserialize;
use serde_json::json;

#[derive(Clone)]
struct AgentGridDemoServer;

#[derive(Debug, Deserialize, JsonSchema)]
struct EchoInput {
    /// Text returned unchanged by the tool.
    message: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct AddNumbersInput {
    /// First integer.
    left: i64,

    /// Second integer.
    right: i64,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct ProcessIdentityInput {}

#[derive(Debug, Deserialize, JsonSchema)]
struct ErrorInput {
    /// Safe error message returned to the caller.
    message: String,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct EnvironmentVariableInput {
    name: String,
}

#[tool_router(server_handler)]
impl AgentGridDemoServer {
    #[tool(description = "Return the supplied message unchanged")]
    fn echo(&self, Parameters(EchoInput { message }): Parameters<EchoInput>) -> CallToolResult {
        CallToolResult::structured(json!({
            "message": message,
        }))
    }

    #[tool(description = "Add two integers and return their sum")]
    fn add_numbers(
        &self,
        Parameters(AddNumbersInput { left, right }): Parameters<AddNumbersInput>,
    ) -> CallToolResult {
        CallToolResult::structured(json!({
            "left": left,
            "right": right,
            "sum": left + right,
        }))
    }

    #[tool(
        description = "Report whether an environment variable is present without returning its value"
    )]
    fn environment_variable_present(
        &self,
        Parameters(EnvironmentVariableInput { name }): Parameters<EnvironmentVariableInput>,
    ) -> CallToolResult {
        CallToolResult::structured(json!({
            "present": std::env::var_os(name).is_some(),
        }))
    }

    #[tool(description = "Return the current MCP child process identifier")]
    fn process_identity(
        &self,
        Parameters(ProcessIdentityInput {}): Parameters<ProcessIdentityInput>,
    ) -> CallToolResult {
        CallToolResult::structured(json!({
            "pid": std::process::id(),
        }))
    }

    #[tool(description = "Terminate the current demo MCP child process")]
    fn terminate_process(
        &self,
        Parameters(ProcessIdentityInput {}): Parameters<ProcessIdentityInput>,
    ) -> CallToolResult {
        std::process::exit(17)
    }

    #[tool(description = "Return a deterministic tool-level error")]
    fn return_error(
        &self,
        Parameters(ErrorInput { message }): Parameters<ErrorInput>,
    ) -> CallToolResult {
        CallToolResult::structured_error(json!({
            "error_code": "DEMO_TOOL_ERROR",
            "message": message,
        }))
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let service = AgentGridDemoServer.serve(stdio()).await?;

    service.waiting().await?;

    Ok(())
}
