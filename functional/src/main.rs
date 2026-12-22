//! Calls the echo-alpha and echo-beta APIs of the i6 platform, in a functional style.

use std::error::Error as StdError;

use i6_api_sdk_client::apis::echo_alpha::{EchoError, EchoRequest, EchoStyle};
use i6_api_sdk_client::apis::echo_beta::{CaseStyle, Transform, TransformRequest};
use i6_api_sdk_client::{Error, I6Client};

/// The echoed message, or what the API has against it.
async fn echo(client: &I6Client, request: EchoRequest) -> Result<String, Box<dyn StdError>> {
    match client.echo_alpha().echo(&request).await {
        Ok(reply) => Ok(reply.message),
        Err(Error::Operation(EchoError::ForbiddenWord(e))) => {
            Ok(format!("{:?} is not allowed", e.word))
        }
        Err(Error::Operation(EchoError::ValidationError(e))) => {
            Ok(format!("{}: {}", e.field, e.reason))
        }
        Err(other) => Err(other.into()),
    }
}

/// The text after the last step.
async fn transform(
    client: &I6Client,
    request: TransformRequest,
) -> Result<String, Box<dyn StdError>> {
    let reply = client.echo_beta().transform(&request).await?;
    Ok(reply.result)
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn StdError>> {
    let client = I6Client::from_env()?;

    let steps = [
        Transform::replace("platform", "i6 world"),
        Transform::case(CaseStyle::Upper),
        Transform::reverse(),
        Transform::truncate(5),
    ];

    // The calls don't depend on each other, so they run concurrently.
    let (repeated, shouted, transformed, rejected) = tokio::try_join!(
        echo(&client, EchoRequest::new("hello ").repeat(3)),
        echo(
            &client,
            EchoRequest::new("hello i6").style(EchoStyle::Shout)
        ),
        transform(&client, TransformRequest::new("hello platform", steps)),
        echo(&client, EchoRequest::new("top secret plans")),
    )?;

    println!("{repeated}\n{shouted}\n{transformed}\n{rejected}");
    Ok(())
}
