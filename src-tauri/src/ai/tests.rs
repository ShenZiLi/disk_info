use super::*;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;

fn cfg(protocol: &str) -> Config {
    Config {
        vendor: "test".into(),
        protocol: protocol.into(),
        endpoint: "https://example.org/v1".into(),
        model: "demo".into(),
        include_speed: false,
    }
}

#[test]
fn reject_cleartext_remote_and_url_credentials() {
    let mut c = cfg("chat");
    for address in [
        "http://example.org",
        "https://user:secret@example.org/v1",
        "https://example.org/v1?apiKey=test",
        "file:///C:/secret",
        "http://localhost.test",
        "https://example.org#fragment",
    ] {
        c.endpoint = address.into();
        assert!(validate(&c).is_err(), "{address}");
    }
    for address in [
        "http://127.0.0.1:11434/api",
        "http://[::1]:5001",
        "https://example.org/v1/",
    ] {
        c.endpoint = address.into();
        assert!(validate(&c).is_ok());
    }
    assert!(check_key("first\r\nx-other:1").is_err());
}

#[test]
fn all_protocols_ignore_internal_reasoning() {
    let cases = [
        (
            "responses",
            json!({"output":[{"type":"reasoning"},{"content":[{"type":"output_text","text":"ok"}]}]}),
        ),
        (
            "anthropic",
            json!({"content":[{"type":"thinking","text":"hidden"},{"type":"text","text":"ok"}]}),
        ),
        (
            "gemini",
            json!({"candidates":[{"content":{"parts":[{"thought":true,"text":"hidden"},{"text":"ok"}]}}]}),
        ),
        ("chat", json!({"choices":[{"message":{"content":"ok"}}]})),
        (
            "ollama",
            json!({"message":{"thinking":"hidden","content":"ok"}}),
        ),
    ];
    for (protocol, v) in cases {
        assert_eq!(extract_text(protocol, &v).unwrap(), "ok");
        assert!(extract_text(protocol, &Value::Null).is_err());
    }
}

#[test]
fn parses_code_fences_but_rejects_missing_report_fields() {
    let v: Report = decode("~~~json\n{\"finding\":\"注意\",\"advice\":\"备份\"}\n~~~").unwrap();
    assert!(matches!(v.finding, Section::Legacy(ref s) if s == "注意"));
    assert!(decode::<Report>(r#"{"finding":"partial"}"#).is_err());
}

#[test]
fn structured_reports_keep_numbered_points_and_reject_empty_ones() {
    let text = r#"{"finding":[{"title":"整体健康","detail":"评分 99 分"}],"advice":[{"title":"备份","detail":"重要数据保持可用备份"}]}"#;
    let v: Report = decode(text).unwrap();
    let Section::Points(points) = &v.finding else {
        panic!("expected numbered points");
    };
    assert_eq!(points[0].title, "整体健康");
    assert_eq!(v.finding.text(), "整体健康 评分 99 分");
    assert!(check_report(&v).is_ok());
    let empty = Report {
        finding: Section::Points(vec![]),
        advice: Section::Legacy("备份".into()),
    };
    assert!(check_report(&empty).is_err());
    let blank = Report {
        finding: Section::Points(vec![Point {
            title: "标题".into(),
            detail: " ".into(),
        }]),
        advice: Section::Legacy("备份".into()),
    };
    assert!(check_report(&blank).is_err());
    let legacy = Report {
        finding: Section::Legacy("旧记录".into()),
        advice: Section::Legacy("建议".into()),
    };
    assert!(check_report(&legacy).is_ok());
    let saved = serde_json::to_string(&v).unwrap();
    assert!(saved.contains("\"finding\":[{\"title\""));
}

#[test]
fn local_model_discovery_only_sends_key_and_follows_gemini_pages() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut c = cfg("gemini");
    c.endpoint = format!("http://{}/v1beta", listener.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        for (page, body) in [
            (
                "",
                r#"{"models":[{"name":"models/gem","supportedGenerationMethods":["generateContent"]},{"name":"models/unused","supportedGenerationMethods":["embedContent"]}],"nextPageToken":"two"}"#,
            ),
            (
                "?pageToken=two",
                r#"{"models":[{"name":"models/gem"},{"name":"models/gem-2"}]}"#,
            ),
        ] {
            let (mut stream, _) = listener.accept().unwrap();
            let req = BufReader::new(&stream)
                .lines()
                .map(Result::unwrap)
                .take_while(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join("\n");
            assert!(req.starts_with(&format!("GET /v1beta/models{page} HTTP/1.1")));
            assert!(req
                .to_ascii_lowercase()
                .contains("x-goog-api-key: mock-key"));
            assert!(!req.contains("demo"));
            write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",body.len()).unwrap();
        }
    });
    let out = models(&c, Some("mock-key")).unwrap();
    server.join().unwrap();
    assert_eq!(out, ["gem", "gem-2"]);
}

#[test]
fn five_protocols_send_expected_request_to_local_mock() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/tenant", listener.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        for (path, auth, pointer, reply) in [
            (
                "responses",
                "authorization: bearer mock-key",
                "/input",
                json!({"output":[{"content":[{"type":"output_text","text":"ok"}]}]}),
            ),
            (
                "chat/completions",
                "authorization: bearer mock-key",
                "/messages/0/content",
                json!({"choices":[{"message":{"content":"ok"}}]}),
            ),
            (
                "messages",
                "x-api-key: mock-key",
                "/messages/0/content",
                json!({"content":[{"type":"text","text":"ok"}]}),
            ),
            (
                "models/demo:generateContent",
                "x-goog-api-key: mock-key",
                "/contents/0/parts/0/text",
                json!({"candidates":[{"content":{"parts":[{"text":"ok"}]}}]}),
            ),
            (
                "chat",
                "authorization: bearer mock-key",
                "/messages/0/content",
                json!({"message":{"content":"ok"}}),
            ),
        ] {
            let (mut stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(&stream);
            let mut header = String::new();
            while !header.ends_with("\r\n\r\n") {
                assert_ne!(reader.read_line(&mut header).unwrap(), 0);
            }
            assert!(header.starts_with(&format!("POST /tenant/{path} HTTP/1.1")));
            let lower = header.to_ascii_lowercase();
            assert!(lower.contains(auth));
            let len = lower
                .lines()
                .find_map(|line| line.strip_prefix("content-length: "))
                .unwrap()
                .parse::<usize>()
                .unwrap();
            let mut bytes = vec![0u8; len];
            reader.read_exact(&mut bytes).unwrap();
            let body: Value = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(body.pointer(pointer).unwrap(), "diagnostic");
            assert!(!body.to_string().contains("mock-key"));
            assert!(body["tools"].is_null());
            let result = reply.to_string();
            write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{result}",result.len()).unwrap();
        }
    });
    for protocol in ["responses", "chat", "anthropic", "gemini", "ollama"] {
        let mut c = cfg(protocol);
        c.endpoint = base.clone();
        let provider = Provider::new(&c, Some("mock-key")).unwrap();
        assert_eq!(provider.generate("diagnostic", false).unwrap(), "ok");
    }
    server.join().unwrap();
}
