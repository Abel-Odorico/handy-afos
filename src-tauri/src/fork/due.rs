//! Turns a deadline as it was said ("sexta", "dia 15", "by Friday") into a
//! date. Small language models get date arithmetic wrong, so summaries keep the
//! words that were said, and this counts from the day of the conversation.

use chrono::{Datelike, Duration, NaiveDate, Weekday};

/// A date without a year this long past is taken to be in the next one.
const LONG_PAST_DAYS: i64 = 90;

/// Lowercase and without the accents of Portuguese.
pub fn fold(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' => 'a',
            'é' | 'ê' => 'e',
            'í' => 'i',
            'ó' | 'ô' | 'õ' => 'o',
            'ú' | 'ü' => 'u',
            'ç' => 'c',
            c => c,
        })
        .collect()
}

/// Words of `text`, folded.
pub fn words(text: &str) -> Vec<String> {
    fold(text)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(String::from)
        .collect()
}

const MONTHS: [&[&str]; 12] = [
    &["janeiro", "jan", "january"],
    &["fevereiro", "fev", "february", "feb"],
    &["marco", "mar", "march"],
    &["abril", "abr", "april", "apr"],
    &["maio", "mai", "may"],
    &["junho", "jun", "june"],
    &["julho", "jul", "july"],
    &["agosto", "ago", "august", "aug"],
    &["setembro", "set", "september", "sep"],
    &["outubro", "out", "october", "oct"],
    &["novembro", "nov", "november"],
    &["dezembro", "dez", "december", "dec"],
];

const WEEKDAYS: [(Weekday, &[&str]); 7] = [
    (Weekday::Mon, &["segunda", "monday"]),
    (Weekday::Tue, &["terca", "tuesday"]),
    (Weekday::Wed, &["quarta", "wednesday"]),
    (Weekday::Thu, &["quinta", "thursday"]),
    (Weekday::Fri, &["sexta", "friday"]),
    (Weekday::Sat, &["sabado", "saturday"]),
    (Weekday::Sun, &["domingo", "sunday"]),
];

/// What may follow a weekday; "segunda versão" is not a Monday.
const AFTER_WEEKDAY: &[&str] = &[
    "feira",
    "que",
    "da",
    "de",
    "dia",
    "a",
    "as",
    "e",
    "no",
    "na",
    "ou",
    "pela",
    "cedo",
    "sem",
    "at",
    "by",
    "or",
    "and",
    "in",
    "morning",
    "afternoon",
    "evening",
    "night",
];

/// The number of a month, by its folded name.
pub fn month(word: &str) -> Option<u32> {
    MONTHS
        .iter()
        .position(|names| names.contains(&word))
        .map(|i| i as u32 + 1)
}

fn number(word: &str) -> Option<u32> {
    const SAID: [&str; 10] = [
        "um", "dois", "tres", "quatro", "cinco", "seis", "sete", "oito", "nove", "dez",
    ];
    match word {
        "uma" | "one" | "a" => return Some(1),
        "duas" | "two" => return Some(2),
        "primeiro" => return Some(1),
        _ => {}
    }
    if let Some(i) = SAID.iter().position(|s| *s == word) {
        return Some(i as u32 + 1);
    }
    let digits = word.trim_end_matches(|c: char| c.is_alphabetic());
    let suffix = &word[digits.len()..];
    if !matches!(suffix, "" | "o" | "st" | "nd" | "rd" | "th") {
        return None;
    }
    digits.parse().ok()
}

/// The last day of the month `ahead` months after `day`'s.
fn month_end(day: NaiveDate, ahead: u32) -> Option<NaiveDate> {
    day.with_day(1)?
        .checked_add_months(chrono::Months::new(ahead + 1))?
        .pred_opt()
}

/// Day and month without a year: the one the conversation means.
fn without_year(day: u32, month: u32, base: NaiveDate) -> Option<NaiveDate> {
    let date = NaiveDate::from_ymd_opt(base.year(), month, day)?;
    if (base - date).num_days() > LONG_PAST_DAYS {
        return NaiveDate::from_ymd_opt(base.year() + 1, month, day);
    }
    Some(date)
}

fn year(word: Option<&str>) -> Option<i32> {
    let y: i32 = word?.parse().ok()?;
    match y {
        2000..=2100 => Some(y),
        20..=99 => Some(2000 + y),
        _ => None,
    }
}

