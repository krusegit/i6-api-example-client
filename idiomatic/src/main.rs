//! Calls the echo-alpha and echo-beta APIs of the i6 platform.
//!
//!     cargo run -p i6-example-idiomatic -- https://localhost:8443
//!
//! The base URL comes from the first argument, then `I6_BASE_URL`, then
//! `https://localhost:8443`.

use std::env;

use i6_api_sdk_client::apis::{echo_alpha, echo_beta};
use i6_api_sdk_client::{Error, I6Client};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let base_url = env::args()
        .nth(1)
        .or_else(|| env::var("I6_BASE_URL").ok())
        .unwrap_or_else(|| "https://localhost:8443".to_string());
    let client = I6Client::new(&base_url)?;
    println!("i6 platform at {}", client.base_url());

    // A plain echo: the message repeated three times.
    let request = echo_alpha::EchoRequest {
        message: "hello ".to_string(),
        repeat: Some(3),
        style: None,
    };
    let reply = client.echo_alpha().echo(&request).await?;
    println!(
        "\necho: {:?} (served by {})",
        reply.message, reply.served_by
    );

    // The `style` enum.
    for style in [
        echo_alpha::EchoStyle::Plain,
        echo_alpha::EchoStyle::Shout,
        echo_alpha::EchoStyle::Whisper,
    ] {
        let request = echo_alpha::EchoRequest {
            message: "Hello i6".to_string(),
            repeat: None,
            style: Some(style),
        };
        let reply = client.echo_alpha().echo(&request).await?;
        println!("echo {:?}: {}", reply.style, reply.message);
    }

    // echo-beta `transform`: a list of union steps applied in order.
    let request = echo_beta::TransformRequest {
        text: "hello platform".to_string(),
        steps: vec![
            echo_beta::Transform::Replace(echo_beta::Replace {
                from: "platform".to_string(),
                to: "i6 world".to_string(),
            }),
            echo_beta::Transform::Case(echo_beta::Case {
                style: echo_beta::CaseStyle::Upper,
            }),
            echo_beta::Transform::Reverse(echo_beta::Reverse {}),
            echo_beta::Transform::Truncate(echo_beta::Truncate { max_chars: 5 }),
        ],
    };
    let reply = client.echo_beta().transform(&request).await?;
    println!("\ntransform: {:?}", reply.result);
    for applied in &reply.applied {
        println!(
            "  step {} {:?}: {:?}",
            applied.step_index, applied.kind, applied.output
        );
    }
    for (name, value) in &reply.stats {
        println!("  stats {name} = {value}");
    }

    // Typed errors: every operation has its own error enum.
    println!();
    let failing_echoes = [
        ("top secret plans".to_string(), None), // ForbiddenWord
        ("trigger:quota".to_string(), None),    // QuotaExceeded
        ("hello".to_string(), Some(0)),         // ValidationError: repeat must be 1..=100
        ("x".repeat(1001), Some(100)),          // ValidationError: output over 100000 chars
    ];
    for (message, repeat) in failing_echoes {
        let request = echo_alpha::EchoRequest {
            message,
            repeat,
            style: None,
        };
        match client.echo_alpha().echo(&request).await {
            Ok(reply) => println!("echo succeeded: {}", reply.message),
            Err(Error::Operation(echo_alpha::EchoError::ForbiddenWord(e))) => {
                println!("ForbiddenWord: the word {:?} is not allowed", e.word);
            }
            Err(Error::Operation(echo_alpha::EchoError::QuotaExceeded(e))) => {
                println!(
                    "QuotaExceeded: retryable = {}, retry after {:?}",
                    echo_alpha::QuotaExceeded::RETRYABLE,
                    e.retry_after()
                );
            }
            Err(Error::Operation(echo_alpha::EchoError::ValidationError(e))) => {
                println!("ValidationError: field {:?}: {}", e.field, e.reason);
            }
            Err(Error::Operation(echo_alpha::EchoError::Unknown(e))) => {
                println!(
                    "error type unknown to this SDK: {} {}: {}",
                    e.status, e.code, e.message
                );
            }
            Err(Error::Operation(other)) => println!("other API error: {other}"),
            Err(other) => return Err(other.into()),
        }
    }

    let failing_transforms = [
        // ValidationError: at most 16 steps.
        (
            "abc".to_string(),
            vec![echo_beta::Transform::Reverse(echo_beta::Reverse {}); 17],
        ),
        // ValidationError: `replace` needs a non-empty `from`.
        (
            "abc".to_string(),
            vec![echo_beta::Transform::Replace(echo_beta::Replace {
                from: String::new(),
                to: "x".to_string(),
            })],
        ),
        // ResultTooLarge: 200 characters, each replaced by 64, is over 10000.
        (
            "a".repeat(200),
            vec![echo_beta::Transform::Replace(echo_beta::Replace {
                from: "a".to_string(),
                to: "b".repeat(64),
            })],
        ),
    ];
    for (text, steps) in failing_transforms {
        let request = echo_beta::TransformRequest { text, steps };
        match client.echo_beta().transform(&request).await {
            Ok(reply) => println!("transform succeeded: {}", reply.result),
            Err(Error::Operation(echo_beta::TransformError::ValidationError(e))) => {
                println!("ValidationError: field {:?}: {}", e.field, e.reason);
            }
            Err(Error::Operation(echo_beta::TransformError::ResultTooLarge(e))) => {
                println!(
                    "ResultTooLarge: step {} would exceed {} characters",
                    e.step_index, e.max_chars
                );
            }
            Err(Error::Operation(echo_beta::TransformError::Unknown(e))) => {
                println!(
                    "error type unknown to this SDK: {} {}: {}",
                    e.status, e.code, e.message
                );
            }
            Err(Error::Operation(other)) => println!("other API error: {other}"),
            Err(other) => return Err(other.into()),
        }
    }

    println!("\ndone");
    Ok(())
}
