//! Bot type registry (ADR 019). Defined in code; served at `GET /bot-types`.

use serde::Serialize;

#[derive(Serialize, Clone)]
pub struct BotType {
    pub key: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub channels: &'static [&'static str],
    pub status: &'static str,
}

pub const BOT_TYPES: &[BotType] = &[
    BotType {
        key: "order_flow",
        name: "Order-flow bot",
        description:
            "Takes customer orders (text or voice), checks stock, confirms, and alerts the owner.",
        channels: &["telegram", "web"],
        status: "available",
    },
    BotType {
        key: "support",
        name: "Support bot",
        description: "Answers common customer questions and escalates to a human.",
        channels: &["telegram"],
        status: "coming_soon",
    },
    BotType {
        key: "broadcast",
        name: "Broadcast bot",
        description: "Sends offers and reminders to opted-in customers.",
        channels: &["telegram"],
        status: "coming_soon",
    },
];

pub fn find(key: &str) -> Option<&'static BotType> {
    BOT_TYPES.iter().find(|t| t.key == key)
}
