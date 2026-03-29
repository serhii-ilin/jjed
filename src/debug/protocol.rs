use serde::{Deserialize, Serialize};
use serde_json::Value;

/// DAP (Debug Adapter Protocol) message types

#[derive(Debug, Serialize, Deserialize)]
pub struct DapMessage {
    pub seq: i64,
    #[serde(rename = "type")]
    pub msg_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arguments: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub success: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request_seq: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub event: Option<String>,
}

impl DapMessage {
    pub fn request(seq: i64, command: &str, arguments: Option<Value>) -> Self {
        Self {
            seq,
            msg_type: "request".to_string(),
            command: Some(command.to_string()),
            arguments,
            body: None,
            success: None,
            request_seq: None,
            event: None,
        }
    }
}

/// Encode a DAP message to Content-Length header + JSON body
pub fn encode(msg: &DapMessage) -> String {
    let json = serde_json::to_string(msg).unwrap_or_default();
    format!("Content-Length: {}\r\n\r\n{}", json.len(), json)
}

/// Try to decode a DAP message from raw bytes.
/// Returns (message, bytes_consumed) or None if incomplete.
pub fn decode(data: &[u8]) -> Option<(DapMessage, usize)> {
    let text = std::str::from_utf8(data).ok()?;
    let header_end = text.find("\r\n\r\n")?;
    let header = &text[..header_end];
    let content_length: usize = header
        .lines()
        .find_map(|line| {
            line.strip_prefix("Content-Length: ")
                .and_then(|v| v.trim().parse().ok())
        })?;

    let body_start = header_end + 4;
    if data.len() < body_start + content_length {
        return None; // incomplete
    }

    let body = &text[body_start..body_start + content_length];
    let msg: DapMessage = serde_json::from_str(body).ok()?;
    Some((msg, body_start + content_length))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_request_creation() {
        let msg = DapMessage::request(1, "initialize", None);
        assert_eq!(msg.seq, 1);
        assert_eq!(msg.msg_type, "request");
        assert_eq!(msg.command.as_deref(), Some("initialize"));
        assert!(msg.arguments.is_none());
        assert!(msg.body.is_none());
        assert!(msg.success.is_none());
        assert!(msg.request_seq.is_none());
        assert!(msg.event.is_none());
    }

    #[test]
    fn test_request_with_arguments() {
        let args = serde_json::json!({"clientID": "jjed"});
        let msg = DapMessage::request(5, "launch", Some(args.clone()));
        assert_eq!(msg.seq, 5);
        assert_eq!(msg.arguments.unwrap(), args);
    }

    #[test]
    fn test_encode_decode_roundtrip() {
        let msg = DapMessage::request(42, "test", Some(serde_json::json!({"key": "value"})));
        let encoded = encode(&msg);

        // Check Content-Length header
        assert!(encoded.starts_with("Content-Length: "));
        assert!(encoded.contains("\r\n\r\n"));

        let (decoded, consumed) = decode(encoded.as_bytes()).unwrap();
        assert_eq!(decoded.seq, 42);
        assert_eq!(decoded.msg_type, "request");
        assert_eq!(decoded.command.as_deref(), Some("test"));
        assert_eq!(consumed, encoded.len());
    }

    #[test]
    fn test_decode_incomplete_header() {
        let data = b"Content-Length: 50\r\n";
        assert!(decode(data).is_none());
    }

    #[test]
    fn test_decode_incomplete_body() {
        let data = b"Content-Length: 100\r\n\r\n{\"seq\":1}";
        assert!(decode(data).is_none());
    }

    #[test]
    fn test_decode_invalid_json() {
        let bad = b"Content-Length: 5\r\n\r\nhello";
        assert!(decode(bad).is_none());
    }

    #[test]
    fn test_decode_multiple_messages() {
        let msg1 = DapMessage::request(1, "init", None);
        let msg2 = DapMessage::request(2, "launch", None);
        let mut data = encode(&msg1);
        data.push_str(&encode(&msg2));

        let (m1, consumed1) = decode(data.as_bytes()).unwrap();
        assert_eq!(m1.seq, 1);

        let (m2, _consumed2) = decode(&data.as_bytes()[consumed1..]).unwrap();
        assert_eq!(m2.seq, 2);
    }

    #[test]
    fn test_encode_content_length_matches() {
        let msg = DapMessage::request(1, "test", None);
        let encoded = encode(&msg);
        let header_end = encoded.find("\r\n\r\n").unwrap();
        let header = &encoded[..header_end];
        let cl: usize = header
            .strip_prefix("Content-Length: ")
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        let body = &encoded[header_end + 4..];
        assert_eq!(cl, body.len());
    }
}
