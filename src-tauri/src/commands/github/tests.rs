use std::io::{Read, Write};
use std::net::TcpListener;

use super::*;
use crate::error::AppError;

#[test]
fn trims_configured_tokens() {
    assert_eq!(
        sanitized_token(Some("  secret-token  ")),
        Some("secret-token".to_string())
    );
}

#[test]
fn empty_or_missing_tokens_become_none() {
    assert_eq!(sanitized_token(Some("   \t\n  ")), None);
    assert_eq!(sanitized_token(None), None);
}

/// Answers one request per entry of `answers`; what was asked comes back.
fn server(answers: &'static [&'static str]) -> (String, std::thread::JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    let served = std::thread::spawn(move || {
        let answer = |answer: &&str| {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = vec![0; 4096];
            let read = stream.read(&mut request).unwrap();
            let head = "content-length: 2\r\nconnection: close";
            write!(stream, "HTTP/1.1 {answer}\r\n{head}\r\n\r\n[]").unwrap();
            String::from_utf8_lossy(&request[..read]).to_lowercase()
        };
        answers.iter().map(answer).collect()
    });
    (url, served)
}

#[test]
fn an_expired_token_doesnt_stand_in_the_way() {
    let (url, served) = server(&["401 Unauthorized", "200 OK"]);
    let answer: Result<Vec<GitHubRelease>, AppError> =
        tauri::async_runtime::block_on(api_json(&url, Some("old")));
    assert!(answer.unwrap().is_empty());
    let asked = served.join().unwrap();
    assert!(asked[0].contains("authorization: bearer old"));
    assert!(!asked[1].contains("authorization"));
}

#[test]
fn tells_a_used_up_rate_limit_from_other_refusals() {
    let error = |status, used_up| api_error(StatusCode::from_u16(status).unwrap(), used_up);
    assert!(matches!(error(403, true), AppError::GitHubRateLimited));
    assert!(matches!(error(429, false), AppError::GitHubRateLimited));
    assert!(matches!(error(403, false), AppError::GitHubApiError { .. }));
    assert!(matches!(error(404, false), AppError::GitHubApiError { .. }));
}
