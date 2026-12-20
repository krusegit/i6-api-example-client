//! Calls the echo-alpha and echo-beta APIs of the i6 platform, as data and
//! pure functions.
//!
//!     cargo run -p i6-example-functional -- https://localhost:8443
//!
//! The base URL comes from the first argument, then `I6_BASE_URL`, then
//! `https://localhost:8443`. Each scenario is a call plus the outcome it should
//! have. The core maps scenarios and their results to report lines; `main`
//! does the effects (configuration, network, printing) and exits non-zero if
//! any outcome differs from the expected one.

use std::env;
use std::process::ExitCode;

use futures_util::future::join_all;
use i6_api_sdk_client::apis::{echo_alpha, echo_beta};
use i6_api_sdk_client::{Error, I6Client};

const DEFAULT_BASE_URL: &str = "https://localhost:8443";

/// A call to the platform.
#[derive(Debug, Clone)]
enum Call {
    Echo(echo_alpha::EchoRequest),
    Transform(echo_beta::TransformRequest),
}

/// The kind of outcome: success, a typed error (a `ValidationError` with the
/// path of the offending field), or a failure to get an answer.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Kind {
    Success,
    ForbiddenWord,
    QuotaExceeded,
    ValidationError(String),
    ResultTooLarge,
    OtherApiError,
    UnknownApiError,
    NoAnswer,
}

/// What a call produced.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Outcome {
    kind: Kind,
    detail: String,
}

/// A named call and the outcome kind it should have.
#[derive(Debug, Clone)]
struct Scenario {
    name: &'static str,
    call: Call,
    expect: Kind,
}

/// One printed line and whether its scenario went as expected.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Line {
    as_expected: bool,
    text: String,
}

// ---- scenarios (data) -------------------------------------------------------

fn echo(message: &str, repeat: Option<u32>, style: Option<echo_alpha::EchoStyle>) -> Call {
    Call::Echo(echo_alpha::EchoRequest {
        message: message.to_owned(),
        repeat,
        style,
    })
}

fn transform(text: &str, steps: Vec<echo_beta::Transform>) -> Call {
    Call::Transform(echo_beta::TransformRequest {
        text: text.to_owned(),
        steps,
    })
}

fn replace(from: &str, to: &str) -> echo_beta::Transform {
    echo_beta::Transform::Replace(echo_beta::Replace {
        from: from.to_owned(),
        to: to.to_owned(),
    })
}

const fn reverse() -> echo_beta::Transform {
    echo_beta::Transform::Reverse(echo_beta::Reverse {})
}

fn pipeline() -> Vec<echo_beta::Transform> {
    use echo_beta::{Case, CaseStyle, Transform, Truncate};
    vec![
        replace("platform", "i6 world"),
        Transform::Case(Case {
            style: CaseStyle::Upper,
        }),
        reverse(),
        Transform::Truncate(Truncate { max_chars: 5 }),
    ]
}

fn invalid(field: &str) -> Kind {
    Kind::ValidationError(field.to_owned())
}

/// The scenarios: name, expected outcome, call.
#[rustfmt::skip]
fn scenarios() -> [Scenario; 12] {
    use echo_alpha::EchoStyle::{Plain, Shout, Whisper};
    [
        ("plain echo",          Kind::Success,         echo("hello ", Some(3), None)),
        ("style plain",         Kind::Success,         echo("Hello i6", None, Some(Plain))),
        ("style shout",         Kind::Success,         echo("Hello i6", None, Some(Shout))),
        ("style whisper",       Kind::Success,         echo("Hello i6", None, Some(Whisper))),
        ("transform",           Kind::Success,         transform("hello platform", pipeline())),
        ("forbidden word",      Kind::ForbiddenWord,   echo("top secret plans", None, None)),
        ("quota exceeded",      Kind::QuotaExceeded,   echo("trigger:quota", None, None)),
        ("repeat out of range", invalid("repeat"),     echo("hello", Some(0), None)),
        ("output too large",    invalid("repeat"),     echo(&"x".repeat(1001), Some(100), None)),
        ("too many steps",      invalid("steps"),      transform("abc", vec![reverse(); 17])),
        ("empty pattern",       invalid("steps[0].replace.from"), transform("abc", vec![replace("", "x")])),
        ("result too large",    Kind::ResultTooLarge,  transform(&"a".repeat(200), vec![replace("a", &"b".repeat(64))])),
    ]
    .map(|(name, expect, call)| Scenario { name, call, expect })
}

// ---- pure core --------------------------------------------------------------

const fn outcome(kind: Kind, detail: String) -> Outcome {
    Outcome { kind, detail }
}

fn describe_echo(reply: &echo_alpha::EchoResponse) -> String {
    format!(
        "{:?} ({:?}, served by {})",
        reply.message, reply.style, reply.served_by
    )
}

fn describe_transform(reply: &echo_beta::TransformResponse) -> String {
    let steps = reply
        .applied
        .iter()
        .map(|step| format!("{} {:?} -> {:?}", step.step_index, step.kind, step.output))
        .collect::<Vec<_>>()
        .join(", ");
    let stats = reply
        .stats
        .iter()
        .map(|(name, value)| format!("{name}={value}"))
        .collect::<Vec<_>>()
        .join(" ");
    format!(
        "{:?}\n      applied: {steps}\n      stats: {stats}",
        reply.result
    )
}

