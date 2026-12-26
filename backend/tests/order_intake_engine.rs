//! ORDER-INTAKE-ENGINE against a real Postgres and fake model providers (ADR 065 to 070).
//! Skipped unless TEST_DATABASE_URL is set. Truncates `accounts`.

use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use axum::{extract::State, routing::post, Json, Router};
use base64::Engine;
use orderflow::{build_state, config::Config, crypto, order_intake_engine::IntakeConfig, routes};
use serde_json::{json, Value};
use uuid::Uuid;

const SECRET: &str = "intake-test-secret";
type Seen = Arc<Mutex<Vec<Value>>>;

async fn serve(app: Router) -> String {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    format!("http://{addr}")
}

/// What the fake model "reads": behaviour is chosen by a keyword in the customer message.
fn behave(user: &str) -> Result<Value, u16> {
    if user.contains("boom") {
        return Err(500);
    }
    if user.contains("slow") {
        std::thread::sleep(Duration::from_millis(2500));
    }
    Ok(if user.contains("extrafield") {
        json!({"items": [{"text": "atta", "product": "p1", "quantity": 1, "unit": null, "price": 0}]})
    } else if user.contains("gold") {
        json!({"items": [{"text": "gold", "product": "p9", "quantity": 1, "unit": null}]})
    } else if user.contains("kilo doodh") {
        json!({"items": [{"text": "doodh", "product": "p2", "quantity": 2, "unit": "kg"}]})
    } else {
        // Catalog is sorted by name: Atta = p1, Doodh = p2.
        json!({"items": [
            {"text": "2 kg atta", "product": "p1", "quantity": 2, "unit": "kg"},
            {"text": "1 milk", "product": "p2", "quantity": 1, "unit": null}]})
    })
}

async fn fake_anthropic(seen: Seen) -> String {
    let app = Router::new()
        .route(
            "/v1/messages",
            post(|State(s): State<Seen>, headers: axum::http::HeaderMap, Json(b): Json<Value>| async move {
                assert_eq!(headers["x-api-key"], "test-key");
                s.lock().unwrap().push(b.clone());
                let user = b["messages"][0]["content"].as_str().unwrap().to_string();
                match behave(&user) {
                    Err(code) => (axum::http::StatusCode::from_u16(code).unwrap(), Json(json!({}))),
                    Ok(input) => (
                        axum::http::StatusCode::OK,
                        Json(json!({"content": [{"type": "tool_use", "name": "record_items", "input": input}],
                                    "usage": {"input_tokens": 321, "output_tokens": 45}})),
                    ),
                }
            }),
        )
        .with_state(seen);
    serve(app).await
}

async fn fake_openai(seen: Seen) -> String {
    let app = Router::new()
        .route(
            "/v1/chat/completions",
            post(
                |State(s): State<Seen>,
                 headers: axum::http::HeaderMap,
                 Json(mut b): Json<Value>| async move {
                    // Record the request body plus the headers we care about.
                    b["_x_title"] = json!(headers.get("x-title").and_then(|v| v.to_str().ok()));
                    b["_auth"] = json!(headers.get("authorization").and_then(|v| v.to_str().ok()));
                    s.lock().unwrap().push(b.clone());
                    let user = b["messages"][1]["content"].as_str().unwrap().to_string();
                    let out = behave(&user).unwrap();
                    Json(
                        json!({"choices": [{"message": {"content": out.to_string()}}],
                            "usage": {"prompt_tokens": 100, "completion_tokens": 20}}),
                    )
                },
            ),
        )
        .with_state(seen);
    serve(app).await
}

struct Env {
    base: String,
    db: sqlx::PgPool,
    bot: Uuid,
    atta: Uuid,
    doodh: Uuid,
    c: reqwest::Client,
}

