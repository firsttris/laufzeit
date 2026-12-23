use super::*;
use serde_json::json;
use std::io::{Read, Write};
use std::sync::mpsc::{channel, Receiver};

fn gta() -> Value {
    json!({
        "id": 52189,
        "name": "Grand Theft Auto VI",
        "url": "https://www.igdb.com/games/grand-theft-auto-vi",
        "summary": " Vice City, USA. ",
        "storyline": "Jason & Lucia.\n\nThey <b>run</b>.",
        "hypes": 900,
        "first_release_date": 1795046400,
        "release_dates": [{ "id": 1, "date": 1795046400, "human": "Nov 19, 2026" }],
        "alternative_names": [{ "id": 1, "name": "GTA 6" }],
        "genres": [{ "id": 5, "name": "Shooter" }, { "id": 31, "name": "Adventure" }],
        "game_modes": [
            { "id": 1, "slug": "single-player" },
            { "id": 5, "slug": "massively-multiplayer-online-mmo" },
        ],
        "involved_companies": [
            { "id": 1, "developer": true, "publisher": false, "company": { "name": "Rockstar North" } },
            { "id": 2, "developer": false, "publisher": true, "company": { "name": "Rockstar Games" } },
            { "id": 3, "developer": false, "publisher": false, "company": { "name": "A Porter" } },
        ],
        "artworks": [{ "id": 1, "image_id": "ar1" }],
        "screenshots": [
            { "id": 1, "image_id": "sc1" },
            { "id": 2, "image_id": "sc1" },
            { "id": 3, "image_id": "../../evil" },
        ],
        "videos": [
            { "id": 1, "name": "Trailer 1", "video_id": "QdBZY2fkU-0" },
            { "id": 2, "name": "Bad", "video_id": "x&y" },
            { "id": 3, "name": "Again", "video_id": "QdBZY2fkU-0" },
        ],
    })
}

#[test]
fn reads_a_games_description_and_pictures() {
    let info = parse_game(&gta()).unwrap();
    assert_eq!(info.source, "IGDB");
    assert_eq!(
        info.page_url.as_deref(),
        Some("https://www.igdb.com/games/grand-theft-auto-vi")
    );
    assert_eq!(info.summary, "Vice City, USA.");
    let about: Vec<&str> = info.about.iter().map(|block| block.text.as_str()).collect();
    assert_eq!(about, ["Jason & Lucia.", "They run."]);
    assert_eq!(info.developers, ["Rockstar North"]);
    assert_eq!(info.publishers, ["Rockstar Games"]);
    assert_eq!(info.genres, ["Shooter", "Adventure"]);
    assert_eq!(info.release_date.as_deref(), Some("2026-11-19"));
    assert_eq!(
        info.features.unwrap().modes,
        [PlayMode::Single, PlayMode::Multi]
    );
    let base = "https://images.igdb.com/igdb/image/upload";
    assert_eq!(
        info.heroes,
        [
            format!("{base}/t_1080p/ar1.jpg"),
            format!("{base}/t_1080p/sc1.jpg")
        ]
    );
    assert_eq!(
        info.screenshots,
        [Screenshot {
            thumb: format!("{base}/t_screenshot_med/sc1.jpg"),
            full: format!("{base}/t_1080p/sc1.jpg"),
        }]
    );
    assert_eq!(
        info.videos,
        [VideoLink {
            name: "Trailer 1".into(),
            thumb: "https://i.ytimg.com/vi/QdBZY2fkU-0/mqdefault.jpg".into(),
            url: "https://www.youtube.com/watch?v=QdBZY2fkU-0".into(),
        }]
    );
}

#[test]
fn a_release_date_is_no_more_exact_than_known() {
    let date = |human: &str| {
        release_date(&json!({
            "first_release_date": 1798675200,
            "release_dates": [{ "date": 1798675200, "human": human }],
        }))
    };
    assert_eq!(date("Q4 2026").as_deref(), Some("Q4 2026"));
    assert_eq!(date("2026").as_deref(), Some("2026"));
    assert_eq!(date("Dec 31, 2026").as_deref(), Some("2026-12-31"));
    assert_eq!(
        release_date(&json!({ "first_release_date": 0 })).as_deref(),
        Some("1970-01-01")
    );
    assert_eq!(release_date(&json!({})), None);
}

