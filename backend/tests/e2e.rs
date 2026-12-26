//! End-to-end test against a real Postgres, a fake Telegram API and a fake n8n.
//! Skipped unless TEST_DATABASE_URL is set (see backend/README.md).

use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use axum::{
    body::Bytes,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::post,
    Json, Router,
};
use base64::Engine;
use orderflow::{auth, build_state, config::Config, crypto, dispatcher, routes};
use serde_json::{json, Value};
use uuid::Uuid;

type Calls = Arc<Mutex<Vec<(String, Value)>>>;

async fn serve(app: Router) -> String {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    format!("http://{addr}")
}

/// Fake Telegram Bot API: records every call, answers getMe with an id from the token.
async fn fake_telegram() -> (String, Calls) {
    let calls: Calls = Default::default();
    let app = Router::new()
        .route(
            "/{bot}/{method}",
            post(|State(c): State<Calls>, Path((bot, method)): Path<(String, String)>, Json(b): Json<Value>| async move {
                c.lock().unwrap().push((method.clone(), b));
                let id: i64 = bot.trim_start_matches("bot").split(':').next().unwrap().parse().unwrap();
                Json(match method.as_str() {
                    "getMe" => json!({"ok": true, "result": {"id": id, "username": format!("shop{id}_bot")}}),
                    _ => json!({"ok": true, "result": true}),
                })
            }),
        )
        .with_state(calls.clone());
    (serve(app).await, calls)
}

/// Fake n8n: verifies the HMAC, records the payload, echoes the text back.
async fn fake_n8n(secret: &'static str) -> (String, Arc<Mutex<Vec<Value>>>) {
    let seen: Arc<Mutex<Vec<Value>>> = Default::default();
    let app = Router::new()
        .route(
            "/hook",
            post(move |State(s): State<Arc<Mutex<Vec<Value>>>>, h: HeaderMap, body: Bytes| async move {
                let ts: i64 = h["x-orderflow-timestamp"].to_str().unwrap().parse().unwrap();
                let sig = h["x-orderflow-signature"].to_str().unwrap();
                if !crypto::verify(secret, ts, chrono::Utc::now().timestamp(), &body, sig, 300) {
                    return (StatusCode::UNAUTHORIZED, Json(json!({})));
                }
                let v: Value = serde_json::from_slice(&body).unwrap();
                let text = v["message"]["text"].as_str().unwrap_or("").to_string();
                s.lock().unwrap().push(v);
                (StatusCode::OK, Json(json!({"reply": {"text": format!("echo: {text}")}})))
            }),
        )
        .with_state(seen.clone());
    (serve(app).await, seen)
}

