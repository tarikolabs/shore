//! Numbers with check digits in a ready text: IBANs, Turkish identity and
//! tax numbers. Worked out here, never sent or logged. It says only that a
//! number is written right, not that it exists.

/// Whether the number in a text is written right; `None` when there is
/// none. `name` is what the text is called: ten or eleven digits may also be
/// a phone's, so those are only called wrong when the name says what they are.
pub fn check(name: &str, text: &str) -> Option<bool> {
    let name = crate::search::fold(name);
    let words: Vec<&str> = name.split(|c: char| !c.is_alphanumeric()).collect();
    let tax = words.iter().any(|w| w.starts_with("vergi") || *w == "vkn" || *w == "tax");
    let identity = words.iter().any(|w| w.starts_with("kimlik") || *w == "tckn" || *w == "tc" || *w == "identity");
    let mut said = None;
    for line in text.lines() {
        // After "IBAN:" or the like.
        let number = line.rsplit(':').next().unwrap_or(line);
        let bare: String = number.chars().filter(|c| !c.is_whitespace() && *c != '-').collect();
        let ok = match one(&bare, tax, identity) {
            Some(ok) => ok,
            None => continue,
        };
        // One wrong number is enough.
        said = Some(said.unwrap_or(true) && ok);
    }
    said
}

fn one(s: &str, tax: bool, identity: bool) -> Option<bool> {
    if !s.is_ascii() {
        return None;
    }
    let b = s.as_bytes();
    if b.len() >= 15 && b[..2].iter().all(u8::is_ascii_alphabetic) && b[2..4].iter().all(u8::is_ascii_digit) && b.iter().all(u8::is_ascii_alphanumeric) {
        return Some(iban(b));
    }
    if !b.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let d: Vec<u32> = b.iter().map(|c| u32::from(c - b'0')).collect();
    match d.len() {
        // A phone's begins with 0: an identity number never does.
        11 => (identity || identity_number(&d)).then(|| identity_number(&d)),
        10 if tax => Some(tax_number(&d)),
        _ if d.len() > 5 && d.len() < 14 && (identity || tax) => Some(false),
        _ => None,
    }
}

/// ISO 13616: moved to the end, letters as numbers, 97 leaves 1.
fn iban(b: &[u8]) -> bool {
    let turkish = b[..2].eq_ignore_ascii_case(b"TR");
    if b.len() > 34 || (turkish && b.len() != 26) {
        return false;
    }
    let rest = b[4..].iter().chain(&b[..4]).fold(0u32, |r, c| match c {
        b'0'..=b'9' => (r * 10 + u32::from(c - b'0')) % 97,
        c => (r * 100 + u32::from(c.to_ascii_uppercase() - b'A') + 10) % 97,
    });
    rest == 1
}

fn identity_number(d: &[u32]) -> bool {
    let odd: u32 = d[..9].iter().step_by(2).sum();
    let even: u32 = d[1..8].iter().step_by(2).sum();
    d[0] != 0 && d[9] == (odd * 7 + 90 - even) % 10 && d[10] == d[..10].iter().sum::<u32>() % 10
}

fn tax_number(d: &[u32]) -> bool {
    let sum: u32 = (0..9u32)
        .map(|i| {
            let t = (d[i as usize] + 9 - i) % 10;
            let v = t * (1 << (9 - i)) % 9;
            if t != 0 && v == 0 { 9 } else { v }
        })
        .sum();
    d[9] == (10 - sum % 10) % 10
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_iban_is_checked_by_its_digits() {
        // The registry's own examples.
        assert_eq!(check("", "TR33 0006 1005 1978 6457 8413 26"), Some(true));
        assert_eq!(check("Şirket", "IBAN: TR330006100519786457841326\nÖrnek A.Ş."), Some(true));
        assert_eq!(check("", "DE89 3704 0044 0532 0130 00"), Some(true));
        assert_eq!(check("", "TR33 0006 1005 1978 6457 8413 62"), Some(false), "two digits changed places");
        assert_eq!(check("", "TR33 0006 1005 1978 6457 8413"), Some(false), "too short");
    }

    #[test]
    fn identity_and_tax_numbers_are_told_from_phones() {
        // Made up; only their check digits fit.
        assert_eq!(check("", "10000000146"), Some(true));
        assert_eq!(check("TC Kimlik", "10000000147"), Some(false));
        assert_eq!(check("Telefon", "05321234567"), None);
        assert_eq!(check("Telefon", "5321234567"), None);
        assert_eq!(check("Vergi numarası", "1234567890"), Some(true));
        assert_eq!(check("Vergi numarası", "1234567891"), Some(false));
        assert_eq!(check("Vergi no", "123456789"), Some(false), "a digit is missing");
        assert_eq!(check("İmza", "Saygılarımla\nÖrnek Kişi"), None);
    }
}
