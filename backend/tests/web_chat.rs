//! End-to-end test of the web chat channel (ADR 052 to 056) against a real Postgres
//! and a fake n8n. Skipped unless TEST_DATABASE_URL is set (see backend/README.md).

use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use axum::{
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode},
    routing::post,
    Json, Router,
};
use base64::Engine;
use orderflow::{auth, build_state, config::Config, crypto, dispatcher, routes};
use serde_json::{json, Value};
use uuid::Uuid;

type Seen = Arc<Mutex<Vec<Value>>>;

async fn serve(app: Router) -> String {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    format!("http://{addr}")
}

/// Fake n8n: echoes the text, except "silent..." which gets no reply.
async fn fake_n8n(secret: &'static str) -> (String, Seen) {
    let seen: Seen = Default::default();
    let app = Router::new()
        .route(
            "/hook",
            post(
                move |State(s): State<Seen>, h: HeaderMap, body: Bytes| async move {
                    let ts: i64 = h["x-orderflow-timestamp"]
                        .to_str()
                        .unwrap()
                        .parse()
                        .unwrap();
                    let sig = h["x-orderflow-signature"].to_str().unwrap();
                    if !crypto::verify(secret, ts, chrono::Utc::now().timestamp(), &body, sig, 300)
                    {
                        return (StatusCode::UNAUTHORIZED, Json(json!({})));
                    }
                    let v: Value = serde_json::from_slice(&body).unwrap();
                    let text = v["message"]["text"].as_str().unwrap_or("").to_string();
                    s.lock().unwrap().push(v);
                    if text.starts_with("silent") {
                        return (StatusCode::OK, Json(json!({})));
                    }
                    (
                        StatusCode::OK,
                        Json(json!({"reply": {"text": format!("echo: {text}")}})),
                    )
                },
            ),
        )
        .with_state(seen.clone());
    (serve(app).await, seen)
}

struct Api {
    c: reqwest::Client,
    base: String,
}

impl Api {
    fn req(
        &self,
        m: reqwest::Method,
        path: &str,
        origin: Option<&str>,
        token: Option<&str>,
    ) -> reqwest::RequestBuilder {
        let mut r = self.c.request(m, format!("{}{path}", self.base));
        if let Some(o) = origin {
            r = r.header("origin", o);
        }
        if let Some(t) = token {
            r = r.header("authorization", format!("Bearer {t}"));
        }
        r
    }
}

