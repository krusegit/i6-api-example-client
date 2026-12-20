//! Command-line and environment handling.

/// Default proxy address when neither `--proxy` nor `I6_PROXY_URL` is set.
pub(crate) const DEFAULT_PROXY_URL: &str = "http://127.0.0.1:8080";

/// Environment variable naming the proxy URL.
pub(crate) const PROXY_ENV: &str = "I6_PROXY_URL";

/// Usage text printed for `--help`.
pub(crate) const USAGE: &str = "\
Usage: i6-api-example-client [--proxy <url>]

Calls the echo-alpha and echo-beta APIs through the i6 proxy and verifies
the responses.

Options:
  --proxy <url>  proxy base URL (env: I6_PROXY_URL, default: http://127.0.0.1:8080)
  -h, --help     print this help";

/// What the program should do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Command {
    /// Print usage and exit successfully.
    Help,
    /// Run the demo against the proxy at this URL.
    Run {
        /// Proxy base URL.
        proxy_url: String,
    },
}

/// Resolves the command from CLI arguments (without the program name) and the
/// value of `I6_PROXY_URL`. Precedence: `--proxy`, then the env var, then the
/// default. An empty env var counts as unset.
pub(crate) fn resolve<I>(args: I, env_proxy: Option<String>) -> Result<Command, String>
where
    I: IntoIterator<Item = String>,
{
    let mut proxy_arg = None;
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let value = match arg.as_str() {
            "-h" | "--help" => return Ok(Command::Help),
            "--proxy" => args
                .next()
                .ok_or_else(|| "--proxy requires a value".to_owned())?,
            other => match other.strip_prefix("--proxy=") {
                Some(value) => value.to_owned(),
                None => return Err(format!("unexpected argument {other:?} (see --help)")),
            },
        };
        if value.is_empty() {
            return Err("--proxy must not be empty".to_owned());
        }
        if proxy_arg.replace(value).is_some() {
            return Err("--proxy given more than once".to_owned());
        }
    }
    let proxy_url = proxy_arg
        .or_else(|| env_proxy.filter(|value| !value.is_empty()))
        .unwrap_or_else(|| DEFAULT_PROXY_URL.to_owned());
    Ok(Command::Run { proxy_url })
}

#[cfg(test)]
mod tests {
    use super::{Command, DEFAULT_PROXY_URL, resolve};

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    fn run(url: &str) -> Command {
        Command::Run {
            proxy_url: url.to_owned(),
        }
    }

    #[test]
    fn defaults_without_args_or_env() {
        assert_eq!(resolve(args(&[]), None), Ok(run(DEFAULT_PROXY_URL)));
        assert_eq!(
            resolve(args(&[]), Some(String::new())),
            Ok(run(DEFAULT_PROXY_URL))
        );
    }

    #[test]
    fn env_overrides_default() {
        let env = Some("http://10.0.0.1:9000".to_owned());
        assert_eq!(resolve(args(&[]), env), Ok(run("http://10.0.0.1:9000")));
    }

    #[test]
    fn flag_overrides_env() {
        let env = Some("http://env:1".to_owned());
        assert_eq!(
            resolve(args(&["--proxy", "http://flag:2"]), env.clone()),
            Ok(run("http://flag:2"))
        );
        assert_eq!(
            resolve(args(&["--proxy=http://flag:3"]), env),
            Ok(run("http://flag:3"))
        );
    }

    #[test]
    fn help_wins() {
        assert_eq!(
            resolve(args(&["--proxy", "x", "-h"]), None),
            Ok(Command::Help)
        );
        assert_eq!(resolve(args(&["--help"]), None), Ok(Command::Help));
    }

    #[test]
    fn rejects_bad_args() {
        for bad in [
            &["--proxy"][..],
            &["--proxy="][..],
            &["--proxy", "a", "--proxy", "b"][..],
            &["--verbose"][..],
            &["http://positional"][..],
        ] {
            assert!(
                resolve(args(bad), None).is_err(),
                "{bad:?} must be rejected"
            );
        }
    }
}