/// The date that starts exactly at the first of `w`.
fn date_at(w: &[&str], base: NaiveDate) -> Option<NaiveDate> {
    let friday = base + Duration::days(4 - i64::from(base.weekday().num_days_from_monday()));
    match w {
        ["hoje" | "today" | "tonight", ..] => return Some(base),
        ["depois", "de", "amanha", ..] => return Some(base + Duration::days(2)),
        ["day", "after", "tomorrow", ..] => return Some(base + Duration::days(2)),
        ["amanha" | "tomorrow", ..] => return Some(base + Duration::days(1)),
        ["semana", "que", "vem", ..]
        | ["proxima", "semana", ..]
        | ["next", "week", ..]
        | ["fim" | "final", "da", "semana", "que", "vem", ..]
        | ["fim" | "final", "da", "proxima", "semana", ..] => {
            return Some(friday + Duration::days(7));
        }
        ["fim" | "final", "de", "semana", ..] => return Some(friday + Duration::days(2)),
        ["fim" | "final", "da", "semana", ..]
        | ["end", "of", "the", "week", ..]
        | ["esta" | "essa" | "this", "semana" | "week", ..] => {
            // Said on a weekend, the week that ends is the next one.
            return Some(friday + Duration::days(if friday < base { 7 } else { 0 }));
        }
        ["fim" | "final", "do", "mes", "que", "vem", ..]
        | ["fim" | "final", "do", "proximo", "mes", ..]
        | ["mes", "que", "vem", ..]
        | ["proximo", "mes", ..]
        | ["next", "month", ..] => return month_end(base, 1),
        ["fim" | "final", "do", "mes", ..]
        | ["end", "of", "the", "month", ..]
        | ["este" | "esse" | "this", "mes" | "month", ..] => return month_end(base, 0),
        [y, m, d, ..] if y.len() == 4 && y.starts_with("20") => {
            if let (Ok(y), Ok(m), Ok(d)) = (y.parse(), m.parse(), d.parse()) {
                return NaiveDate::from_ymd_opt(y, m, d);
            }
        }
        _ => {}
    }
    for (weekday, names) in WEEKDAYS {
        if names.contains(w.first()?) && w.get(1).is_none_or(|n| AFTER_WEEKDAY.contains(n)) {
            // "Sexta, dia 15": the number is more exact.
            if let Some(i) = w.iter().take(4).position(|x| *x == "dia") {
                if let Some(date) = date_at(&w[i..], base) {
                    return Some(date);
                }
            }
            let ahead = (i64::from(weekday.num_days_from_monday())
                - i64::from(base.weekday().num_days_from_monday()))
            .rem_euclid(7);
            return Some(base + Duration::days(if ahead == 0 { 7 } else { ahead }));
        }
    }
    // "em 3 dias", "in two weeks"; "daqui a 3 dias" gets here at its "a".
    if let ["em" | "in" | "a" | "within", n, unit, ..] = w {
        if let Some(n) = number(n) {
            let days = match *unit {
                "dia" | "dias" | "day" | "days" => Some(1),
                "semana" | "semanas" | "week" | "weeks" => Some(7),
                _ => None,
            };
            if let Some(days) = days {
                return base.checked_add_signed(Duration::days(i64::from(n) * days));
            }
        }
    }
    // "January 15", "15 de janeiro", "15 jan 2027".
    if let (Some(m), Some(d)) = (month(w[0]), w.get(1).and_then(|d| number(d))) {
        return match year(w.get(2).copied()) {
            Some(y) => NaiveDate::from_ymd_opt(y, m, d),
            None => without_year(d, m, base),
        };
    }
    let rest = if w[0] == "dia" { &w[1..] } else { w };
    let day = number(rest.first()?).filter(|d| (1..=31).contains(d))?;
    let after: Vec<&str> = rest[1..]
        .iter()
        .copied()
        .filter(|x| !matches!(*x, "de" | "do" | "of"))
        .take(2)
        .collect();
    if let Some(m) = after.first().and_then(|m| month(m)) {
        return match year(after.get(1).copied()) {
            Some(y) => NaiveDate::from_ymd_opt(y, m, day),
            None => without_year(day, m, base),
        };
    }
    if w[0] != "dia" {
        return None;
    }
    // "Dia 15" is the next one there is.
    let mut date = base.with_day(day);
    for ahead in 0..3 {
        if date.is_some_and(|d| d >= base) {
            return date;
        }
        date = base
            .with_day(1)?
            .checked_add_months(chrono::Months::new(ahead + 1))?
            .with_day(day);
    }
    date.filter(|d| *d >= base)
}

/// "15/01", "15/01/2027", "15-1". A second number above 12 is an American
/// date, month first.
fn slashed(text: &str, base: NaiveDate) -> Option<NaiveDate> {
    text.split(|c: char| !(c.is_ascii_digit() || c == '/' || c == '-'))
        .find_map(|chunk| {
            let parts: Vec<&str> = chunk.split(['/', '-']).collect();
            if !(2..=3).contains(&parts.len()) || parts[0].len() > 2 {
                return None;
            }
            let (mut day, mut month): (u32, u32) = (parts[0].parse().ok()?, parts[1].parse().ok()?);
            if month > 12 && day <= 12 {
                (day, month) = (month, day);
            }
            match parts.get(2) {
                Some(y) => NaiveDate::from_ymd_opt(year(Some(y))?, month, day),
                None => without_year(day, month, base),
            }
        })
}

/// Words before a date that make it a deadline. "A ata de sexta" is not one.
const BEFORE: &[&str] = &[
    "ate", "prazo", "para", "pra", "na", "no", "nesta", "neste", "by", "until", "due", "on", "for",
    "before",
];
/// Those that need nothing before them.
const ALONE: &[&str] = &[
    "hoje", "amanha", "today", "tonight", "tomorrow", "em", "in", "within", "next",
];