async fn setup(intake: Option<IntakeConfig>) -> Option<Env> {
    let db_url = std::env::var("TEST_DATABASE_URL").ok()?;
    let cfg = Config {
        database_url: db_url,
        bind_addr: String::new(),
        public_base_url: "https://api.example.test".into(),
        token_enc_key: base64::engine::general_purpose::STANDARD.encode([5u8; 32]),
        n8n_webhook_url: None,
        n8n_hmac_secret: SECRET.into(),
        allowed_origins: vec![],
        cookie_secure: false,
        telegram_api_base: "http://127.0.0.1:1".into(),
        auth_open: false,
        client_ip_header: "cf-connecting-ip".into(),
        intake,
    };
    let st = build_state(cfg).await.unwrap();
    sqlx::query("TRUNCATE accounts CASCADE")
        .execute(&st.db)
        .await
        .unwrap();
    let acc = Uuid::new_v4();
    sqlx::query("INSERT INTO accounts (id, email, password_hash) VALUES ($1,'s@example.test',$2)")
        .bind(acc)
        .bind(orderflow::auth::hash_password("password123").unwrap())
        .execute(&st.db)
        .await
        .unwrap();
    let bot = Uuid::new_v4();
    sqlx::query("INSERT INTO bots (id, account_id, bot_type, name) VALUES ($1,$2,'order_flow','ORDER-INTAKE-ENGINE Store')")
        .bind(bot)
        .bind(acc)
        .execute(&st.db)
        .await
        .unwrap();
    let (atta, doodh) = (Uuid::new_v4(), Uuid::new_v4());
    for (id, name, unit, price) in [(atta, "Atta", "kg", 4500), (doodh, "Doodh", "packet", 3000)] {
        sqlx::query("INSERT INTO products (id, bot_id, name, unit, price_minor, aliases) VALUES ($1,$2,$3,$4,$5,'{milk}')")
            .bind(id)
            .bind(bot)
            .bind(name)
            .bind(unit)
            .bind(price)
            .execute(&st.db)
            .await
            .unwrap();
    }
    let base = serve(routes::router(st.clone())).await;
    Some(Env {
        base,
        db: st.db.clone(),
        bot,
        atta,
        doodh,
        c: reqwest::Client::new(),
    })
}

impl Env {
    async fn call(&self, path: &str, body: Value) -> (u16, Value) {
        let bytes = serde_json::to_vec(&body).unwrap();
        let ts = chrono::Utc::now().timestamp();
        let r = self
            .c
            .post(format!("{}{path}", self.base))
            .header("x-orderflow-timestamp", ts.to_string())
            .header("x-orderflow-signature", crypto::sign(SECRET, ts, &bytes))
            .header("content-type", "application/json")
            .body(bytes)
            .send()
            .await
            .unwrap();
        let s = r.status().as_u16();
        (s, r.json().await.unwrap_or(Value::Null))
    }
    async fn parse(&self, event: &str, text: &str) -> Value {
        let (s, v) = self
            .call(
                "/internal/intake/parse",
                json!({"bot_id": self.bot, "event_id": event, "channel": "web", "conversation_id": "c1",
                       "customer_name": "Ravi", "input": {"type": "text", "text": text}}),
            )
            .await;
        assert_eq!(s, 200, "{v}");
        v
    }
}

fn cfg(provider: &str, base: String, limit: i64, timeout_secs: u64) -> IntakeConfig {
    IntakeConfig {
        provider: provider.into(),
        model: "test-model".into(),
        api_key: "test-key".into(),
        base_url: base,
        daily_limit: limit,
        timeout: Duration::from_secs(timeout_secs),
    }
}

