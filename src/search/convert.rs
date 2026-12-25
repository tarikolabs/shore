//! Questions with a number in them, answered offline (pure): "10 inç cm",
//! "1500 kdv", "1500+%20", and "100 dolar" when the day's rates are here.

use super::fold;
use crate::i18n::Lang;
use crate::widgets::turkey::Rates;

/// An answer as shown, as copied, and what it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub shown: String,
    pub copy: String,
    pub note: String,
}

/// VAT in Turkey when no rate is typed (percent).
const VAT: f64 = 20.0;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Length,
    Mass,
    Heat,
    Volume,
    Area,
    Speed,
    Data,
}

struct Unit {
    /// As shown.
    sign: &'static str,
    kind: Kind,
    /// How many of the kind's base unit one is, and what is added.
    each: f64,
    plus: f64,
    /// What it is typed as, folded.
    names: &'static [&'static str],
    /// What it becomes when nothing is named.
    usual: Option<&'static str>,
}

const fn unit(sign: &'static str, kind: Kind, each: f64, names: &'static [&'static str], usual: Option<&'static str>) -> Unit {
    Unit { sign, kind, each, plus: 0.0, names, usual }
}

const UNITS: &[Unit] = &[
    unit("mm", Kind::Length, 0.001, &["mm", "milimetre"], None),
    unit("cm", Kind::Length, 0.01, &["cm", "santim", "santimetre"], None),
    unit("m", Kind::Length, 1.0, &["m", "metre", "meter", "meters"], None),
    unit("km", Kind::Length, 1000.0, &["km", "kilometre", "kilometer", "kilometers"], None),
    unit("in", Kind::Length, 0.0254, &["in", "inc", "inch", "inches"], Some("cm")),
    unit("ft", Kind::Length, 0.3048, &["ft", "feet", "foot", "fit"], Some("m")),
    unit("yd", Kind::Length, 0.9144, &["yd", "yard", "yarda", "yards"], Some("m")),
    unit("mi", Kind::Length, 1609.344, &["mi", "mil", "mile", "miles"], Some("km")),
    unit("g", Kind::Mass, 0.001, &["g", "gr", "gram", "grams"], None),
    unit("kg", Kind::Mass, 1.0, &["kg", "kilo", "kilogram", "kilograms"], None),
    unit("t", Kind::Mass, 1000.0, &["t", "ton"], None),
    unit("lb", Kind::Mass, 0.453_592_37, &["lb", "lbs", "libre", "pound", "pounds"], Some("kg")),
    unit("oz", Kind::Mass, 0.028_349_523_125, &["oz", "ons", "ounce", "ounces"], Some("g")),
    unit("°C", Kind::Heat, 1.0, &["c", "°c", "celsius", "santigrat"], Some("f")),
    Unit { sign: "°F", kind: Kind::Heat, each: 5.0 / 9.0, plus: -160.0 / 9.0, names: &["f", "°f", "fahrenhayt", "fahrenheit"], usual: Some("c") },
    unit("ml", Kind::Volume, 0.001, &["ml", "mililitre"], None),
    unit("L", Kind::Volume, 1.0, &["l", "lt", "litre", "liter", "liters"], None),
    unit("gal", Kind::Volume, 3.785_411_784, &["gal", "galon", "gallon", "gallons"], Some("l")),
    unit("m²", Kind::Area, 1.0, &["m2", "m²", "metrekare"], None),
    unit("dönüm", Kind::Area, 1000.0, &["donum"], Some("m2")),
    unit("ha", Kind::Area, 10_000.0, &["ha", "hektar", "hectare", "hectares"], Some("donum")),
    unit("acre", Kind::Area, 4046.856_422_4, &["acre", "acres", "akre"], Some("m2")),
    unit("ft²", Kind::Area, 0.092_903_04, &["ft2", "ft²", "sqft"], Some("m2")),
    unit("km/h", Kind::Speed, 1.0, &["km/h", "kmh", "km/sa"], None),
    unit("mph", Kind::Speed, 1.609_344, &["mph"], Some("km/h")),
    unit("knot", Kind::Speed, 1.852, &["knot", "knots", "kt"], Some("km/h")),
    unit("KB", Kind::Data, 1.0 / 1024.0, &["kb"], None),
    unit("MB", Kind::Data, 1.0, &["mb"], None),
    unit("GB", Kind::Data, 1024.0, &["gb"], Some("mb")),
    unit("TB", Kind::Data, 1024.0 * 1024.0, &["tb"], Some("gb")),
];

fn unit_of(word: &str) -> Option<&'static Unit> {
    UNITS.iter().find(|u| u.names.contains(&word))
}