async fn wait_for<F: Fn() -> bool>(f: F) {
    for _ in 0..100 {
        if f() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("timed out waiting for condition");
}

const TOKEN: &str = "111222333:AAHdqTcvCH1vGWJxfSeofSAs0K5PALDsaw";

#[tokio::test]
async fn full_path_telegram_to_n8n_and_back() {
    let Ok(db_url) = std::env::var("TEST_DATABASE_URL") else {
        eprintln!("TEST_DATABASE_URL not set; skipping e2e");
        return;
    };
    let (tg_url, tg_calls) = fake_telegram().await;
    let (n8n_url, n8n_seen) = fake_n8n("hmac-test-secret").await;

    let cfg = Config {
        database_url: db_url,
        bind_addr: String::new(),
        public_base_url: "https://api.example.test".into(),
        token_enc_key: base64::engine::general_purpose::STANDARD.encode([9u8; 32]),
        n8n_webhook_url: Some(format!("{n8n_url}/hook")),
        n8n_hmac_secret: "hmac-test-secret".into(),
        allowed_origins: vec!["https://app.example.test".into()],
        cookie_secure: false,
        telegram_api_base: tg_url,
        auth_open: false,
        client_ip_header: "cf-connecting-ip".into(),
        intake: None,
    };
    let st = build_state(cfg).await.unwrap();
    sqlx::query("TRUNCATE accounts CASCADE")
        .execute(&st.db)
        .await
        .unwrap();
    for email in ["a@example.test", "b@example.test"] {
        sqlx::query("INSERT INTO accounts (id, email, password_hash) VALUES ($1,$2,$3)")
            .bind(Uuid::new_v4())
            .bind(email)
            .bind(auth::hash_password("password123").unwrap())
            .execute(&st.db)
            .await
            .unwrap();
    }
    tokio::spawn(dispatcher::run(st.clone()));
    let base = serve(routes::router(st.clone())).await;
    let c = reqwest::Client::new();

    // --- auth ---
    assert_eq!(
        c.get(format!("{base}/me")).send().await.unwrap().status(),
        401
    );
    let login = |email: &'static str, pw: &'static str| {
        let (c, base) = (c.clone(), base.clone());
        async move {
            c.post(format!("{base}/auth/login"))
                .json(&json!({"email": email, "password": pw}))
                .send()
                .await
                .unwrap()
        }
    };
    assert_eq!(
        login("a@example.test", "wrong-password").await.status(),
        401
    );
    let r = login("a@example.test", "password123").await;
    assert_eq!(r.status(), 200);
    let cookie_a = r.headers()["set-cookie"]
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();
    let r = login("b@example.test", "password123").await;
    let cookie_b = r.headers()["set-cookie"]
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();
    let me: Value = c
        .get(format!("{base}/me"))
        .header("cookie", &cookie_a)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(me["email"], "a@example.test");

    // --- CSRF origin check ---
    let r = c
        .post(format!("{base}/bots"))
        .header("cookie", &cookie_a)
        .header("origin", "https://evil.test")
        .json(&json!({"name": "x", "botType": "order_flow"}))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 403);

    // --- bots ---
    let types: Value = c
        .get(format!("{base}/bot-types"))
        .header("cookie", &cookie_a)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(types[0]["key"], "order_flow");
    let r = c
        .post(format!("{base}/bots"))
        .header("cookie", &cookie_a)
        .header("origin", "https://app.example.test")
        .json(&json!({"name": "Asha Store", "botType": "support"}))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 400, "coming-soon type rejected");
    let bot: Value = c
        .post(format!("{base}/bots"))
        .header("cookie", &cookie_a)
        .json(&json!({"name": "Asha Store", "botType": "order_flow"}))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let bot_id = bot["id"].as_str().unwrap().to_string();
    assert_eq!(bot["status"], "draft");

    // tenant isolation: account B cannot see or link A's bot
    assert_eq!(
        c.get(format!("{base}/bots/{bot_id}"))
            .header("cookie", &cookie_b)
            .send()
            .await
            .unwrap()
            .status(),
        404
    );
    assert_eq!(
        c.post(format!("{base}/bots/{bot_id}/telegram/token"))
            .header("cookie", &cookie_b)
            .json(&json!({"token": TOKEN}))
            .send()
            .await
            .unwrap()
            .status(),
        404
    );

    // --- link Telegram with a BotFather token ---
    assert_eq!(
        c.post(format!("{base}/bots/{bot_id}/telegram/token"))
            .header("cookie", &cookie_a)
            .json(&json!({"token": "garbage"}))
            .send()
            .await
            .unwrap()
            .status(),
        400
    );
    let r = c
        .post(format!("{base}/bots/{bot_id}/telegram/token"))
        .header("cookie", &cookie_a)
        .json(&json!({"token": TOKEN}))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    let linked: Value = r.json().await.unwrap();
    assert_eq!(linked["status"], "active");
    assert_eq!(linked["linkStep"], "live");
    assert_eq!(linked["telegramUsername"], "shop111222333_bot");
    // The response never carries the token; the database holds ciphertext only.
    assert!(!linked.to_string().contains("AAHdq"));
    let (enc,): (Vec<u8>,) = sqlx::query_as("SELECT token_enc FROM bot_channels")
        .fetch_one(&st.db)
        .await
        .unwrap();
    assert!(!String::from_utf8_lossy(&enc).contains("AAHdq"));

    // setWebhook was called with our URL and a secret_token
    let (hook_url, secret) = {
        let calls = tg_calls.lock().unwrap();
        let (_, b) = calls
            .iter()
            .find(|(m, _)| m == "setWebhook")
            .expect("setWebhook called");
        (
            b["url"].as_str().unwrap().to_string(),
            b["secret_token"].as_str().unwrap().to_string(),
        )
    };
    assert_eq!(hook_url, "https://api.example.test/webhooks/telegram");
    assert!(secret.len() >= 32);

    // the same Telegram bot cannot be linked to a second ORDER-FLOW bot
    let bot2: Value = c
        .post(format!("{base}/bots"))
        .header("cookie", &cookie_a)
        .json(&json!({"name": "Second", "botType": "order_flow"}))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(
        c.post(format!(
            "{base}/bots/{}/telegram/token",
            bot2["id"].as_str().unwrap()
        ))
        .header("cookie", &cookie_a)
        .json(&json!({"token": TOKEN}))
        .send()
        .await
        .unwrap()
        .status(),
        409
    );

    // --- inbound webhook ---
    let hook = format!("{base}/webhooks/telegram");
    let update = json!({"update_id": 501, "message": {"message_id": 9, "date": 1700000000,
        "chat": {"id": 4242, "type": "private"},
        "from": {"id": 77, "is_bot": false, "first_name": "Ravi"}, "text": "2 kg rice please"}});
    assert_eq!(
        c.post(&hook).json(&update).send().await.unwrap().status(),
        401,
        "no secret"
    );
    assert_eq!(
        c.post(&hook)
            .header("x-telegram-bot-api-secret-token", "nope")
            .json(&update)
            .send()
            .await
            .unwrap()
            .status(),
        401
    );

    for _ in 0..3 {
        // Telegram retries: three deliveries of the same update
        let r = c
            .post(&hook)
            .header("x-telegram-bot-api-secret-token", &secret)
            .json(&update)
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 200);
    }
    // an update type we ignore is acknowledged but never stored
    let r = c
        .post(&hook)
        .header("x-telegram-bot-api-secret-token", &secret)
        .json(&json!({"update_id": 502, "edited_message": {}}))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);

    // n8n receives exactly one signed, normalized event; the echo goes back via Telegram
    wait_for(|| {
        tg_calls
            .lock()
            .unwrap()
            .iter()
            .any(|(m, _)| m == "sendMessage")
    })
    .await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let seen = n8n_seen.lock().unwrap().clone();
    assert_eq!(seen.len(), 1, "deduped by update_id");
    assert_eq!(seen[0]["bot_id"], bot_id);
    assert_eq!(seen[0]["channel"], "telegram");
    assert_eq!(seen[0]["message"]["text"], "2 kg rice please");
    assert_eq!(seen[0]["message"]["conversation_id"], "4242");
    assert_eq!(seen[0]["message"]["sender"]["name"], "Ravi");
    let sent: Vec<Value> = tg_calls
        .lock()
        .unwrap()
        .iter()
        .filter(|(m, _)| m == "sendMessage")
        .map(|(_, b)| b.clone())
        .collect();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["chat_id"], "4242");
    assert_eq!(sent[0]["text"], "echo: 2 kg rice please");
    wait_for_done(&st).await;

    // --- n8n -> backend send (signed) ---
    let body = serde_json::to_vec(
        &json!({"bot_id": bot_id, "conversation_id": "4242", "text": "your order is ready"}),
    )
    .unwrap();
    let ts = chrono::Utc::now().timestamp();
    let send = |sig: String| {
        let (c, base, body) = (c.clone(), base.clone(), body.clone());
        async move {
            c.post(format!("{base}/internal/send"))
                .header("x-orderflow-timestamp", ts.to_string())
                .header("x-orderflow-signature", sig)
                .body(body)
                .send()
                .await
                .unwrap()
                .status()
        }
    };
    assert_eq!(send("sha256=bad".into()).await, 401);
    assert_eq!(send(crypto::sign("hmac-test-secret", ts, &body)).await, 204);
    assert!(tg_calls
        .lock()
        .unwrap()
        .iter()
        .any(|(m, b)| m == "sendMessage" && b["text"] == "your order is ready"));

    // --- logout ends the session ---
    assert_eq!(
        c.post(format!("{base}/auth/logout"))
            .header("cookie", &cookie_a)
            .send()
            .await
            .unwrap()
            .status(),
        204
    );
    assert_eq!(
        c.get(format!("{base}/me"))
            .header("cookie", &cookie_a)
            .send()
            .await
            .unwrap()
            .status(),
        401
    );
    let health: Value = c
        .get(format!("{base}/health"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(health["status"], "ok");
}

async fn wait_for_done(st: &orderflow::state::AppState) {
    for _ in 0..50 {
        let (n,): (i64,) =
            sqlx::query_as("SELECT count(*) FROM inbound_events WHERE status = 'done'")
                .fetch_one(&st.db)
                .await
                .unwrap();
        if n == 1 {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("event never marked done");
}
