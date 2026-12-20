# i6-api-example-client

A small tokio application that uses
[`i6-api-sdk-client`](https://github.com/krusegit/i6-api-sdk-client) to call
the platform's two proof-of-concept APIs through the i6 proxy:

1. `echo-alpha` `info` and `echo` (message repeated 3 times)
2. `echo-beta` `info` and `reverse` (with tags and `uppercase: true`)

It checks every response: names, `served_by`, 32-hex instance ids, the
repeated or reversed text, tags and character counts. Each response is printed
as pretty JSON. The process exits with status `1` and an `error: ...` line on
the first failure.

## 1. Run the platform

The proxy and the APIs live in the platform repository `i6-api`. Its README is
the authoritative guide. In short, from a checkout of that repository, start the
proxy and both APIs in the same working directory. The APIs register
themselves through the local registry directory `./.i6/registry`.

```sh
cargo run --release -p i6-api-proxy            # listens on 127.0.0.1:8080
cargo run --release -p echo-alpha              # in a second terminal
cargo run --release -p echo-beta               # in a third terminal
```

The platform speaks cleartext HTTP/2 with prior knowledge only. You can check it with
`curl --http2-prior-knowledge http://127.0.0.1:8080/.i6/apis`.

## 2. Run this client

```sh
cargo run                                      # uses http://127.0.0.1:8080
cargo run -- --proxy http://127.0.0.1:9090     # explicit proxy URL
I6_PROXY_URL=http://10.0.0.5:8080 cargo run    # via the environment
```

The proxy URL is taken from `--proxy`, then from `I6_PROXY_URL`, then from the
default `http://127.0.0.1:8080`. It must be a plain `http://` URL.

## Building against a local SDK checkout

The SDK is a git dependency (`branch = "dev"`). To try changes from a sibling
checkout at `../i6-api-sdk-client`, override it without editing any file:

```sh
cargo build --config 'patch."https://github.com/krusegit/i6-api-sdk-client".i6-api-sdk-client.path="../i6-api-sdk-client"'
```

You can also uncomment the `[patch."https://github.com/krusegit/i6-api-sdk-client"]`
section at the bottom of `Cargo.toml` while you work. Both ways, cargo still
resolves the original git source first, so the `dev` branch must exist on the
remote. Do not commit a `Cargo.lock` produced with the patch active.

## Development

Stable Rust, edition 2024, `#![forbid(unsafe_code)]`, strict lints in `Cargo.toml`.

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## License

MIT, see [LICENSE](LICENSE).