/// Numbers as Turks write them ("1.250,50") in the usual way ("1250.50").
/// Anything that could be a date or a version stays as it is.
pub fn plain_numbers(text: &str, lang: Lang) -> String {
    if lang != Lang::Tr {
        return text.into();
    }
    let part = |c: char| c.is_ascii_digit() || c == '.' || c == ',';
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(part) {
        out.push_str(&rest[..at]);
        let end = rest[at..].find(|c| !part(c)).map_or(rest.len(), |n| at + n);
        out.push_str(&plain(&rest[at..end]));
        rest = &rest[end..];
    }
    out + rest
}

fn plain(n: &str) -> String {
    let digits = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
    let grouped = |s: &str| {
        let mut groups = s.split('.');
        let first = groups.next().unwrap_or("");
        digits(first) && first.len() <= 3 && !first.starts_with('0') && groups.all(|g| g.len() == 3 && digits(g))
    };
    match n.split_once(',') {
        Some((whole, part)) if digits(part) && (digits(whole) || grouped(whole)) => format!("{}.{part}", whole.replace('.', "")),
        None if n.contains('.') && grouped(n) => n.replace('.', ""),
        _ => n.into(),
    }
}

/// `v` with at most `places` after the point, and no needless zeros.
fn cut(v: f64, places: usize) -> String {
    let s = format!("{v:.places$}");
    let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.') } else { &s };
    if s == "-0" { "0".into() } else { s.into() }
}