/// The error and its innermost cause (e.g. "connection refused").
fn error_chain(error: &(dyn std::error::Error + 'static)) -> String {
    std::iter::successors(error.source(), |e| e.source())
        .last()
        .map_or_else(|| error.to_string(), |root| format!("{error}: {root}"))
}

fn echo_outcome(
    result: &Result<echo_alpha::EchoResponse, Error<echo_alpha::EchoError>>,
) -> Outcome {
    use echo_alpha::EchoError;
    match result {
        Ok(reply) => outcome(Kind::Success, describe_echo(reply)),
        Err(Error::Operation(EchoError::ForbiddenWord(e))) => {
            outcome(Kind::ForbiddenWord, format!("word {:?}", e.word))
        }
        Err(Error::Operation(EchoError::QuotaExceeded(e))) => outcome(
            Kind::QuotaExceeded,
            format!(
                "retryable={}, retry after {} ms",
                echo_alpha::QuotaExceeded::RETRYABLE,
                e.retry_after_ms
            ),
        ),
        Err(Error::Operation(EchoError::ValidationError(e))) => {
            outcome(Kind::ValidationError(e.field.clone()), e.reason.clone())
        }
        Err(Error::Operation(EchoError::Unknown(e))) => outcome(
            Kind::UnknownApiError,
            format!("{} {}: {}", e.status, e.code, e.message),
        ),
        Err(Error::Operation(other)) => outcome(Kind::OtherApiError, other.to_string()),
        Err(other) => outcome(Kind::NoAnswer, error_chain(other)),
    }
}

fn transform_outcome(
    result: &Result<echo_beta::TransformResponse, Error<echo_beta::TransformError>>,
) -> Outcome {
    use echo_beta::TransformError;
    match result {
        Ok(reply) => outcome(Kind::Success, describe_transform(reply)),
        Err(Error::Operation(TransformError::ValidationError(e))) => {
            outcome(Kind::ValidationError(e.field.clone()), e.reason.clone())
        }
        Err(Error::Operation(TransformError::ResultTooLarge(e))) => outcome(
            Kind::ResultTooLarge,
            format!("step {}: over {} characters", e.step_index, e.max_chars),
        ),
        Err(Error::Operation(TransformError::Unknown(e))) => outcome(
            Kind::UnknownApiError,
            format!("{} {}: {}", e.status, e.code, e.message),
        ),
        Err(Error::Operation(other)) => outcome(Kind::OtherApiError, other.to_string()),
        Err(other) => outcome(Kind::NoAnswer, error_chain(other)),
    }
}

fn report(scenario: &Scenario, outcome: &Outcome) -> Line {
    let as_expected = scenario.expect == outcome.kind;
    let verdict = if as_expected { "ok  " } else { "FAIL" };
    let expected = if as_expected {
        String::new()
    } else {
        format!(" (expected {:?})", scenario.expect)
    };
    Line {
        as_expected,
        text: format!(
            "{verdict} {:<20} {:?}{expected}: {}",
            scenario.name, outcome.kind, outcome.detail
        ),
    }
}

fn summary(lines: &[Line], base_url: &str) -> Line {
    let passed = lines.iter().filter(|line| line.as_expected).count();
    Line {
        as_expected: passed == lines.len(),
        text: format!(
            "{passed}/{} scenarios as expected against {base_url}",
            lines.len()
        ),
    }
}

fn choose_base_url(arg: Option<String>, env: Option<String>) -> String {
    let given = |value: Option<String>| value.filter(|url| !url.is_empty());
    given(arg)
        .or_else(|| given(env))
        .unwrap_or_else(|| DEFAULT_BASE_URL.to_owned())
}

// ---- effects ----------------------------------------------------------------

async fn execute(client: &I6Client, call: &Call) -> Outcome {
    match call {
        Call::Echo(request) => echo_outcome(&client.echo_alpha().echo(request).await),
        Call::Transform(request) => transform_outcome(&client.echo_beta().transform(request).await),
    }
}

async fn run(client: &I6Client) -> Line {
    let scenarios = scenarios();
    let outcomes = join_all(scenarios.iter().map(|s| execute(client, &s.call))).await;
    let lines: Vec<Line> = scenarios
        .iter()
        .zip(&outcomes)
        .map(|(scenario, outcome)| report(scenario, outcome))
        .collect();
    for line in &lines {
        println!("{}", line.text);
    }
    summary(&lines, client.base_url())
}

#[tokio::main]
async fn main() -> ExitCode {
    let base_url = choose_base_url(env::args().nth(1), env::var("I6_BASE_URL").ok());
    let result = match I6Client::new(&base_url) {
        Ok(client) => run(&client).await,
        Err(error) => Line {
            as_expected: false,
            text: format!("error: {error}"),
        },
    };
    println!("{}", result.text);
    if result.as_expected {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
