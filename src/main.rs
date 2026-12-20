//! Example application for the i6 API platform.
//!
//! Calls `echo-alpha` (`info`, `echo`) and `echo-beta` (`info`, `reverse`)
//! through the proxy, verifies the answers and prints a summary.
#![forbid(unsafe_code)]
#![expect(
    clippy::redundant_pub_crate,
    reason = "conflicts with the denied rustc `unreachable_pub` lint: crate-internal items in \
              private modules must be `pub(crate)`"
)]

mod config;
mod verify;

use std::process::ExitCode;

use config::Command;
use i6_api_sdk_client::I6Client;
use i6_api_sdk_client::apis::{echo_alpha, echo_beta};

#[tokio::main]
async fn main() -> ExitCode {
    let env_proxy = std::env::var(config::PROXY_ENV).ok();
    let proxy_url = match config::resolve(std::env::args().skip(1), env_proxy) {
        Ok(Command::Help) => {
            println!("{}", config::USAGE);
            return ExitCode::SUCCESS;
        }
        Ok(Command::Run { proxy_url }) => proxy_url,
        Err(message) => {
            eprintln!("error: {message}");
            return ExitCode::FAILURE;
        }
    };
    match run(&proxy_url).await {
        Ok(()) => {
            println!("\nall checks passed against {proxy_url}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

/// Runs all calls and checks, stopping at the first failure.
async fn run(proxy_url: &str) -> Result<(), String> {
    let client = I6Client::new(proxy_url).map_err(|err| chain(&err))?;
    println!("i6 proxy: {}", client.base_url());

    let alpha = client.echo_alpha();
    let info = alpha
        .info()
        .await
        .map_err(|err| format!("echo-alpha info: {}", chain(&err)))?;
    show("echo-alpha info", serde_json::to_string_pretty(&info))?;
    verify::info("echo-alpha", &info.name, &info.version, &info.instance)?;

    let request = echo_alpha::EchoRequest {
        message: "hello i6 ".to_owned(),
        repeat: Some(3),
    };
    let echoed = alpha
        .echo(&request)
        .await
        .map_err(|err| format!("echo-alpha echo: {}", chain(&err)))?;
    show("echo-alpha echo", serde_json::to_string_pretty(&echoed))?;
    verify::echo(&request, &echoed)?;

    let beta = client.echo_beta();
    let info = beta
        .info()
        .await
        .map_err(|err| format!("echo-beta info: {}", chain(&err)))?;
    show("echo-beta info", serde_json::to_string_pretty(&info))?;
    verify::info("echo-beta", &info.name, &info.version, &info.instance)?;

    let request = echo_beta::ReverseRequest {
        text: "hello from i6".to_owned(),
        tags: vec!["example".to_owned(), "http2".to_owned()],
        uppercase: Some(true),
    };
    let reversed = beta
        .reverse(&request)
        .await
        .map_err(|err| format!("echo-beta reverse: {}", chain(&err)))?;
    show("echo-beta reverse", serde_json::to_string_pretty(&reversed))?;
    verify::reverse(&request, &reversed)
}

/// Prints a labelled, pretty-printed JSON response.
fn show(label: &str, json: Result<String, serde_json::Error>) -> Result<(), String> {
    let json = json.map_err(|err| format!("{label}: {}", chain(&err)))?;
    println!("\n== {label}\n{json}");
    Ok(())
}

/// Formats an error with its chain of sources (`outer: inner: ...`), skipping
/// causes whose message the outer text already contains.
fn chain(err: &dyn std::error::Error) -> String {
    let mut text = err.to_string();
    let mut source = err.source();
    while let Some(cause) = source {
        let message = cause.to_string();
        if !text.contains(&message) {
            text.push_str(": ");
            text.push_str(&message);
        }
        source = cause.source();
    }
    text
}
