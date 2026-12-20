# i6-api-example-client

Two small programs that call the i6 platform's `echo-alpha` and `echo-beta`
APIs through [`i6-api-sdk-client`](https://github.com/krusegit/i6-api-sdk-client).
They do the same calls in two styles. Each crate is just a `Cargo.toml` and a
`src/main.rs`: what you get when you copy `main.rs` into a new project and add
the SDK.

| Crate | Style |
|---|---|
| [`idiomatic/`](idiomatic/src/main.rs) | Everyday Rust: `#[tokio::main]`, `?` with `Box<dyn Error>`, `println!`, one `match` per call. Default lints. |
| [`functional/`](functional/src/main.rs) | A table of scenarios (call + expected outcome) mapped through pure functions to report lines; effects only in `main`. Clippy `pedantic` + `nursery`, `unwrap_used`, `expect_used`, `panic` and `indexing_slicing` denied in its `Cargo.toml`. Twelve scenarios, run concurrently; exits `1` if any outcome differs from the expected one (for a `ValidationError`, also its `field`). |

Both show:

- a plain `echo` (`repeat: Some(3)`);
- the `style` enum (`EchoStyle::Plain`, `Shout`, `Whisper`);
- `echo-beta` `transform` with a list of union steps (`Replace`, `Case`,
  `Reverse`, `Truncate`), printing the result, the applied steps and the
  `stats` map;
- typed errors on `echo`: `ForbiddenWord` (422, `e.word`), `QuotaExceeded`
  (429, retryable, `e.retry_after()`), and `ValidationError` (400, `e.field`,
  `e.reason`) for `repeat: 0` and for an output over 100 000 characters (both
  `field` `repeat`);
- typed errors on `transform`: `ValidationError` for 17 steps (`steps`) and an
  empty `replace.from` (`steps[0].replace.from`), and `ResultTooLarge` (422,
  `e.step_index`, `e.max_chars`);
- the `Unknown` arm for error types newer than the SDK.

The platform allows at most one error type per HTTP status on an operation,
and 400 belongs to its `ValidationError`, so an invalid value (out of range,
too long, too large an output) is a `ValidationError` naming the field rather
than an error type of its own.

[`COMPARISON.md`](COMPARISON.md) sets these programs side by side with clients
generated from the platform's OpenAPI documents and Smithy model (Rust,
TypeScript, Python, .NET): the same scenarios, a scorecard and a
recommendation per language.

## Run

Start the platform from a checkout of the platform repository (`i6-api`; its
README has the details). The proxy serves TLS, h2c and cleartext HTTP/1.1 on
one port:

```sh
cargo xtask dev-cert                           # .i6/tls/{ca.pem,cert.pem,key.pem}
cargo run --release -p echo-alpha &
cargo run --release -p echo-beta &
cargo run --release -p i6-api-proxy -- --listen 127.0.0.1:8443 \
    --tls-cert .i6/tls/cert.pem --tls-key .i6/tls/key.pem
```

Then, in this repository:

```sh
cargo run -p i6-example-idiomatic                            # https://localhost:8443
cargo run -p i6-example-functional -- https://localhost:8443
I6_BASE_URL=http://localhost:8443 cargo run -p i6-example-functional
```

The base URL is the first argument, else `I6_BASE_URL`, else
`https://localhost:8443`. `https://` uses TLS (HTTP/2 or HTTP/1.1 by ALPN),
`http://` uses cleartext HTTP/1.1.

The SDK verifies certificates against the operating system's trust store, so
the development CA must be trusted. Either trust `.i6/tls/ca.pem` once (Debian:
copy it to `/usr/local/share/ca-certificates/i6-dev-ca.crt` and run
`sudo update-ca-certificates`), or, on Linux, point a single run at it:

```sh
SSL_CERT_FILE=../i6-api/.i6/tls/ca.pem cargo run -p i6-example-functional
```

Or use `http://localhost:8443`, which needs no certificate. If the platform
is not reachable, both programs exit with status `1`.

## Typed errors side by side

Every operation returns `Result<T, Error<E>>`, where `E` is that operation's
error enum. `Error::Operation` carries the typed error; other `Error` variants
are transport, decoding or unexpected-status failures.

`idiomatic/` prints from the `match`:

```rust
match client.echo_alpha().echo(&request).await {
    Ok(reply) => println!("echo succeeded: {}", reply.message),
    Err(Error::Operation(echo_alpha::EchoError::ForbiddenWord(e))) => {
        println!("ForbiddenWord: the word {:?} is not allowed", e.word);
    }
    Err(Error::Operation(echo_alpha::EchoError::QuotaExceeded(e))) => { /* … e.retry_after() */ }
    Err(Error::Operation(echo_alpha::EchoError::ValidationError(e))) => {
        println!("ValidationError: field {:?}: {}", e.field, e.reason);
    }
    Err(Error::Operation(echo_alpha::EchoError::Unknown(e))) => { /* … e.status, e.code, e.message */ }
    Err(Error::Operation(other)) => println!("other API error: {other}"),
    Err(other) => return Err(other.into()),
}
```

`functional/` maps the same match to a value; `Kind::ValidationError` carries
the field, so each scenario states which field it expects:

```rust
fn echo_outcome(
    result: &Result<echo_alpha::EchoResponse, Error<echo_alpha::EchoError>>,
) -> Outcome {
    use echo_alpha::EchoError;
    match result {
        Ok(reply) => outcome(Kind::Success, describe_echo(reply)),
        Err(Error::Operation(EchoError::ForbiddenWord(e))) => {
            outcome(Kind::ForbiddenWord, format!("word {:?}", e.word))
        }
        // … QuotaExceeded
        Err(Error::Operation(EchoError::ValidationError(e))) => {
            outcome(Kind::ValidationError(e.field.clone()), e.reason.clone())
        }
        // … Unknown
        Err(Error::Operation(other)) => outcome(Kind::OtherApiError, other.to_string()),
        Err(other) => outcome(Kind::NoAnswer, error_chain(other)),
    }
}
```

The error enums are `#[non_exhaustive]`, so both need a catch-all arm.

## SDK version

Both crates pin the SDK by git `rev`. To try a local SDK checkout at
`../i6-api-sdk-client` without editing any file:

```sh
cargo run -p i6-example-functional --config 'patch."https://github.com/krusegit/i6-api-sdk-client".i6-api-sdk-client.path="../i6-api-sdk-client"'
```

## License

See [LICENSE](LICENSE).
