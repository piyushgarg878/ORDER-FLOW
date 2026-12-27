//! Order intake API against a real Postgres (ADR 059 to 063). Skipped unless
//! TEST_DATABASE_URL is set. Truncates `accounts`: use a throwaway database.

use axum::Router;
use base64::Engine;
use orderflow::{auth, build_state, config::Config, crypto, routes};
use serde_json::{json, Value};
use uuid::Uuid;

const SECRET: &str = "orders-test-secret";

async fn serve(app: Router) -> String {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    format!("http://{addr}")
}

async fn signed(c: &reqwest::Client, base: &str, path: &str, body: Value) -> (u16, Value) {
    let bytes = serde_json::to_vec(&body).unwrap();
    let ts = chrono::Utc::now().timestamp();
    let r = c
        .post(format!("{base}{path}"))
        .header("x-orderflow-timestamp", ts.to_string())
        .header("x-orderflow-signature", crypto::sign(SECRET, ts, &bytes))
        .header("content-type", "application/json")
        .body(bytes)
        .send()
        .await
        .unwrap();
    let status = r.status().as_u16();
    let text = r.text().await.unwrap();
    (status, serde_json::from_str(&text).unwrap_or(Value::Null))
}

#[tokio::test]
async fn orders_catalog_pairing_and_decisions() {
    let Ok(db_url) = std::env::var("TEST_DATABASE_URL") else {
        eprintln!("TEST_DATABASE_URL not set; skipping orders test");
        return;
    };
    let cfg = Config {
        database_url: db_url,
        bind_addr: String::new(),
        public_base_url: "https://api.example.test".into(),
        token_enc_key: base64::engine::general_purpose::STANDARD.encode([7u8; 32]),
        n8n_webhook_url: None,
        n8n_hmac_secret: SECRET.into(),
        allowed_origins: vec![],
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
    for email in ["a@example.test", "b@example.test"] {
        sqlx::query("INSERT INTO accounts (id, email, password_hash) VALUES ($1,$2,$3)")
            .bind(Uuid::new_v4())
            .bind(email)
            .bind(auth::hash_password("password123").unwrap())
            .execute(&st.db)
            .await
            .unwrap();
    }
    let base = serve(routes::router(st.clone())).await;
    let c = reqwest::Client::new();

    let login = |email: &'static str| {
        let (c, base) = (c.clone(), base.clone());
        async move {
            let r = c
                .post(format!("{base}/auth/login"))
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
    let (ca, cb) = (login("a@example.test").await, login("b@example.test").await);
    let post = |cookie: String, path: String, body: Value| {
        let (c, base) = (c.clone(), base.clone());
        async move {
            let r = c
                .post(format!("{base}{path}"))
                .header("cookie", cookie)
                .json(&body)
                .send()
                .await
                .unwrap();
            let s = r.status().as_u16();
            (s, r.json::<Value>().await.unwrap_or(Value::Null))
        }
    };
    let bot = |name: &'static str, cookie: String| {
        let post = &post;
        async move {
            let (_, b) = post(
                cookie,
                "/bots".into(),
                json!({"name": name, "botType": "order_flow"}),
            )
            .await;
            b["id"].as_str().unwrap().to_string()
        }
    };
    let bot_a = bot("Asha Store", ca.clone()).await;
    let bot_b = bot("Other Store", cb.clone()).await;

    // --- catalog is account-scoped
    let (s, atta) = post(
        ca.clone(),
        format!("/bots/{bot_a}/products"),
        json!({"name": "Atta", "unit": "kg", "priceMinor": 4500}),
    )
    .await;
    assert_eq!(s, 200);
    let atta_id = atta["id"].as_str().unwrap().to_string();
    let (s, _) = post(
        ca.clone(),
        format!("/bots/{bot_a}/products"),
        json!({"name": "atta", "priceMinor": 1}),
    )
    .await;
    assert_eq!(s, 409, "names are unique per shop, ignoring case");
    let (s, _) = post(
        cb.clone(),
        format!("/bots/{bot_a}/products"),
        json!({"name": "Hack", "priceMinor": 1}),
    )
    .await;
    assert_eq!(s, 404, "another account cannot touch the catalog");
    let (s, b_prod) = post(
        cb.clone(),
        format!("/bots/{bot_b}/products"),
        json!({"name": "Sugar", "unit": "kg", "priceMinor": 5000}),
    )
    .await;
    assert_eq!(s, 200);
    let sugar_id = b_prod["id"].as_str().unwrap().to_string();

    // --- signature required
    let r = c
        .post(format!("{base}/internal/context"))
        .json(&json!({}))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 401);

    // --- context: unknown chat is a customer and sees only its shop's catalog
    let (s, ctx) = signed(
        &c,
        &base,
        "/internal/context",
        json!({"bot_id": bot_a, "channel": "web", "conversation_id": "cust1"}),
    )
    .await;
    assert_eq!(s, 200);
    assert_eq!(ctx["role"], "customer");
    assert_eq!(ctx["shop"], "Asha Store");
    assert_eq!(ctx["products"].as_array().unwrap().len(), 1);

    // --- order: price and total come from the catalog; 2.5 kg at 45.00
    let order_req = json!({"bot_id": bot_a, "event_id": "ev-1", "channel": "web",
        "conversation_id": "cust1", "customer_name": "Ravi",
        "items": [{"product_id": atta_id, "qty_milli": 2500}]});
    let (s, o) = signed(&c, &base, "/internal/orders", order_req.clone()).await;
    assert_eq!(s, 200);
    assert_eq!(o["created"], true);
    assert_eq!(o["order"]["number"], 1);
    assert_eq!(o["order"]["total_minor"], 11250);
    assert_eq!(o["owners"].as_array().unwrap().len(), 0);
    // a retried event returns the same order and does not create another
    let (_, again) = signed(&c, &base, "/internal/orders", order_req).await;
    assert_eq!(again["created"], false);
    assert_eq!(again["order"]["number"], 1);
    // another shop's product id, bad quantities and empty orders are refused
    let bad = |items: Value, ev: &str| json!({"bot_id": bot_a, "event_id": ev, "channel": "web", "conversation_id": "cust1", "items": items});
    for (items, ev) in [
        (json!([{"product_id": sugar_id, "qty_milli": 1000}]), "ev-2"),
        (json!([{"product_id": atta_id, "qty_milli": 0}]), "ev-3"),
        (json!([{"product_id": atta_id, "qty_milli": -5}]), "ev-4"),
        (json!([]), "ev-5"),
    ] {
        let (s, _) = signed(&c, &base, "/internal/orders", bad(items, ev)).await;
        assert_eq!(s, 400, "{ev}");
    }

    // --- pairing: single use, bound to the bot that issued it
    let (s, code) = post(ca.clone(), format!("/bots/{bot_a}/owner-code"), json!({})).await;
    assert_eq!(s, 200);
    let code = code["code"].as_str().unwrap().to_string();
    let claim = |bot: &str, conv: &str, code: &str| json!({"bot_id": bot, "channel": "telegram", "conversation_id": conv, "name": "Asha", "code": code});
    let (_, r) = signed(
        &c,
        &base,
        "/internal/owner/claim",
        claim(&bot_b, "900", &code),
    )
    .await;
    assert_eq!(r["ok"], false, "code of shop A does not work for shop B");
    let (_, r) = signed(
        &c,
        &base,
        "/internal/owner/claim",
        claim(&bot_a, "900", &code.to_lowercase()),
    )
    .await;
    assert_eq!(r["ok"], true);
    let (_, r) = signed(
        &c,
        &base,
        "/internal/owner/claim",
        claim(&bot_a, "901", &code),
    )
    .await;
    assert_eq!(r["ok"], false, "single use");

    let (_, ctx) = signed(
        &c,
        &base,
        "/internal/context",
        json!({"bot_id": bot_a, "channel": "telegram", "conversation_id": "900"}),
    )
    .await;
    assert_eq!(ctx["role"], "owner");

    // --- decisions: only an owner, only once
    let decide = |conv: &str, channel: &str, decision: &str| json!({"bot_id": bot_a, "number": 1, "decision": decision, "channel": channel, "conversation_id": conv});
    let (s, _) = signed(
        &c,
        &base,
        "/internal/orders/decide",
        decide("cust1", "web", "confirm"),
    )
    .await;
    assert_eq!(s, 403, "a customer cannot confirm");
    let (s, _) = signed(
        &c,
        &base,
        "/internal/orders/decide",
        decide("900", "telegram", "maybe"),
    )
    .await;
    assert_eq!(s, 400);
    let (s, d) = signed(
        &c,
        &base,
        "/internal/orders/decide",
        decide("900", "telegram", "confirm"),
    )
    .await;
    assert_eq!(s, 200);
    assert_eq!(d["changed"], true);
    assert_eq!(d["order"]["status"], "confirmed");
    assert_eq!(d["order"]["conversation_id"], "cust1");
    let (_, d) = signed(
        &c,
        &base,
        "/internal/orders/decide",
        decide("900", "telegram", "reject"),
    )
    .await;
    assert_eq!(d["changed"], false);
    assert_eq!(d["order"]["status"], "confirmed", "a decision is final");
    let mut other = decide("900", "telegram", "confirm");
    other["number"] = json!(99);
    let (s, _) = signed(&c, &base, "/internal/orders/decide", other).await;
    assert_eq!(s, 404);

    // --- the new order reaches the registered owner chat
    let (_, o2) = signed(
        &c,
        &base,
        "/internal/orders",
        json!({"bot_id": bot_a, "event_id": "ev-9", "channel": "web", "conversation_id": "cust2",
               "items": [{"product_id": atta_id, "qty_milli": 1000}]}),
    )
    .await;
    assert_eq!(o2["order"]["number"], 2);
    assert_eq!(o2["owners"][0]["conversation_id"], "900");

    // --- inactive products drop out of the catalog and cannot be ordered
    let r = c
        .patch(format!("{base}/bots/{bot_a}/products/{atta_id}"))
        .header("cookie", &ca)
        .json(&json!({"active": false}))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    let (s, _) = signed(
        &c,
        &base,
        "/internal/orders",
        json!({"bot_id": bot_a, "event_id": "ev-10", "channel": "web", "conversation_id": "cust2",
               "items": [{"product_id": atta_id, "qty_milli": 1000}]}),
    )
    .await;
    assert_eq!(s, 400);

    // --- dashboard reads: orders list and owners, account-scoped (ADR 076)
    let get = |cookie: String, path: String| {
        let (c, base) = (c.clone(), base.clone());
        async move {
            let r = c
                .get(format!("{base}{path}"))
                .header("cookie", cookie)
                .send()
                .await
                .unwrap();
            let s = r.status().as_u16();
            (s, r.json::<Value>().await.unwrap_or(Value::Null))
        }
    };
    let (s, l) = get(ca.clone(), format!("/bots/{bot_a}/orders")).await;
    assert_eq!(s, 200);
    let nums: Vec<i64> = l["orders"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["number"].as_i64().unwrap())
        .collect();
    assert_eq!(nums, [2, 1], "newest first");
    assert_eq!(l["hasMore"], false);
    assert_eq!(l["counts"]["confirmed"], 1);
    assert_eq!(l["counts"]["pending_owner"], 1);
    assert_eq!(l["orders"][1]["totalMinor"], 11250);
    assert_eq!(l["orders"][1]["items"][0]["name"], "Atta");
    assert!(
        l["orders"][0].get("conversationId").is_none(),
        "no customer chat ids in the dashboard"
    );
    let (_, p) = get(ca.clone(), format!("/bots/{bot_a}/orders?limit=1")).await;
    assert_eq!(p["orders"].as_array().unwrap().len(), 1);
    assert_eq!(p["hasMore"], true);
    let (_, p2) = get(ca.clone(), format!("/bots/{bot_a}/orders?limit=1&before=2")).await;
    assert_eq!(p2["orders"][0]["number"], 1);
    assert_eq!(p2["hasMore"], false);
    let (_, f) = get(ca.clone(), format!("/bots/{bot_a}/orders?status=confirmed")).await;
    assert_eq!(f["orders"].as_array().unwrap().len(), 1);
    let (s, _) = get(ca.clone(), format!("/bots/{bot_a}/orders?status=bogus")).await;
    assert_eq!(s, 400);
    let (s, _) = get(cb.clone(), format!("/bots/{bot_a}/orders")).await;
    assert_eq!(s, 404, "another account cannot read the orders");
    let (s, ow) = get(ca.clone(), format!("/bots/{bot_a}/owners")).await;
    assert_eq!(s, 200);
    assert_eq!(ow.as_array().unwrap().len(), 1);
    assert_eq!(ow[0]["channel"], "telegram");
    let (s, _) = get(cb.clone(), format!("/bots/{bot_a}/owners")).await;
    assert_eq!(s, 404);
}