/// A number written by us as it is read in `lang`; `groups` parts thousands.
pub fn local(n: &str, lang: Lang, groups: bool) -> String {
    if lang != Lang::Tr || n.contains('e') {
        return n.into();
    }
    let (sign, n) = n.strip_prefix('-').map_or(("", n), |n| ("-", n));
    let (whole, part) = n.split_once('.').unwrap_or((n, ""));
    let mut out = String::from(sign);
    for (i, c) in whole.chars().enumerate() {
        if groups && i > 0 && (whole.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    if !part.is_empty() {
        out.push(',');
        out.push_str(part);
    }
    out
}

fn answer(v: f64, places: usize, sign: &str, note: String, lang: Lang) -> Option<Answer> {
    if !v.is_finite() || v.abs() >= 1e15 {
        return None;
    }
    let n = cut(v, places);
    let gap = if sign.is_empty() { "" } else { " " };
    Some(Answer { shown: format!("= {}{gap}{sign}", local(&n, lang, true)), copy: local(&n, lang, false), note })
}

/// The number at the start of `s`, and what follows it.
fn number(s: &str) -> Option<(f64, &str)> {
    let end = s.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(s.len());
    let v: f64 = s[..end].parse().ok()?;
    (v.is_finite()).then_some((v, s[end..].trim()))
}

/// The answer to `query`, if it asks for one of these.
pub fn ask(query: &str, rates: Option<&Rates>, lang: Lang) -> Option<Answer> {
    let q = plain_numbers(&fold(query.trim()), lang);
    percent(&q, lang).or_else(|| money(&q, rates, lang)).or_else(|| units(&q, lang))
}

/// "1500+%20", "1500 - 20%", "1500 kdv", "1800 kdv haric", "1500 kdv 10".
fn percent(q: &str, lang: Lang) -> Option<Answer> {
    let (v, rest) = number(q)?;
    let sign = rest.chars().next()?;
    if matches!(sign, '+' | '-') {
        let rest = rest[1..].trim();
        let bare = rest.strip_prefix('%').or_else(|| rest.strip_suffix('%'))?.trim();
        let p: f64 = bare.parse().ok()?;
        let by = if sign == '+' { 1.0 + p / 100.0 } else { 1.0 - p / 100.0 };
        return answer(v * by, 2, "", String::new(), lang);
    }
    let words: Vec<&str> = rest.split_whitespace().collect();
    if lang != Lang::Tr || !words.contains(&"kdv") {
        return None;
    }
    let (mut rate, mut without) = (VAT, false);
    for w in words {
        match w {
            "kdv" | "dahil" | "arti" => {}
            "haric" | "haricsiz" | "cikar" => without = true,
            w => rate = w.trim_matches('%').parse().ok().filter(|r| (0.0..=100.0).contains(r))?,
        }
    }
    let by = 1.0 + rate / 100.0;
    let note = format!("{} (%{})", if without { "KDV hariç" } else { "KDV dahil" }, cut(rate, 2));
    answer(if without { v / by } else { v * by }, 2, "₺", note, lang)
}

#[derive(Clone, Copy, PartialEq)]
enum Coin {
    Lira,
    Dollar,
    Euro,
}

fn coin(word: &str) -> Option<Coin> {
    Some(match word {
        "tl" | "₺" | "try" | "lira" => Coin::Lira,
        "$" | "usd" | "dolar" | "dollar" | "dollars" => Coin::Dollar,
        "€" | "eur" | "euro" | "avro" => Coin::Euro,
        _ => return None,
    })
}

/// Words between the number's unit and the one asked for.
fn asks(word: &str) -> bool {
    matches!(word, "kac" | "kaca" | "to" | "=" | "->" | "eder" | "ne" | "kadar" | "olarak")
}

fn money(q: &str, rates: Option<&Rates>, lang: Lang) -> Option<Answer> {
    let rates = rates?;
    let (first, q) = match q.chars().next().filter(|c| matches!(c, '$' | '€' | '₺')) {
        Some(c) => (coin(&c.to_string()), &q[c.len_utf8()..]),
        None => (None, q),
    };
    let (v, rest) = number(q.trim())?;
    let mut coins = rest.split_whitespace().filter(|w| !asks(w)).map(coin);
    let from = match first {
        Some(c) => c,
        None => coins.next()??,
    };
    let to = match coins.next() {
        Some(c) => c?,
        // Lira alone may be anything.
        None if from == Coin::Lira => return None,
        None => Coin::Lira,
    };
    if from == to || coins.next().is_some() {
        return None;
    }
    let lira = |c| match c {
        Coin::Lira => 1.0,
        Coin::Dollar => f64::from(rates.usd),
        Coin::Euro => f64::from(rates.eur),
    };
    let sign = match to {
        Coin::Lira => "₺",
        Coin::Dollar => "$",
        Coin::Euro => "€",
    };
    answer(v * lira(from) / lira(to), 2, sign, crate::i18n::trf("Central bank, {}", &[&rates.day]), lang)
}

fn units(q: &str, lang: Lang) -> Option<Answer> {
    let (minus, q) = q.strip_prefix('-').map_or((1.0, q), |q| (-1.0, q));
    let (v, rest) = number(q)?;
    let v = v * minus;
    let mut words = rest.split_whitespace().filter(|w| !asks(w));
    let from = unit_of(words.next()?)?;
    let to = match words.next() {
        Some(w) => unit_of(w)?,
        None => unit_of(from.usual?)?,
    };
    if words.next().is_some() || from.kind != to.kind || from.sign == to.sign || (v < 0.0 && from.kind != Kind::Heat) {
        return None;
    }
    let v = (v * from.each + from.plus - to.plus) / to.each;
    // Small ones need more places to say anything.
    let places = if v.abs() >= 1.0 || v == 0.0 { 2 } else { 5 };
    answer(v, places, to.sign, String::new(), lang)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rates() -> Rates {
        Rates { day: "22.12".into(), usd: 50.0, eur: 60.0 }
    }

    fn turkish(q: &str) -> Option<String> {
        ask(q, Some(&rates()), Lang::Tr).map(|a| a.shown)
    }

    #[test]
    fn numbers_are_read_as_turks_write_them() {
        let p = |t| plain_numbers(t, Lang::Tr);
        assert_eq!(p("1.250,50 + 3,5"), "1250.50 + 3.5");
        assert_eq!(p("1.250*2"), "1250*2");
        assert_eq!(p("0.125*2"), "0.125*2");
        assert_eq!(p("1.5*2"), "1.5*2");
        assert_eq!(p("22.12.2026"), "22.12.2026", "a date");
        assert_eq!(p("a,b 1,2,3"), "a,b 1,2,3", "a list");
        assert_eq!(plain_numbers("1.250", Lang::En), "1.250");
    }

    #[test]
    fn answers_are_written_as_turks_read_them() {
        assert_eq!(local("1234567.5", Lang::Tr, true), "1.234.567,5");
        assert_eq!(local("-1234", Lang::Tr, true), "-1.234");
        assert_eq!(local("1234.5", Lang::Tr, false), "1234,5");
        assert_eq!(local("1234.5", Lang::En, true), "1234.5");
        assert_eq!(local("1e-12", Lang::Tr, true), "1e-12");
    }

    #[test]
    fn units_become_what_was_asked_or_what_is_usual() {
        assert_eq!(turkish("10 inç cm").as_deref(), Some("= 25,4 cm"));
        assert_eq!(turkish("10 inç kaç cm").as_deref(), Some("= 25,4 cm"));
        assert_eq!(turkish("55 inç").as_deref(), Some("= 139,7 cm"));
        assert_eq!(turkish("100 f").as_deref(), Some("= 37,78 °C"));
        assert_eq!(turkish("-40 c f").as_deref(), Some("= -40 °F"));
        assert_eq!(turkish("3 dönüm").as_deref(), Some("= 3.000 m²"));
        assert_eq!(turkish("5 kg lb").as_deref(), Some("= 11,02 lb"));
        assert_eq!(ask("5 miles to km", None, Lang::En).unwrap().shown, "= 8.05 km");
    }

    #[test]
    fn what_is_no_question_gets_no_answer() {
        for q in ["10 m", "5 g", "10 kg km", "42", "rapor 10", "10 rapor", "2024 rapor", "-5 kg lb", "10 cm cm", "", "1 mil km rapor", "100 tl", "100 dolar dolar"] {
            assert_eq!(turkish(q), None, "{q}");
        }
    }

    #[test]
    fn money_needs_the_days_rates() {
        assert_eq!(turkish("100 dolar").as_deref(), Some("= 5.000 ₺"));
        assert_eq!(turkish("$100").as_deref(), Some("= 5.000 ₺"));
        assert_eq!(turkish("1.500 euro kaç tl").as_deref(), Some("= 90.000 ₺"));
        assert_eq!(turkish("1000 tl dolar").as_deref(), Some("= 20 $"));
        assert_eq!(turkish("50 euro usd").as_deref(), Some("= 60 $"));
        assert_eq!(ask("100 dolar", None, Lang::Tr), None);
    }

    #[test]
    fn a_percentage_is_added_to_the_sum_and_vat_is_known() {
        assert_eq!(turkish("1500+%20").as_deref(), Some("= 1.800"));
        assert_eq!(turkish("1500 - 10%").as_deref(), Some("= 1.350"));
        assert_eq!(turkish("1.500 kdv").as_deref(), Some("= 1.800 ₺"));
        assert_eq!(turkish("1800 KDV hariç").as_deref(), Some("= 1.500 ₺"));
        assert_eq!(turkish("1000 kdv 10").as_deref(), Some("= 1.100 ₺"));
        assert_eq!(turkish("1000 %1 kdv").as_deref(), Some("= 1.010 ₺"));
        assert_eq!(turkish("1000 kdv raporu"), None);
        assert_eq!(turkish("100+20%*3"), None);
        assert_eq!(ask("1500+%20", None, Lang::Tr).unwrap().copy, "1800");
    }
}
