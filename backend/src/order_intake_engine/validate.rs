//! Strict validation of model output and mapping to catalog products (ADR 067, 068).
//! The model output is untrusted: it is parsed with `deny_unknown_fields`, every
//! number is range-checked, and a product key must exist in the catalog slice we sent.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

use super::units;

pub const MAX_ITEMS: usize = 30;
pub const MAX_TEXT: usize = 80;
pub const MAX_QTY: f64 = 100_000.0;

/// JSON schema given to the provider. Limits (lengths, counts) are enforced below,
/// because strict-mode schemas of some providers reject them.
pub fn schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["items"],
        "properties": {"items": {"type": "array", "items": {
            "type": "object",
            "additionalProperties": false,
            "required": ["text", "product", "quantity", "unit"],
            "properties": {
                "text": {"type": "string"},
                "product": {"type": ["string", "null"]},
                "quantity": {"type": "number"},
                "unit": {"type": ["string", "null"]}
            }
        }}}
    })
}

#[derive(Debug, Deserialize, Serialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct LlmItem {
    pub text: String,
    pub product: Option<String>,
    pub quantity: f64,
    pub unit: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LlmOutput {
    items: Vec<LlmItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Line {
    pub product_id: Uuid,
    pub qty_milli: i64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Problem {
    pub text: String,
    pub reason: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub options: Option<Vec<String>>,
}

/// Catalog entry as shown to the model under a short key.
pub struct CatalogEntry {
    pub id: Uuid,
    pub name: String,
    pub aliases: Vec<String>,
    pub unit: String,
}

/// Words of a customer phrase or product name, lowercase, without numbers and unit words.
fn name_words(s: &str) -> Vec<String> {
    s.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| {
            !w.is_empty() && !w.chars().all(|c| c.is_ascii_digit()) && units::canon(w).is_none()
        })
        .map(String::from)
        .collect()
}

/// Names of catalog products that the customer's words fit equally well, when there is more than
/// one and none is named exactly ("soap" with Dove Soap and Lux Soap). The model is told to return
/// null for such items but its output is untrusted, so code decides (ADR 075).
fn ambiguous_options(text: &str, catalog: &HashMap<String, CatalogEntry>) -> Option<Vec<String>> {
    let want = name_words(text);
    if want.is_empty() {
        return None;
    }
    let mut fits: Vec<&CatalogEntry> = Vec::new();
    for e in catalog.values() {
        let mut names = vec![e.name.as_str()];
        names.extend(e.aliases.iter().map(String::as_str));
        let mut best = 0; // 2 = exact, 1 = contains all the customer's words
        for n in names {
            let have = name_words(n);
            if have.is_empty() {
                continue;
            }
            if have.len() == want.len() && want.iter().all(|w| have.contains(w)) {
                best = 2;
            } else if best == 0 && want.iter().all(|w| have.contains(w)) {
                best = 1;
            }
        }
        match best {
            2 => return None, // named exactly: not ambiguous
            1 => fits.push(e),
            _ => {}
        }
    }
    if fits.len() < 2 {
        return None;
    }
    fits.sort_by(|a, b| a.name.cmp(&b.name));
    Some(fits.iter().map(|e| e.name.clone()).collect())
}

pub struct Mapped {
    pub items: Vec<LlmItem>,
    pub lines: Vec<Line>,
    pub problems: Vec<Problem>,
    pub confidence: f32,
}

/// Err means the output as a whole is unusable (caller falls back).
pub fn map_output(raw: Value, catalog: &HashMap<String, CatalogEntry>) -> Result<Mapped, String> {
    let out: LlmOutput = serde_json::from_value(raw).map_err(|e| e.to_string())?;
    if out.items.len() > MAX_ITEMS {
        return Err("too many items".into());
    }
    let mut items = Vec::new();
    let mut lines: Vec<Line> = Vec::new();
    let mut problems = Vec::new();
    let mut resolved = 0usize;
    for it in out.items {
        let text: String = it
            .text
            .chars()
            .filter(|c| !c.is_control())
            .take(MAX_TEXT)
            .collect::<String>()
            .trim()
            .to_string();
        if text.is_empty()
            || !it.quantity.is_finite()
            || it.unit.as_deref().is_some_and(|u| u.chars().count() > 20)
        {
            return Err("invalid item".into());
        }
        let mut it = it;
        it.text = text.clone();
        let prob = |reason, options| Problem {
            text: text.clone(),
            reason,
            options,
        };
        if it.quantity <= 0.0 || it.quantity > MAX_QTY {
            problems.push(prob("quantity", None));
            items.push(it);
            continue;
        }
        let Some(entry) = it.product.as_deref().and_then(|k| catalog.get(k)) else {
            // Null is what the model returns when two products fit: ask which one.
            match ambiguous_options(&text, catalog) {
                Some(options) => problems.push(prob("ambiguous", Some(options))),
                None => problems.push(prob("unknown", None)),
            }
            items.push(it);
            continue;
        };
        if let Some(options) = ambiguous_options(&text, catalog) {
            problems.push(prob("ambiguous", Some(options)));
            items.push(it);
            continue;
        }
        let Some(q) = units::convert(it.quantity, it.unit.as_deref(), &entry.unit) else {
            problems.push(prob(
                "unit",
                Some(vec![format!("{} ({})", entry.name, entry.unit)]),
            ));
            items.push(it);
            continue;
        };
        let milli = (q * 1000.0).round() as i64;
        if !(1..=(MAX_QTY as i64 * 1000)).contains(&milli) {
            problems.push(prob("quantity", None));
            items.push(it);
            continue;
        }
        resolved += 1;
        match lines.iter_mut().find(|l| l.product_id == entry.id) {
            Some(l) => l.qty_milli += milli,
            None => lines.push(Line {
                product_id: entry.id,
                qty_milli: milli,
            }),
        }
        items.push(it);
    }
    let confidence = if items.is_empty() {
        0.0
    } else {
        resolved as f32 / items.len() as f32
    };
    Ok(Mapped {
        items,
        lines,
        problems,
        confidence,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cat() -> HashMap<String, CatalogEntry> {
        let mut m = HashMap::new();
        m.insert(
            "p1".into(),
            CatalogEntry {
                id: Uuid::from_u128(1),
                name: "Atta".into(),
                aliases: vec![],
                unit: "kg".into(),
            },
        );
        m.insert(
            "p2".into(),
            CatalogEntry {
                id: Uuid::from_u128(2),
                name: "Doodh".into(),
                aliases: vec![],
                unit: "packet".into(),
            },
        );
        m
    }

    #[test]
    fn maps_and_merges() {
        let r = map_output(
            json!({"items": [
            {"text": "2 kg atta", "product": "p1", "quantity": 2, "unit": "kg"},
            {"text": "500g atta", "product": "p1", "quantity": 500, "unit": "g"},
            {"text": "milk", "product": "p2", "quantity": 1, "unit": null}]}),
            &cat(),
        )
        .unwrap();
        assert_eq!(r.lines.len(), 2);
        assert_eq!(r.lines[0].qty_milli, 2500);
        assert!(r.problems.is_empty());
        assert_eq!(r.confidence, 1.0);
    }

    #[test]
    fn untrusted_values_become_problems_not_orders() {
        let r = map_output(json!({"items": [
            {"text": "gold", "product": "p9", "quantity": 1, "unit": null},
            {"text": "doodh", "product": "p2", "quantity": 2, "unit": "kg"},
            {"text": "atta", "product": "p1", "quantity": -3, "unit": "kg"},
            {"text": "atta", "product": "p1", "quantity": 1e12, "unit": "kg"},
            {"text": "x", "product": "00000000-0000-0000-0000-000000000001", "quantity": 1, "unit": null}]}), &cat()).unwrap();
        assert!(r.lines.is_empty());
        let reasons: Vec<_> = r.problems.iter().map(|p| p.reason).collect();
        assert_eq!(
            reasons,
            ["unknown", "unit", "quantity", "quantity", "unknown"]
        );
        assert_eq!(r.confidence, 0.0);
    }

    #[test]
    fn ambiguous_item_asks_instead_of_ordering_both() {
        let mut c = cat();
        for (k, n, id) in [("p3", "Dove Soap", 3u128), ("p4", "Lux Soap", 4)] {
            c.insert(
                k.into(),
                CatalogEntry {
                    id: Uuid::from_u128(id),
                    name: n.into(),
                    aliases: vec![],
                    unit: "pc".into(),
                },
            );
        }
        // The model picked one product for "soap" and also another one: neither is trusted.
        let r = map_output(
            json!({"items": [
            {"text": "2 soap", "product": "p3", "quantity": 2, "unit": null},
            {"text": "2 soap", "product": "p4", "quantity": 2, "unit": null},
            {"text": "1 dove soap", "product": "p3", "quantity": 1, "unit": null},
            {"text": "soap", "product": null, "quantity": 1, "unit": null}]}),
            &c,
        )
        .unwrap();
        assert_eq!(r.lines.len(), 1);
        assert_eq!(r.problems.len(), 3);
        assert_eq!(r.problems[2].reason, "ambiguous");
        assert_eq!(r.problems[0].reason, "ambiguous");
        assert_eq!(
            r.problems[0].options.as_deref(),
            Some(&["Dove Soap".to_string(), "Lux Soap".to_string()][..])
        );
    }

    #[test]
    fn rejects_malformed_output() {
        for bad in [
            json!({"items": [{"text": "a", "product": "p1", "quantity": 1, "unit": null, "price": 0}]}),
            json!({"items": [{"text": "a", "product": "p1", "quantity": "1", "unit": null}]}),
            json!({"items": [], "total": 5}),
            json!({"nope": 1}),
            json!([]),
            json!({"items": [{"text": "  ", "product": "p1", "quantity": 1, "unit": null}]}),
        ] {
            assert!(map_output(bad.clone(), &cat()).is_err(), "{bad}");
        }
    }
}