async fn wait_for_reply(api: &Api, key: &str, token: &str, origin: &str, after: i64) -> Value {
    for _ in 0..100 {
        let r: Value = api
            .req(
                reqwest::Method::GET,
                &format!("/web/v1/{key}/messages?after={after}"),
                Some(origin),
                Some(token),
            )
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        if r["messages"]
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m["direction"] == "out")
        {
            return r;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("no reply");
}

#[tokio::test]
async fn web_chat_end_to_end() {
    let Ok(db_url) = std::env::var("TEST_DATABASE_URL") else {
        eprintln!("TEST_DATABASE_URL not set; skipping web chat e2e");
        return;
    };
    let (n8n_url, seen) = fake_n8n("hmac-test-secret").await;
    let cfg = Config {
        database_url: db_url,
        bind_addr: String::new(),
        public_base_url: "https://api.example.test".into(),
        token_enc_key: base64::engine::general_purpose::STANDARD.encode([9u8; 32]),
        n8n_webhook_url: Some(format!("{n8n_url}/hook")),
        n8n_hmac_secret: "hmac-test-secret".into(),
        allowed_origins: vec!["https://app.example.test".into()],
        cookie_secure: false,
        telegram_api_base: "http://127.0.0.1:1".into(),
        auth_open: false,
        client_ip_header: "cf-connecting-ip".into(),
        intake: None,
    };
    let st = build_state(cfg).await.unwrap();
    sqlx::query("TRUNCATE accounts CASCADE")
        .execute(&st.db)
        .await
        .unwrap();
    let mut accounts = vec![];
    for email in ["a@example.test", "b@example.test"] {
        let id = Uuid::new_v4();
        sqlx::query("INSERT INTO accounts (id, email, password_hash) VALUES ($1,$2,$3)")
            .bind(id)
            .bind(email)
            .bind(auth::hash_password("password123").unwrap())
            .execute(&st.db)
            .await
            .unwrap();
        accounts.push(id);
    }
    tokio::spawn(dispatcher::run(st.clone()));
    let api = Api {
        c: reqwest::Client::new(),
        base: serve(routes::router(st.clone())).await,
    };
    let login = |email: &'static str| {
        let c = api.c.clone();
        let url = format!("{}/auth/login", api.base);
        async move {
            let r = c
                .post(url)
                .json(&json!({"email": email, "password": "password123"}))
                .send()
                .await
                .unwrap();
            r.headers()["set-cookie"]
                .to_str()
                .unwrap()
                .split(';')
                .next()
                .unwrap()
                .to_string()
        }
    };
    let (cookie_a, cookie_b) = (login("a@example.test").await, login("b@example.test").await);

    // --- seller setup: two shops, each with its own key and allowed site ---
    let mut shops = vec![];
    for (name, origin) in [
        ("Shop One", "https://one.example.test"),
        ("Shop Two", "https://two.example.test"),
    ] {
        let bot: Value = api
            .c
            .post(format!("{}/bots", api.base))
            .header("cookie", &cookie_a)
            .json(&json!({"name": name, "botType": "order_flow"}))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        let id = bot["id"].as_str().unwrap().to_string();
        let r = api
            .c
            .post(format!("{}/bots/{id}/web", api.base))
            .header("cookie", &cookie_a)
            .json(&json!({"allowedOrigins": [origin], "greeting": "Welcome!", "color": "#112233"}))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 200);
        let w: Value = r.json().await.unwrap();
        let key = w["publicKey"].as_str().unwrap().to_string();
        assert!(key.starts_with("wk_"));
        assert!(w["embedSnippet"].as_str().unwrap().contains(&key));
        shops.push((id, key, origin));
    }
    let (bot1, key1, o1) = (&shops[0].0, shops[0].1.clone(), shops[0].2);
    let (bot2, key2, o2) = (&shops[1].0, shops[1].1.clone(), shops[1].2);
    assert_ne!(key1, key2);

    // setup is account-scoped, validated, and not creatable twice
    let r = api
        .c
        .get(format!("{}/bots/{bot1}/web", api.base))
        .header("cookie", &cookie_b)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 404, "other account cannot read channel");
    let r = api
        .c
        .post(format!("{}/bots/{bot1}/web", api.base))
        .header("cookie", &cookie_a)
        .json(&json!({}))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 409);
    let r = api
        .c
        .patch(format!("{}/bots/{bot1}/web", api.base))
        .header("cookie", &cookie_a)
        .json(&json!({"allowedOrigins": ["https://one.example.test/path"]}))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 400, "origin with a path rejected");
    let r = api
        .c
        .patch(format!("{}/bots/{bot1}/web", api.base))
        .header("cookie", &cookie_a)
        .json(&json!({"allowedOrigins": ["*"]}))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 400, "wildcard rejected");

    // --- public config, origin allow-list, key isolation ---
    let cfg1: Value = api
        .req(
            reqwest::Method::GET,
            &format!("/web/v1/{key1}/config"),
            Some(o1),
            None,
        )
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(cfg1["title"], "Shop One");
    assert_eq!(cfg1["greeting"], "Welcome!");
    assert!(
        !cfg1.to_string().contains(bot1.as_str()),
        "config must not leak the internal bot id"
    );
    let r = api
        .req(
            reqwest::Method::GET,
            &format!("/web/v1/{key1}/config"),
            Some(o1),
            None,
        )
        .send()
        .await
        .unwrap();
    assert_eq!(r.headers()["access-control-allow-origin"], o1);
    let r = api
        .req(
            reqwest::Method::GET,
            &format!("/web/v1/{key1}/config"),
            Some("https://evil.test"),
            None,
        )
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 403);
    let r = api
        .req(
            reqwest::Method::GET,
            &format!("/web/v1/{key2}/config"),
            Some(o1),
            None,
        )
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 403, "shop one's site cannot use shop two's key");
    let r = api
        .req(
            reqwest::Method::GET,
            "/web/v1/wk_doesnotexist/config",
            Some(o1),
            None,
        )
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 404);
    let r = api
        .req(
            reqwest::Method::OPTIONS,
            &format!("/web/v1/{key1}/messages"),
            Some(o1),
            None,
        )
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 204);
    assert_eq!(r.headers()["access-control-allow-origin"], o1);
    let r = api
        .req(
            reqwest::Method::OPTIONS,
            &format!("/web/v1/{key1}/messages"),
            Some("https://evil.test"),
            None,
        )
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 403);

    // --- visitor conversation reaches n8n with the seller ids and the reply comes back ---
    let s1: Value = api
        .req(
            reqwest::Method::POST,
            &format!("/web/v1/{key1}/session"),
            Some(o1),
            None,
        )
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let (tok1, sid1) = (
        s1["token"].as_str().unwrap().to_string(),
        s1["sessionId"].as_str().unwrap().to_string(),
    );
    let r = api
        .req(
            reqwest::Method::POST,
            &format!("/web/v1/{key1}/messages"),
            Some(o1),
            None,
        )
        .json(&json!({"text": "hello"}))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 401, "no token, no message");
    let r = api
        .req(
            reqwest::Method::POST,
            &format!("/web/v1/{key1}/messages"),
            Some(o1),
            Some(&tok1),
        )
        .json(&json!({"text": "  hello  "}))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 202);
    let polled = wait_for_reply(&api, &key1, &tok1, o1, 0).await;
    let msgs = polled["messages"].as_array().unwrap();
    assert_eq!(msgs[0]["direction"], "in");
    assert_eq!(msgs[0]["text"], "hello");
    assert_eq!(msgs[1]["text"], "echo: hello");
    assert_eq!(polled["state"], "ok");
    {
        let seen = seen.lock().unwrap();
        let p = &seen[0];
        assert_eq!(p["channel"], "web");
        assert_eq!(p["bot_id"], bot1.as_str());
        assert_eq!(p["account_id"], accounts[0].to_string());
        assert_eq!(p["message"]["conversation_id"], sid1);
        assert_eq!(p["message"]["channel"], "web");
    }
    // history survives a reload (poll from the start again)
    let again: Value = api
        .req(
            reqwest::Method::GET,
            &format!("/web/v1/{key1}/messages?after=0"),
            Some(o1),
            Some(&tok1),
        )
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(again["messages"].as_array().unwrap().len(), 2);

    // --- no data crosses shops ---
    let r = api
        .req(
            reqwest::Method::GET,
            &format!("/web/v1/{key2}/messages?after=0"),
            Some(o2),
            Some(&tok1),
        )
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 401, "shop one's token is useless on shop two");
    let body = serde_json::to_vec(
        &json!({"bot_id": bot2, "channel": "web", "conversation_id": sid1, "text": "leak"}),
    )
    .unwrap();
    let ts = chrono::Utc::now().timestamp();
    let r = api
        .c
        .post(format!("{}/internal/send", api.base))
        .header("x-orderflow-timestamp", ts.to_string())
        .header(
            "x-orderflow-signature",
            crypto::sign("hmac-test-secret", ts, &body),
        )
        .body(body)
        .header("content-type", "application/json")
        .send()
        .await
        .unwrap();
    assert_eq!(
        r.status(),
        400,
        "n8n cannot write into another shop's conversation"
    );
    let again: Value = api
        .req(
            reqwest::Method::GET,
            &format!("/web/v1/{key1}/messages?after=0"),
            Some(o1),
            Some(&tok1),
        )
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(
        again["messages"].as_array().unwrap().len(),
        2,
        "nothing was written"
    );
    // /internal/send to the right shop works
    let body = serde_json::to_vec(
        &json!({"bot_id": bot1, "channel": "web", "conversation_id": sid1, "text": "pushed"}),
    )
    .unwrap();
    let r = api
        .c
        .post(format!("{}/internal/send", api.base))
        .header("x-orderflow-timestamp", ts.to_string())
        .header(
            "x-orderflow-signature",
            crypto::sign("hmac-test-secret", ts, &body),
        )
        .body(body)
        .header("content-type", "application/json")
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 204);

    // --- validation and size limits ---
    let post = |text: String| {
        let rq = api
            .req(
                reqwest::Method::POST,
                &format!("/web/v1/{key1}/messages"),
                Some(o1),
                Some(&tok1),
            )
            .json(&json!({"text": text}));
        async move { rq.send().await.unwrap().status() }
    };
    assert_eq!(post("   ".into()).await, 400);
    assert_eq!(post("x".repeat(1001)).await, 400);
    assert_eq!(post("x".repeat(6000)).await, 413, "oversized body");

    // --- unanswered cap: five silent messages, the sixth is refused ---
    let s: Value = api
        .req(
            reqwest::Method::POST,
            &format!("/web/v1/{key1}/session"),
            Some(o1),
            None,
        )
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let tok_s = s["token"].as_str().unwrap().to_string();
    let mut statuses = vec![];
    for i in 0..6 {
        let r = api
            .req(
                reqwest::Method::POST,
                &format!("/web/v1/{key1}/messages"),
                Some(o1),
                Some(&tok_s),
            )
            .json(&json!({"text": format!("silent {i}")}))
            .send()
            .await
            .unwrap();
        statuses.push(r.status().as_u16());
    }
    assert_eq!(statuses, vec![202, 202, 202, 202, 202, 429]);

    // --- failure state is reported to the widget ---
    // Let the dispatcher finish every queued event first; otherwise its final 'done'
    // update can land after our injected 'failed' (flaky in CI, which has a real database).
    for _ in 0..100 {
        let (pending,): (i64,) = sqlx::query_as(
            "SELECT count(*) FROM inbound_events WHERE channel = 'web' AND status = 'pending'",
        )
        .fetch_one(&st.db)
        .await
        .unwrap();
        if pending == 0 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    sqlx::query("UPDATE inbound_events SET status = 'failed' WHERE channel = 'web' AND message->>'text' = 'silent 4'")
        .execute(&st.db).await.unwrap();
    let r: Value = api
        .req(
            reqwest::Method::GET,
            &format!("/web/v1/{key1}/messages?after=0"),
            Some(o1),
            Some(&tok_s),
        )
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(r["state"], "failed");

    // --- hosted chat link and widget script ---
    let r = api
        .req(
            reqwest::Method::GET,
            &format!("/web/v1/{key2}/chat"),
            None,
            None,
        )
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    assert!(r.headers()["content-security-policy"]
        .to_str()
        .unwrap()
        .contains("frame-ancestors 'none'"));
    let html = r.text().await.unwrap();
    assert!(html.contains(&format!("data-key=\"{key2}\"")));
    let r = api
        .req(
            reqwest::Method::GET,
            &format!("/web/v1/{key2}/config"),
            Some("https://api.example.test"),
            None,
        )
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200, "hosted page origin is allowed by default");
    let r = api
        .req(reqwest::Method::GET, "/web/v1/widget.js", None, None)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    assert!(r.headers()["content-type"]
        .to_str()
        .unwrap()
        .contains("javascript"));
    assert!(r.text().await.unwrap().contains("attachShadow"));

    // --- key rotation: old key dead, new key works, visitor session still valid ---
    let r = api
        .c
        .post(format!("{}/bots/{bot1}/web/rotate-key", api.base))
        .header("cookie", &cookie_a)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    let new_key = r.json::<Value>().await.unwrap()["publicKey"]
        .as_str()
        .unwrap()
        .to_string();
    let r = api
        .req(
            reqwest::Method::GET,
            &format!("/web/v1/{key1}/config"),
            Some(o1),
            None,
        )
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 404);
    let r = api
        .req(
            reqwest::Method::GET,
            &format!("/web/v1/{new_key}/messages?after=0"),
            Some(o1),
            Some(&tok1),
        )
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    // replies still route after rotation (credentials were re-encrypted with the new key)
    let body = serde_json::to_vec(
        &json!({"bot_id": bot1, "channel": "web", "conversation_id": sid1, "text": "after rotate"}),
    )
    .unwrap();
    let r = api
        .c
        .post(format!("{}/internal/send", api.base))
        .header("x-orderflow-timestamp", ts.to_string())
        .header(
            "x-orderflow-signature",
            crypto::sign("hmac-test-secret", ts, &body),
        )
        .body(body)
        .header("content-type", "application/json")
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 204);

    // paused bot disappears from the public side
    sqlx::query("UPDATE bots SET status = 'paused' WHERE id = $1::uuid")
        .bind(bot2)
        .execute(&st.db)
        .await
        .unwrap();
    let r = api
        .req(
            reqwest::Method::GET,
            &format!("/web/v1/{key2}/config"),
            Some(o2),
            None,
        )
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 404);

    // --- per-IP session limit (10 per hour): sessions made so far count ---
    let mut got_429 = false;
    for _ in 0..12 {
        let r = api
            .req(
                reqwest::Method::POST,
                &format!("/web/v1/{new_key}/session"),
                Some(o1),
                None,
            )
            .send()
            .await
            .unwrap();
        if r.status() == 429 {
            assert!(
                r.headers().contains_key("retry-after")
                    || r.text().await.unwrap().contains("Try again")
            );
            got_429 = true;
            break;
        }
    }
    assert!(got_429, "session creation must be rate limited per IP");
}
