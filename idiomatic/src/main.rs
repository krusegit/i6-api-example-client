//! Calls the echo-alpha and echo-beta APIs of the i6 platform.

use i6_api_sdk_client::apis::echo_alpha::{EchoError, EchoRequest, EchoStyle};
use i6_api_sdk_client::apis::echo_beta::{CaseStyle, Transform, TransformRequest};
use i6_api_sdk_client::{Error, I6Client};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = I6Client::from_env()?;

    // Repeat a message three times.
    let request = EchoRequest::new("hello ").repeat(3);
    let reply = client.echo_alpha().echo(&request).await?;
    println!("{}", reply.message);

    // Shout it.
    let request = EchoRequest::new("hello i6").style(EchoStyle::Shout);
    let reply = client.echo_alpha().echo(&request).await?;
    println!("{}", reply.message);

    // Run a text through a list of steps, applied in order.
    let request = TransformRequest::new(
        "hello platform",
        [
            Transform::replace("platform", "i6 world"),
            Transform::case(CaseStyle::Upper),
            Transform::reverse(),
            Transform::truncate(5),
        ],
    );
    let reply = client.echo_beta().transform(&request).await?;
    println!("{}", reply.result);

    // Every operation has its own typed errors.
    let request = EchoRequest::new("top secret plans");
    match client.echo_alpha().echo(&request).await {
        Ok(reply) => println!("{}", reply.message),
        Err(Error::Operation(EchoError::ForbiddenWord(e))) => {
            println!("{:?} is not allowed", e.word)
        }
        Err(Error::Operation(EchoError::ValidationError(e))) => {
            println!("{}: {}", e.field, e.reason)
        }
        Err(other) => return Err(other.into()),
    }

    Ok(())
}