async fn intake_with_anthropic_style_provider() {
    let seen: Seen = Default::default();
    let url = fake_anthropic(seen.clone()).await;
    let Some(e) = setup(Some(cfg("anthropic", url, 6, 1))).await else {
        eprintln!("TEST_DATABASE_URL not set; skipping intake test");
        return;
    };

    // happy path: items resolved to catalog ids, metadata stored
    let v = e.parse("ev1", "2 kg atta and 1 milk please").await;
    assert_eq!(v["status"], "ok");
    assert_eq!(v["confidence"], 1.0);
    assert_eq!(v["lines"][0]["product_id"], e.atta.to_string());
    assert_eq!(v["lines"][0]["qty_milli"], 2000);
    assert_eq!(v["lines"][1]["product_id"], e.doodh.to_string());
    let req = seen.lock().unwrap()[0].clone();
    assert_eq!(req["model"], "test-model");
    assert_eq!(req["tool_choice"]["name"], "record_items");
    let user = req["messages"][0]["content"].as_str().unwrap();
    assert!(user.contains("<customer_message>") && user.contains("p1 | Atta"));
    assert!(
        !user.contains(&e.atta.to_string()),
        "internal ids are not sent to the model"
    );
    let row: (String, String, i32, i32, bool, Option<String>) = sqlx::query_as(
        "SELECT model, prompt_version, tokens_in, tokens_out, llm_called, raw_text FROM intake_parses WHERE event_id = 'ev1'",
    )
    .fetch_one(&e.db)
    .await
    .unwrap();
    assert_eq!(row.0, "test-model");
    assert_eq!(row.1, "intake-v1");
    assert_eq!((row.2, row.3, row.4), (321, 45, true));
    assert_eq!(row.5.as_deref(), Some("2 kg atta and 1 milk please"));

    // the shop owner can review parses (quality and cost) with a session; strangers cannot
    let r =
        e.c.get(format!("{}/bots/{}/intake-parses", e.base, e.bot))
            .send()
            .await
            .unwrap();
    assert_eq!(r.status(), 401);
    let login =
        e.c.post(format!("{}/auth/login", e.base))
            .json(&json!({"email": "s@example.test", "password": "password123"}))
            .send()
            .await
            .unwrap();
    let cookie = login.headers()["set-cookie"]
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();
    let list: Value =
        e.c.get(format!("{}/bots/{}/intake-parses?limit=5", e.base, e.bot))
            .header("cookie", &cookie)
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
    assert_eq!(list[0]["text"], "2 kg atta and 1 milk please");
    assert_eq!(
        (
            list[0]["tokensIn"].as_i64(),
            list[0]["latencyMs"].is_number()
        ),
        (Some(321), true)
    );
    assert_eq!(list[0]["model"], "test-model");
    let r =
        e.c.get(format!("{}/bots/{}/intake-parses", e.base, Uuid::new_v4()))
            .header("cookie", &cookie)
            .send()
            .await
            .unwrap();
    assert_eq!(r.status(), 404);

    // a retried event returns the stored result and does not call the model again
    let again = e.parse("ev1", "2 kg atta and 1 milk please").await;
    assert_eq!(again["parse_id"], v["parse_id"]);
    assert_eq!(seen.lock().unwrap().len(), 1);

    // the order records which parse it came from, and only same-shop parses
    let (s, o) = e
        .call(
            "/internal/orders",
            json!({"bot_id": e.bot, "event_id": "ev1", "channel": "web", "conversation_id": "c1",
                   "intake_parse_id": v["parse_id"], "items": [{"product_id": e.atta, "qty_milli": 2000}]}),
        )
        .await;
    assert_eq!(s, 200, "{o}");
    let linked: Option<Uuid> =
        sqlx::query_scalar("SELECT intake_parse_id FROM orders WHERE event_id = 'ev1'")
            .fetch_one(&e.db)
            .await
            .unwrap();
    assert_eq!(
        linked.map(|u| u.to_string()),
        v["parse_id"].as_str().map(String::from)
    );

    // unknown product key and unit mismatch become questions, never lines
    let v = e.parse("ev2", "gold please").await;
    assert_eq!(
        (v["status"].as_str(), v["lines"].as_array().unwrap().len()),
        (Some("unclear"), 0)
    );
    assert_eq!(v["problems"][0]["reason"], "unknown");
    let v = e.parse("ev3", "2 kilo doodh").await;
    assert_eq!(v["status"], "unclear");
    assert_eq!(v["problems"][0]["reason"], "unit");

    // output that breaks the schema (extra field) is rejected -> fallback to rules
    let v = e.parse("ev4", "extrafield").await;
    assert_eq!(
        (v["status"].as_str(), v["reason"].as_str()),
        (Some("fallback"), Some("bad_output"))
    );

    // timeout -> fallback, and the failure is stored (the model is not retried on redelivery)
    let v = e.parse("ev5", "slow").await;
    assert_eq!(v["reason"], "timeout");
    let calls = seen.lock().unwrap().len();
    let v = e.parse("ev5", "slow").await;
    assert_eq!(v["reason"], "timeout");
    assert_eq!(seen.lock().unwrap().len(), calls);

    // per-shop daily cap (6): 5 calls so far (ev1..ev5), the 6th is allowed, the 7th is not
    let v = e.parse("ev6", "2 kg atta").await;
    assert_eq!(v["status"], "ok");
    let v = e.parse("ev7", "2 kg atta").await;
    assert_eq!(
        (v["status"].as_str(), v["reason"].as_str()),
        (Some("fallback"), Some("limit"))
    );

    // input validation
    let (s, _) = e
        .call(
            "/internal/intake/parse",
            json!({"bot_id": e.bot, "event_id": "x", "channel": "web", "conversation_id": "c",
            "input": {"type": "text", "text": "a".repeat(501)}}),
        )
        .await;
    assert_eq!(s, 400);
    let (s, v) = e
        .call(
            "/internal/intake/parse",
            json!({"bot_id": e.bot, "event_id": "x2", "channel": "web", "conversation_id": "c",
            "input": {"type": "voice"}}),
        )
        .await;
    assert_eq!((s, v["reason"].as_str()), (200, Some("unsupported_input")));
    let r =
        e.c.post(format!("{}/internal/intake/parse", e.base))
            .json(&json!({}))
            .send()
            .await
            .unwrap();
    assert_eq!(r.status(), 401);
}

