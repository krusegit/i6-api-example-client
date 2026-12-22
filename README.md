# i6-api-example-client

Two small programs that call the i6 platform's `echo-alpha` and `echo-beta`
APIs through [`i6-api-sdk-client`](https://github.com/krusegit/i6-api-sdk-client).
Start with [`idiomatic/src/main.rs`](idiomatic/src/main.rs): copy it into a new
project, add the SDK and `tokio`, and you have a working client.

| Crate | What it is |
|---|---|
| [`idiomatic/`](idiomatic/src/main.rs) | The example: four calls in plain Rust with `?`, and a `match` on the typed errors of the last one. |
| [`functional/`](functional/src/main.rs) | The same four calls in a functional style: small functions from request to text, run concurrently with `tokio::try_join!`. Strict clippy lints in its `Cargo.toml`. |

Both repeat a message, shout one (`EchoStyle::Shout`), run a text through a list
of `echo-beta` `transform` steps, and send a message with a forbidden word, which
the API rejects with a typed error.

The platform allows at most one error type per HTTP status on an operation,
and 400 belongs to its `ValidationError`, so an invalid value (out of range,
too long, too large an output) is a `ValidationError` naming the field rather
than an error type of its own.

[`COMPARISON.md`](COMPARISON.md) sets these programs side by side with clients
generated from the platform's OpenAPI documents and Smithy model (Rust,
TypeScript, Python, .NET): the same calls, a scorecard and a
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
cargo run -p i6-example-idiomatic
cargo run -p i6-example-functional
I6_BASE_URL=http://localhost:8443 cargo run -p i6-example-idiomatic
```

The base URL is `I6_BASE_URL`, or `https://localhost:8443` if that is unset or
empty. `https://` uses TLS (HTTP/2 or HTTP/1.1 by ALPN), `http://` uses cleartext
HTTP/1.1.

Both print:

```text
hello hello hello 
HELLO I6
DLROW
"secret" is not allowed
```

The SDK verifies certificates against the operating system's trust store, so
the development CA must be trusted. Either trust `.i6/tls/ca.pem` once (Debian:
copy it to `/usr/local/share/ca-certificates/i6-dev-ca.crt` and run
`sudo update-ca-certificates`), or, on Linux, point a single run at it:

```sh
SSL_CERT_FILE=../i6-api/.i6/tls/ca.pem cargo run -p i6-example-idiomatic
```

Or use `http://localhost:8443`, which needs no certificate. If the platform
is not reachable, both programs exit with status `1`.

## Typed errors

Every operation returns `Result<T, Error<E>>`, where `E` is that operation's
error enum. `Error::Operation` carries the typed error; other `Error` variants
are transport, decoding or unexpected-status failures. The error enums are
`#[non_exhaustive]`, so a `match` needs a catch-all arm:

```rust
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
```

## SDK version

Both crates pin the SDK by git `rev`. To try a local SDK checkout at
`../i6-api-sdk-client` without editing any file:

```sh
cargo run -p i6-example-idiomatic --config 'patch."https://github.com/krusegit/i6-api-sdk-client".i6-api-sdk-client.path="../i6-api-sdk-client"'
```

## License

See [LICENSE](LICENSE).
