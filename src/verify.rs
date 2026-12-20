//! Semantic checks of the API responses.

use i6_api_sdk_client::apis::{echo_alpha, echo_beta};

/// Checks an `info` response: the API name and a well-formed instance id.
pub(crate) fn info(
    expected_name: &str,
    name: &str,
    version: &str,
    instance: &str,
) -> Result<(), String> {
    if name != expected_name {
        return Err(format!("{expected_name} info: name is {name:?}"));
    }
    if version.is_empty() {
        return Err(format!("{expected_name} info: empty version"));
    }
    instance_id(expected_name, instance)
}

/// Checks an `echo` response against its request.
pub(crate) fn echo(
    request: &echo_alpha::EchoRequest,
    response: &echo_alpha::EchoResponse,
) -> Result<(), String> {
    let times = request.repeat.unwrap_or(1);
    let count = usize::try_from(times).map_err(|err| format!("echo: repeat {times}: {err}"))?;
    let expected = request.message.repeat(count);
    if response.message != expected {
        return Err(format!(
            "echo: message is {:?}, expected {expected:?}",
            response.message
        ));
    }
    if response.repeated != times {
        return Err(format!(
            "echo: repeated is {}, expected {times}",
            response.repeated
        ));
    }
    served_by("echo-alpha", &response.served_by)?;
    instance_id("echo-alpha", &response.instance)
}

/// Checks a `reverse` response against its request.
pub(crate) fn reverse(
    request: &echo_beta::ReverseRequest,
    response: &echo_beta::ReverseResponse,
) -> Result<(), String> {
    let reversed: String = request.text.chars().rev().collect();
    let expected = if request.uppercase == Some(true) {
        reversed.to_uppercase()
    } else {
        reversed
    };
    if response.reversed != expected {
        return Err(format!(
            "reverse: reversed is {:?}, expected {expected:?}",
            response.reversed
        ));
    }
    if response.tags != request.tags {
        return Err(format!(
            "reverse: tags are {:?}, expected {:?}",
            response.tags, request.tags
        ));
    }
    let chars = u64::try_from(request.text.chars().count())
        .map_err(|err| format!("reverse: char count: {err}"))?;
    if response.char_count != chars {
        return Err(format!(
            "reverse: char_count is {}, expected {chars}",
            response.char_count
        ));
    }
    served_by("echo-beta", &response.served_by)?;
    instance_id("echo-beta", &response.instance)
}

fn served_by(expected: &str, actual: &str) -> Result<(), String> {
    if actual == expected {
        Ok(())
    } else {
        Err(format!("served_by is {actual:?}, expected {expected:?}"))
    }
}

/// Instance ids are 32 lowercase hex characters.
fn instance_id(api: &str, instance: &str) -> Result<(), String> {
    let valid = instance.len() == 32
        && instance
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
    if valid {
        Ok(())
    } else {
        Err(format!("{api}: malformed instance id {instance:?}"))
    }
}

#[cfg(test)]
mod tests {
    use super::{echo, info, reverse};
    use i6_api_sdk_client::apis::{echo_alpha, echo_beta};

    const ID: &str = "0123456789abcdef0123456789abcdef";

    fn echo_pair(
        repeat: Option<u32>,
        message: &str,
    ) -> (echo_alpha::EchoRequest, echo_alpha::EchoResponse) {
        let request = echo_alpha::EchoRequest {
            message: "ab".to_owned(),
            repeat,
        };
        let response = echo_alpha::EchoResponse {
            message: message.to_owned(),
            repeated: repeat.unwrap_or(1),
            served_by: "echo-alpha".to_owned(),
            instance: ID.to_owned(),
        };
        (request, response)
    }

    fn reverse_pair(
        uppercase: Option<bool>,
        reversed: &str,
    ) -> (echo_beta::ReverseRequest, echo_beta::ReverseResponse) {
        let request = echo_beta::ReverseRequest {
            text: "héllo".to_owned(),
            tags: vec!["x".to_owned(), "y".to_owned()],
            uppercase,
        };
        let response = echo_beta::ReverseResponse {
            reversed: reversed.to_owned(),
            tags: request.tags.clone(),
            char_count: 5,
            served_by: "echo-beta".to_owned(),
            instance: ID.to_owned(),
        };
        (request, response)
    }

    #[test]
    fn info_checks() {
        assert!(info("echo-alpha", "echo-alpha", "0.1.0", ID).is_ok());
        assert!(info("echo-alpha", "echo-beta", "0.1.0", ID).is_err());
        assert!(info("echo-alpha", "echo-alpha", "", ID).is_err());
        assert!(info("echo-alpha", "echo-alpha", "0.1.0", "ABC").is_err());
        assert!(info("echo-alpha", "echo-alpha", "0.1.0", &ID.to_uppercase()).is_err());
    }

    #[test]
    fn echo_checks() {
        let (req, resp) = echo_pair(Some(3), "ababab");
        assert_eq!(echo(&req, &resp), Ok(()));
        let (req, resp) = echo_pair(None, "ab");
        assert_eq!(echo(&req, &resp), Ok(()));
        let (req, resp) = echo_pair(Some(3), "ab");
        assert!(echo(&req, &resp).is_err(), "wrong repetition");
        let (req, mut resp) = echo_pair(Some(2), "abab");
        resp.served_by = "echo-beta".to_owned();
        assert!(echo(&req, &resp).is_err(), "wrong served_by");
    }

    #[test]
    fn reverse_checks() {
        let (req, resp) = reverse_pair(Some(true), "OLLÉH");
        assert_eq!(reverse(&req, &resp), Ok(()));
        let (req, resp) = reverse_pair(None, "olléh");
        assert_eq!(reverse(&req, &resp), Ok(()));
        let (req, resp) = reverse_pair(Some(false), "OLLÉH");
        assert!(reverse(&req, &resp).is_err(), "must not be uppercased");
        let (req, mut resp) = reverse_pair(None, "olléh");
        resp.char_count = 6;
        assert!(
            reverse(&req, &resp).is_err(),
            "char_count counts chars, not bytes"
        );
        let (req, mut resp) = reverse_pair(None, "olléh");
        resp.tags.reverse();
        assert!(reverse(&req, &resp).is_err(), "tag order matters");
    }
}