/// The deadline inside a whole sentence, such as "Ana envia a arte até sexta".
pub fn find(sentence: &str, base: NaiveDate) -> Option<NaiveDate> {
    let in_clause = |clause: &str| {
        let words = words(clause);
        let w: Vec<&str> = words.iter().map(String::as_str).collect();
        (0..w.len()).find_map(|i| {
            let mut before = w[..i]
                .iter()
                .rev()
                .skip_while(|x| matches!(**x, "a" | "o" | "as" | "os" | "the"));
            let deadline = ALONE.contains(&w[i])
                || w[i..].starts_with(&["depois", "de", "amanha"])
                || before
                    .next()
                    .is_some_and(|x| BEFORE.contains(x) || *x == "daqui");
            deadline.then(|| date_at(&w[i..], base)).flatten()
        })
    };
    // "Até 15/01": the words above lose the bar.
    let text = fold(sentence);
    let slashed_date = ["ate ", "prazo", "para ", "by ", "until ", "due "]
        .iter()
        .flat_map(|mark| text.match_indices(mark))
        .filter(|(at, _)| !text[..*at].ends_with(char::is_alphanumeric))
        .find_map(|(at, mark)| {
            let near: Vec<&str> = text[at + mark.len()..].split_whitespace().take(3).collect();
            slashed(&near.join(" "), base)
        });
    slashed_date.or_else(|| in_clause(sentence)).or_else(|| {
        sentence
            .split([',', ';', ':', '.', '(', ')', '!'])
            .find_map(in_clause)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(text: &str) -> NaiveDate {
        text.parse().unwrap()
    }

    #[test]
    fn counts_from_the_day_of_the_conversation() {
        // A Tuesday.
        let base = day("2026-12-22");
        for (said, date) in [
            ("hoje", "2026-12-22"),
            ("amanhã cedo", "2026-12-23"),
            ("depois de amanhã", "2026-12-24"),
            ("sexta", "2026-12-25"),
            ("sexta-feira que vem", "2026-12-25"),
            ("terça", "2026-12-29"),
            ("sexta, dia 8", "2027-01-08"),
            ("sexta, urgente", "2026-12-25"),
            ("Friday", "2026-12-25"),
            ("semana que vem", "2027-01-01"),
            ("fim da semana", "2026-12-25"),
            ("fim de semana", "2026-12-27"),
            ("final do mês", "2026-12-31"),
            ("mês que vem", "2027-01-31"),
            ("em 3 dias", "2026-12-25"),
            ("daqui a duas semanas", "2027-01-05"),
            ("dia 30", "2026-12-30"),
            ("dia 15", "2027-01-15"),
            ("15 de janeiro", "2027-01-15"),
            ("dia 20 de dezembro", "2026-12-20"),
            ("15 de março de 2028", "2028-03-15"),
            ("January 15th", "2027-01-15"),
            ("15/01", "2027-01-15"),
            ("15/1/27", "2027-01-15"),
            ("1/15", "2027-01-15"),
            ("2027-02-03", "2027-02-03"),
        ] {
            let task = format!("Enviar até {said}");
            assert_eq!(find(&task, base), Some(day(date)), "{said}");
        }
        for said in [
            "quando der",
            "logo",
            "depois da reunião",
            "31/02",
            "segunda versão",
            "",
        ] {
            assert_eq!(find(&format!("Enviar até {said}"), base), None, "{said}");
        }
        // The next month that has a 31st.
        assert_eq!(
            find("até dia 31", day("2027-02-10")),
            Some(day("2027-03-31"))
        );
    }

    #[test]
    fn in_a_sentence_only_a_deadline_counts() {
        let base = day("2026-12-22");
        let f = |s| find(s, base);
        assert_eq!(
            f("Ana envia a arte até sexta: urgente"),
            Some(day("2026-12-25"))
        );
        assert_eq!(f("Enviar (prazo: 15/01)"), Some(day("2027-01-15")));
        assert_eq!(f("Send it by Friday"), Some(day("2026-12-25")));
        assert_eq!(
            f("Abel manda o contrato na segunda"),
            Some(day("2026-12-28"))
        );
        assert_eq!(f("Marina paga até o fim do mês"), Some(day("2026-12-31")));
        assert_eq!(
            f("Marina agenda para a semana que vem"),
            Some(day("2027-01-01"))
        );
        assert_eq!(f("Renovar o domínio até o dia 15"), Some(day("2027-01-15")));
        assert_eq!(f("Júlia passa a lista hoje"), Some(day("2026-12-22")));
        assert_eq!(f("Responder daqui a 3 dias"), Some(day("2026-12-25")));
        assert_eq!(f("Revisar a ata de sexta"), None);
        assert_eq!(f("Entrar na segunda versão"), None);
        assert_eq!(f("Convidar até 4 pessoas"), None);
        assert_eq!(f("Contratar 2 pessoas para a equipe"), None);
        assert_eq!(f("Combate sexta"), None);
    }
}