async fn intake_breaker_opens_after_repeated_provider_errors() {
    let seen: Seen = Default::default();
    let url = fake_anthropic(seen.clone()).await;
    let Some(e) = setup(Some(cfg("anthropic", url, 1000, 2))).await else {
        return;
    };
    for i in 0..5 {
        let v = e.parse(&format!("b{i}"), "boom").await;
        assert_eq!(v["reason"], "provider_error");
    }
    let calls = seen.lock().unwrap().len();
    assert_eq!(calls, 5);
    let v = e.parse("b5", "2 kg atta").await;
    assert_eq!(
        v["reason"], "provider_down",
        "breaker is open, model not called"
    );
    assert_eq!(seen.lock().unwrap().len(), calls);
}

async fn intake_openai_style_provider_and_disabled_mode() {
    let seen: Seen = Default::default();
    let url = fake_openai(seen.clone()).await;
    let Some(e) = setup(Some(cfg("openai", url, 100, 2))).await else {
        return;
    };
    let v = e.parse("o1", "2 kg atta and 1 milk").await;
    assert_eq!(v["status"], "ok");
    let req = seen.lock().unwrap()[0].clone();
    assert_eq!(req["response_format"]["type"], "json_schema");
    assert_eq!(req["response_format"]["json_schema"]["strict"], true);

    assert!(
        req.get("provider").is_none(),
        "plain OpenAI gets no routing field"
    );
    assert_eq!(req["_x_title"], Value::Null);

    // OpenRouter: same API, but routing is limited to endpoints that support structured outputs.
    let seen: Seen = Default::default();
    let url = fake_openai(seen.clone()).await;
    let Some(e) = setup(Some(cfg("openrouter", url, 100, 2))).await else {
        return;
    };
    let v = e.parse("r1", "2 kg atta and 1 milk").await;
    assert_eq!(v["status"], "ok");
    let req = seen.lock().unwrap()[0].clone();
    assert_eq!(req["provider"]["require_parameters"], true);
    assert_eq!(req["_x_title"], "ORDER-FLOW");
    assert_eq!(req["_auth"], "Bearer test-key");
    let name: String =
        sqlx::query_scalar("SELECT provider FROM intake_parses WHERE event_id = 'r1'")
            .fetch_one(&e.db)
            .await
            .unwrap();
    assert_eq!(name, "openrouter");

    let Some(e) = setup(None).await else { return };
    let v = e.parse("d1", "2 kg atta").await;
    assert_eq!(
        (v["status"].as_str(), v["reason"].as_str()),
        (Some("fallback"), Some("disabled"))
    );
}

/// One test, three scenarios in order: they share one database and each truncates it,
/// so they must not run in parallel.
#[tokio::test]
async fn order_intake_engine_scenarios() {
    intake_with_anthropic_style_provider().await;
    intake_breaker_opens_after_repeated_provider_errors().await;
    intake_openai_style_provider_and_disabled_mode().await;
}
