//! Unit names and conversion. Code, not the model, converts units (ADR 067).

/// Canonical unit for a customer or catalog unit word, or None if unknown.
pub fn canon(u: &str) -> Option<&'static str> {
    Some(match u.trim().to_lowercase().as_str() {
        "kg" | "kgs" | "kilo" | "kilos" | "kilogram" | "kilograms" => "kg",
        "g" | "gm" | "gms" | "gram" | "grams" | "gr" => "g",
        "l" | "lt" | "ltr" | "ltrs" | "litre" | "litres" | "liter" | "liters" => "l",
        "ml" => "ml",
        "pc" | "pcs" | "piece" | "pieces" | "nos" => "pc",
        "packet" | "packets" | "pkt" | "pkts" | "pack" | "packs" => "packet",
        "dozen" | "dz" => "dozen",
        _ => return None,
    })
}

/// Normalised form used to compare units: canonical when known, else lowercase singular.
pub fn norm(u: &str) -> String {
    match canon(u) {
        Some(c) => c.to_string(),
        None => {
            let l = u.trim().to_lowercase();
            l.strip_suffix('s').unwrap_or(&l).to_string()
        }
    }
}

/// Quantity in the product's unit, or None when the units cannot be reconciled.
pub fn convert(qty: f64, user_unit: Option<&str>, product_unit: &str) -> Option<f64> {
    let Some(u) = user_unit.map(norm).filter(|u| !u.is_empty()) else {
        return Some(qty);
    };
    let p = norm(product_unit);
    if u == p || u.strip_suffix("es") == Some(p.as_str()) {
        return Some(qty);
    }
    let f = match (u.as_str(), p.as_str()) {
        ("g", "kg") | ("ml", "l") => 0.001,
        ("kg", "g") | ("l", "ml") => 1000.0,
        ("dozen", "pc") => 12.0,
        _ => return None,
    };
    Some(qty * f)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn converts() {
        assert_eq!(convert(500.0, Some("g"), "kg"), Some(0.5));
        assert_eq!(convert(2.0, Some("Kilo"), "kg"), Some(2.0));
        assert_eq!(convert(1.0, Some("dozen"), "pc"), Some(12.0));
        assert_eq!(convert(2.0, None, "packet"), Some(2.0));
        assert_eq!(convert(2.0, Some("kg"), "packet"), None);
        assert_eq!(convert(2.0, Some("bottles"), "bottle"), Some(2.0));
    }
}