#[test]
fn a_page_elsewhere_is_not_linked() {
    let mut game = gta();
    game["url"] = "https://evil.example/".into();
    assert_eq!(parse_game(&game).unwrap().page_url, None);
}

#[test]
fn chooses_by_name_and_tells_steams_games_apart() {
    let steam = json!({
        "id": 1, "name": "Dispatch", "total_rating_count": 50,
        "websites": [{ "url": "https://store.steampowered.com/app/2592160" }],
    });
    let answer = json!([steam, { "id": 2, "name": "Dispatch" }, gta()]);
    let id = |name, on_steam| choose(&answer, name, on_steam).map(|game| game["id"].clone());
    assert_eq!(id("Dispatch", true), Some(1.into()));
    assert_eq!(id("Dispatch", false), Some(2.into()));
    assert_eq!(id("GTA VI", true), Some(52189.into()));
    assert_eq!(id("GTA", true), None);
    assert!(choose(&json!({ "message": "?" }), "GTA", true).is_none());
}

/// Answers one request after the other; the address, and what was asked.
fn serve(answers: Vec<(&'static str, &'static str)>) -> (String, Receiver<String>) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    let (tell, asked) = channel();
    std::thread::spawn(move || {
        for (status, body) in answers {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = Vec::new();
            let mut part = [0; 4096];
            // The head, and as much of a body as it says.
            loop {
                let read = stream.read(&mut part).unwrap();
                request.extend_from_slice(&part[..read]);
                let text = String::from_utf8_lossy(&request).to_lowercase();
                let Some((head, sent)) = text.split_once("\r\n\r\n") else {
                    continue;
                };
                let length = head
                    .lines()
                    .find_map(|line| line.strip_prefix("content-length: "))
                    .map_or(0, |length| length.parse().unwrap());
                if sent.len() >= length {
                    break;
                }
            }
            tell.send(String::from_utf8(request).unwrap()).unwrap();
            let length = body.len();
            let head = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n"
            );
            stream.write_all(head.as_bytes()).unwrap();
            stream.write_all(body.as_bytes()).unwrap();
        }
    });
    (url, asked)
}

/// One test, as they'd share the kept token.
#[test]
fn a_token_is_fetched_once_and_again_when_its_refused() {
    let key = Key {
        client_id: "my-id".into(),
        secret: "my-secret".into(),
    };
    let token = |name: &'static str| ("200 OK", name);
    let (token_url, tokens) = serve(vec![
        token(r#"{"access_token":"one","expires_in":5000}"#),
        token(r#"{"access_token":"two","expires_in":5000}"#),
        ("403 Forbidden", r#"{"message":"invalid client secret"}"#),
        ("400 Bad Request", r#"{"message":"invalid client"}"#),
        ("503 Service Unavailable", ""),
    ]);
    let (games_url, games) = serve(vec![
        ("200 OK", "[]"),
        ("200 OK", "[]"),
        ("401 Unauthorized", "{}"),
        ("200 OK", r#"[{"id":1}]"#),
    ]);
    let ask = |query: &str| {
        tauri::async_runtime::block_on(super::ask((&token_url, &games_url), &key, query))
    };

    assert_eq!(ask("fields name;"), Ok(json!([])));
    let asked = tokens.recv().unwrap();
    assert!(
        asked.ends_with("client_id=my-id&client_secret=my-secret&grant_type=client_credentials")
    );
    let asked = games.recv().unwrap().to_lowercase();
    assert!(asked.contains("client-id: my-id\r\n"));
    assert!(asked.contains("authorization: bearer one\r\n"));
    assert!(asked.ends_with("fields name;"));

    // The kept one is used, until it's refused.
    assert_eq!(ask("a"), Ok(json!([])));
    assert!(tokens.try_recv().is_err());
    assert_eq!(ask("b"), Ok(json!([{ "id": 1 }])));
    let last = games.iter().take(3).last().unwrap().to_lowercase();
    assert!(last.contains("authorization: bearer two\r\n"));

    let check = || tauri::async_runtime::block_on(new_token(&token_url, &key));
    assert_eq!(check(), Err(SourceError::KeyRefused));
    assert_eq!(check(), Err(SourceError::KeyRefused));
    assert_eq!(check(), Err(SourceError::Unreachable));
}
