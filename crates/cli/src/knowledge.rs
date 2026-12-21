//! General-knowledge answers for the English layer.
//!
//! Everything here is deterministic: small built-in tables answer
//! common everyday questions — country capitals, chemical elements,
//! planet/superlative facts, short science definitions, "who/when"
//! history questions, acronyms, unit conversions, simple
//! translations, counting facts, and a few playful commands
//! (joke, coin flip, dice roll, magic 8-ball).
//!
//! `answer_general` receives already-lowercased text (with any
//! trailing `?` stripped by the caller) and returns `None` when the
//! question is outside the tables, so the caller can fall through
//! to the math handlers and finally the honest fallback.
//!
//! Extending coverage = adding rows to the tables below. Keep
//! trigger phrases specific so math questions keep priority.
//! Unknown questions return `None` here and end at the honest
//! fallback in english.rs — never guess.

/// Answer a general-knowledge question, if one of the tables matches.
pub fn answer_general(lower: &str) -> Option<String> {
    if let Some(a) = playful_answer(lower) {
        return Some(a);
    }
    if let Some(a) = capital_answer(lower) {
        return Some(a);
    }
    if let Some(a) = element_answer(lower) {
        return Some(a);
    }
    if let Some(a) = translation_answer(lower) {
        return Some(a);
    }
    if let Some(a) = acronym_answer(lower) {
        return Some(a);
    }
    if let Some(a) = conversion_answer(lower) {
        return Some(a);
    }
    if let Some(a) = count_answer(lower) {
        return Some(a);
    }
    if let Some(a) = phrase_fact_answer(lower) {
        return Some(a);
    }
    if let Some(a) = currency_answer(lower) {
        return Some(a);
    }
    if let Some(a) = language_answer(lower) {
        return Some(a);
    }
    if let Some(a) = constants_answer(lower) {
        return Some(a);
    }
    definition_answer(lower)
}

// ---------------------------------------------------------------------------
// Small text helpers
// ---------------------------------------------------------------------------

fn words_of(s: &str) -> Vec<&str> {
    s.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect()
}

fn has_word(words: &[&str], w: &str) -> bool {
    words.iter().any(|x| *x == w)
}

/// Does `haystack` contain the word sequence `needle` contiguously?
fn contains_seq(haystack: &[&str], needle: &[&str]) -> bool {
    !needle.is_empty()
        && haystack
            .windows(needle.len())
            .any(|win| win == needle)
}

fn title_case(s: &str) -> String {
    s.split(' ')
        .map(|w| {
            let mut cs = w.chars();
            match cs.next() {
                Some(f) => f.to_uppercase().collect::<String>() + cs.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Tiny std-only PRNG seed (system time + pid, xorshift-mixed).
fn rand_below(n: u64) -> u64 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let mut x = nanos ^ (std::process::id() as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    x % n
}

// ---------------------------------------------------------------------------
// Playful commands: joke, coin flip, dice, magic 8-ball
// ---------------------------------------------------------------------------

const JOKES: &[&str] = &[
    "Why don't scientists trust atoms? Because they make up everything!",
    "Why did the scarecrow win an award? Because he was outstanding in his field!",
    "What do you call a fish without eyes? A fsh.",
    "Why don't skeletons fight each other? They don't have the guts.",
    "What do you call cheese that isn't yours? Nacho cheese.",
    "Why did the math book look sad? Because it had too many problems.",
    "How do you make a tissue dance? Put a little boogie in it.",
    "Why did the bicycle fall over? It was two-tired.",
    "What do you call a bear with no teeth? A gummy bear.",
    "Why did the robot go on vacation? It needed to recharge its batteries.",
];

const EIGHT_BALL: &[&str] = &[
    "It is certain.",
    "Yes, definitely.",
    "Without a doubt.",
    "Signs point to yes.",
    "Most likely.",
    "Outlook good.",
    "Yes.",
    "Don't count on it.",
    "My reply is no.",
    "Very doubtful.",
    "Concentrate and ask again.",
    "Better not tell you now.",
];

fn playful_answer(lower: &str) -> Option<String> {
    if lower.contains("joke")
        || lower.contains("make me laugh")
        || lower.contains("say something funny")
    {
        let joke = JOKES[rand_below(JOKES.len() as u64) as usize];
        return Some(joke.to_string());
    }
    if lower.contains("flip a coin") || lower.contains("coin flip") || lower.contains("heads or tails") {
        let side = if rand_below(2) == 0 { "Heads" } else { "Tails" };
        return Some(format!("Flipping a coin... it's {side}!"));
    }
    if lower.contains("roll a die")
        || lower.contains("roll the die")
        || lower.contains("roll dice")
        || lower.contains("roll a dice")
    {
        let n = rand_below(6) + 1;
        return Some(format!("You rolled a {n}."));
    }
    if lower.contains("should i") || lower.contains("will i") {
        let a = EIGHT_BALL[rand_below(EIGHT_BALL.len() as u64) as usize];
        return Some(format!("The magic 8-ball says: {a}"));
    }
    None
}

// ---------------------------------------------------------------------------
// Country capitals: "what is the capital of Norway?"
// (Multi-word countries are listed first so they win the scan.)
// ---------------------------------------------------------------------------

const CAPITALS: &[(&str, &str)] = &[
    ("united states of america", "Washington, D.C."),
    ("united states", "Washington, D.C."),
    ("united kingdom", "London"),
    ("great britain", "London"),
    ("south korea", "Seoul"),
    ("north korea", "Pyongyang"),
    ("south africa", "Pretoria (South Africa has three capitals: Pretoria, Cape Town, and Bloemfontein)"),
    ("new zealand", "Wellington"),
    ("sri lanka", "Colombo"),
    ("saudi arabia", "Riyadh"),
    ("czech republic", "Prague"),
    ("czechia", "Prague"),
    ("papua new guinea", "Port Moresby"),
    ("dominican republic", "Santo Domingo"),
    ("el salvador", "San Salvador"),
    ("costa rica", "San José"),
    ("puerto rico", "San Juan"),
    ("south sudan", "Juba"),
    ("democratic republic of the congo", "Kinshasa"),
    ("republic of the congo", "Brazzaville"),
    ("bosnia and herzegovina", "Sarajevo"),
    ("trinidad and tobago", "Port of Spain"),
    ("bangladesh", "Dhaka"),
    ("france", "Paris"),
    ("japan", "Tokyo"),
    ("australia", "Canberra"),
    ("canada", "Ottawa"),
    ("brazil", "Brasília"),
    ("india", "New Delhi"),
    ("pakistan", "Islamabad"),
    ("china", "Beijing"),
    ("germany", "Berlin"),
    ("italy", "Rome"),
    ("spain", "Madrid"),
    ("russia", "Moscow"),
    ("egypt", "Cairo"),
    ("nigeria", "Abuja"),
    ("mexico", "Mexico City"),
    ("argentina", "Buenos Aires"),
    ("england", "London"),
    ("norway", "Oslo"),
    ("sweden", "Stockholm"),
    ("finland", "Helsinki"),
    ("denmark", "Copenhagen"),
    ("iceland", "Reykjavik"),
    ("ireland", "Dublin"),
    ("portugal", "Lisbon"),
    ("netherlands", "Amsterdam"),
    ("belgium", "Brussels"),
    ("switzerland", "Bern"),
    ("austria", "Vienna"),
    ("poland", "Warsaw"),
    ("slovakia", "Bratislava"),
    ("hungary", "Budapest"),
    ("greece", "Athens"),
    ("turkey", "Ankara"),
    ("ukraine", "Kyiv"),
    ("romania", "Bucharest"),
    ("bulgaria", "Sofia"),
    ("croatia", "Zagreb"),
    ("serbia", "Belgrade"),
    ("slovenia", "Ljubljana"),
    ("estonia", "Tallinn"),
    ("latvia", "Riga"),
    ("lithuania", "Vilnius"),
    ("belarus", "Minsk"),
    ("georgia", "Tbilisi"),
    ("armenia", "Yerevan"),
    ("azerbaijan", "Baku"),
    ("kazakhstan", "Astana"),
    ("uzbekistan", "Tashkent"),
    ("afghanistan", "Kabul"),
    ("iran", "Tehran"),
    ("iraq", "Baghdad"),
    ("yemen", "Sanaa"),
    ("oman", "Muscat"),
    ("jordan", "Amman"),
    ("lebanon", "Beirut"),
    ("syria", "Damascus"),
    ("qatar", "Doha"),
    ("kuwait", "Kuwait City"),
    ("bahrain", "Manama"),
    ("nepal", "Kathmandu"),
    ("myanmar", "Naypyidaw"),
    ("thailand", "Bangkok"),
    ("vietnam", "Hanoi"),
    ("malaysia", "Kuala Lumpur"),
    ("singapore", "Singapore"),
    ("indonesia", "Jakarta"),
    ("philippines", "Manila"),
    ("mongolia", "Ulaanbaatar"),
    ("cambodia", "Phnom Penh"),
    ("laos", "Vientiane"),
    ("brunei", "Bandar Seri Begawan"),
    ("bhutan", "Thimphu"),
    ("taiwan", "Taipei"),
    ("fiji", "Suva"),
    ("chile", "Santiago"),
    ("peru", "Lima"),
    ("colombia", "Bogotá"),
    ("venezuela", "Caracas"),
    ("ecuador", "Quito"),
    ("bolivia", "Sucre"),
    ("paraguay", "Asunción"),
    ("uruguay", "Montevideo"),
    ("cuba", "Havana"),
    ("jamaica", "Kingston"),
    ("haiti", "Port-au-Prince"),
    ("panama", "Panama City"),
    ("guatemala", "Guatemala City"),
    ("honduras", "Tegucigalpa"),
    ("nicaragua", "Managua"),
    ("kenya", "Nairobi"),
    ("ethiopia", "Addis Ababa"),
    ("ghana", "Accra"),
    ("senegal", "Dakar"),
    ("mali", "Bamako"),
    ("algeria", "Algiers"),
    ("morocco", "Rabat"),
    ("tunisia", "Tunis"),
    ("libya", "Tripoli"),
    ("sudan", "Khartoum"),
    ("angola", "Luanda"),
    ("zambia", "Lusaka"),
    ("zimbabwe", "Harare"),
    ("mozambique", "Maputo"),
    ("madagascar", "Antananarivo"),
    ("tanzania", "Dodoma"),
    ("uganda", "Kampala"),
    ("rwanda", "Kigali"),
    ("somalia", "Mogadishu"),
    ("montenegro", "Podgorica"),
    ("albania", "Tirana"),
    ("luxembourg", "Luxembourg"),
    ("malta", "Valletta"),
    ("cyprus", "Nicosia"),
];

fn capital_answer(lower: &str) -> Option<String> {
    if !lower.contains("capital") {
        return None;
    }
    let words = words_of(lower);
    for &(country, capital) in CAPITALS {
        let key: Vec<&str> = country.split(' ').collect();
        if contains_seq(&words, &key) {
            return Some(format!(
                "The capital of {} is {}.",
                title_case(country),
                capital
            ));
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Chemical elements: symbol and atomic number
// ---------------------------------------------------------------------------

const ELEMENTS: &[(&str, &str, u32, f64)] = &[
    ("hydrogen", "H", 1, 1.008),
    ("helium", "He", 2, 4.003),
    ("lithium", "Li", 3, 6.94),
    ("beryllium", "Be", 4, 9.012),
    ("boron", "B", 5, 10.81),
    ("carbon", "C", 6, 12.011),
    ("nitrogen", "N", 7, 14.007),
    ("oxygen", "O", 8, 15.999),
    ("fluorine", "F", 9, 18.998),
    ("neon", "Ne", 10, 20.180),
    ("sodium", "Na", 11, 22.990),
    ("magnesium", "Mg", 12, 24.305),
    ("aluminium", "Al", 13, 26.982),
    ("aluminum", "Al", 13, 26.982),
    ("silicon", "Si", 14, 28.085),
    ("phosphorus", "P", 15, 30.974),
    ("sulfur", "S", 16, 32.06),
    ("sulphur", "S", 16, 32.06),
    ("chlorine", "Cl", 17, 35.45),
    ("argon", "Ar", 18, 39.948),
    ("potassium", "K", 19, 39.098),
    ("calcium", "Ca", 20, 40.078),
    ("iron", "Fe", 26, 55.845),
    ("nickel", "Ni", 28, 58.693),
    ("copper", "Cu", 29, 63.546),
    ("zinc", "Zn", 30, 65.38),
    ("silver", "Ag", 47, 107.868),
    ("tin", "Sn", 50, 118.71),
    ("iodine", "I", 53, 126.904),
    ("gold", "Au", 79, 196.967),
    ("mercury", "Hg", 80, 200.592),
    ("lead", "Pb", 82, 207.2),
    ("uranium", "U", 92, 238.029),
];

fn element_answer(lower: &str) -> Option<String> {
    let words = words_of(lower);
    let by_name = |w: &str| ELEMENTS.iter().find(|(n, _, _, _)| *n == w);

    if lower.contains("atomic mass") || lower.contains("molar mass") {
        for w in &words {
            if let Some((name, sym, _, mass)) = by_name(w) {
                return Some(format!(
                    "The atomic mass of {} ({}) is about {} u.",
                    title_case(name),
                    sym,
                    mass
                ));
            }
        }
        return None;
    }

    if lower.contains("atomic number") {
        for w in &words {
            if let Some((name, sym, num, _)) = by_name(w) {
                return Some(format!(
                    "The atomic number of {} is {} (symbol {}).",
                    title_case(name),
                    num,
                    sym
                ));
            }
        }
        return None;
    }

    // "symbol for gold" (by name) or "what element is Au" (by symbol).
    if lower.contains("symbol") || has_word(&words, "element") {
        // Name match wins.
        for w in &words {
            if let Some((name, sym, num, _)) = by_name(w) {
                return Some(format!(
                    "The chemical symbol for {} is {} (atomic number {}).",
                    title_case(name),
                    sym,
                    num
                ));
            }
        }
        // "what element is Au?" style — symbol match, guarded
        // against ordinary short words.
        const STOP: &[&str] = &[
            "a", "an", "the", "is", "in", "on", "of", "to", "do", "you", "what", "element",
            "symbol", "chemical", "for", "has",
        ];
        if has_word(&words, "element") {
            for w in &words {
                if STOP.contains(w) {
                    continue;
                }
                if let Some((name, sym, num, _)) =
                    ELEMENTS.iter().find(|(_, s, _, _)| s.to_lowercase() == *w)
                {
                    return Some(format!(
                        "{} is the symbol for {} (atomic number {}).",
                        sym,
                        title_case(name),
                        num
                    ));
                }
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Simple translations: "how do you say hello in Spanish?"
// ---------------------------------------------------------------------------

const LANGUAGES: &[&str] = &[
    "spanish", "french", "german", "italian", "portuguese", "japanese", "chinese",
    "mandarin", "korean", "hindi", "arabic",
];

fn translation_for(lang: &str, phrase: &str) -> Option<&'static str> {
    Some(match (lang, phrase) {
        ("spanish", "hello") => "hola",
        ("spanish", "thank you") => "gracias",
        ("spanish", "goodbye") => "adiós",
        ("spanish", "yes") => "sí",
        ("spanish", "no") => "no",
        ("french", "hello") => "bonjour",
        ("french", "thank you") => "merci",
        ("french", "goodbye") => "au revoir",
        ("french", "yes") => "oui",
        ("french", "no") => "non",
        ("german", "hello") => "hallo",
        ("german", "thank you") => "danke",
        ("german", "goodbye") => "auf Wiedersehen",
        ("german", "yes") => "ja",
        ("german", "no") => "nein",
        ("italian", "hello") => "ciao",
        ("italian", "thank you") => "grazie",
        ("italian", "goodbye") => "arrivederci",
        ("italian", "yes") => "sì",
        ("italian", "no") => "no",
        ("portuguese", "hello") => "olá",
        ("portuguese", "thank you") => "obrigado",
        ("portuguese", "goodbye") => "adeus",
        ("portuguese", "yes") => "sim",
        ("portuguese", "no") => "não",
        ("japanese", "hello") => "konnichiwa",
        ("japanese", "thank you") => "arigatō",
        ("japanese", "goodbye") => "sayōnara",
        ("japanese", "yes") => "hai",
        ("japanese", "no") => "iie",
        ("chinese" | "mandarin", "hello") => "nǐ hǎo",
        ("chinese" | "mandarin", "thank you") => "xièxie",
        ("chinese" | "mandarin", "goodbye") => "zàijiàn",
        ("chinese" | "mandarin", "yes") => "shì",
        ("chinese" | "mandarin", "no") => "bù",
        ("korean", "hello") => "annyeonghaseyo",
        ("korean", "thank you") => "gamsahamnida",
        ("korean", "goodbye") => "annyeong",
        ("korean", "yes") => "ne",
        ("korean", "no") => "aniyo",
        ("hindi", "hello") => "namaste",
        ("hindi", "thank you") => "dhanyavaad",
        ("hindi", "goodbye") => "alvida",
        ("hindi", "yes") => "haan",
        ("hindi", "no") => "nahi",
        ("arabic", "hello") => "marhaban",
        ("arabic", "thank you") => "shukran",
        ("arabic", "goodbye") => "ma'a assalama",
        ("arabic", "yes") => "na'am",
        ("arabic", "no") => "la",
        _ => return None,
    })
}

fn translation_answer(lower: &str) -> Option<String> {
    let words = words_of(lower);
    if !has_word(&words, "say") && !lower.contains("translate") {
        return None;
    }
    let lang = LANGUAGES.iter().find(|l| has_word(&words, l))?;
    let phrase = if lower.contains("thank you") {
        "thank you"
    } else if has_word(&words, "goodbye") || has_word(&words, "bye") {
        "goodbye"
    } else if has_word(&words, "hello") || has_word(&words, "hi") {
        "hello"
    } else if has_word(&words, "yes") {
        "yes"
    } else if has_word(&words, "no") {
        "no"
    } else {
        return None;
    };
    let reply = translation_for(lang, phrase)?;
    Some(format!(
        "\"{}\" in {} is \"{}\".",
        title_case(phrase),
        title_case(lang),
        reply
    ))
}

// ---------------------------------------------------------------------------
// Acronyms: "what does NASA stand for?"
// ---------------------------------------------------------------------------

const ACRONYMS: &[(&str, &str)] = &[
    ("nasa", "National Aeronautics and Space Administration"),
    ("usa", "United States of America"),
    ("dna", "deoxyribonucleic acid"),
    ("html", "HyperText Markup Language"),
    ("http", "HyperText Transfer Protocol"),
    ("cpu", "central processing unit"),
    ("ram", "random-access memory"),
    ("gps", "Global Positioning System"),
    ("usb", "Universal Serial Bus"),
    ("ufo", "unidentified flying object"),
    ("radar", "radio detection and ranging"),
    ("laser", "light amplification by stimulated emission of radiation"),
    ("scuba", "self-contained underwater breathing apparatus"),
    ("www", "World Wide Web"),
    ("ai", "artificial intelligence"),
];

fn acronym_answer(lower: &str) -> Option<String> {
    if !lower.contains("stand for") && !lower.contains("means") && !lower.contains("mean") {
        return None;
    }
    let words = words_of(lower);
    for &(abbr,expansion) in ACRONYMS {
        if has_word(&words, abbr) {
            return Some(format!(
                "{} stands for {}.",
                abbr.to_uppercase(),
                expansion
            ));
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Unit conversions: "how many kilometres in a mile?"
// ---------------------------------------------------------------------------

const CONVERSIONS: &[(&[&str], &[&str], &str)] = &[
    (
        &["miles", "mile"],
        &["kilometers", "kilometres", "kilometer", "kilometre", "km"],
        "There are about 1.609 kilometres in a mile.",
    ),
    (
        &["kilometers", "kilometres", "kilometer", "kilometre", "km"],
        &["miles", "mile"],
        "1 kilometre is about 0.621 miles.",
    ),
    (
        &["meters", "metres", "meter", "metre"],
        &["feet", "foot"],
        "1 metre is about 3.28 feet.",
    ),
    (
        &["feet", "foot"],
        &["meters", "metres", "meter", "metre"],
        "1 foot is exactly 0.3048 metres.",
    ),
    (
        &["inches", "inch"],
        &["centimeters", "centimetres", "centimeter", "centimetre", "cm"],
        "1 inch is exactly 2.54 centimetres.",
    ),
    (
        &["centimeters", "centimetres", "centimeter", "centimetre", "cm"],
        &["inches", "inch"],
        "1 centimetre is about 0.394 inches.",
    ),
    (
        &["pounds", "pound", "lbs", "lb"],
        &["kilograms", "kilogram", "kg"],
        "1 pound is about 0.454 kilograms.",
    ),
    (
        &["kilograms", "kilogram", "kg"],
        &["pounds", "pound", "lbs", "lb"],
        "1 kilogram is about 2.205 pounds.",
    ),
    (
        &["cups", "cup"],
        &["pints", "pint"],
        "There are 2 cups in a pint.",
    ),
    (
        &["pints", "pint"],
        &["gallons", "gallon"],
        "There are 8 pints in a US gallon.",
    ),
    (
        &["quarts", "quart"],
        &["gallons", "gallon"],
        "There are 4 quarts in a US gallon.",
    ),
    (
        &["tablespoons", "tablespoon"],
        &["cups", "cup"],
        "There are 16 tablespoons in a cup.",
    ),
    (
        &["teaspoons", "teaspoon"],
        &["tablespoons", "tablespoon"],
        "There are 3 teaspoons in a tablespoon.",
    ),
];

fn conversion_answer(lower: &str) -> Option<String> {
    if !lower.contains("how many") {
        return None;
    }
    let words = words_of(lower);
    let first_pos = |set: &[&str]| set.iter().filter_map(|w| words.iter().position(|x| x == w)).min();
    for (from, to, sentence) in CONVERSIONS {
        // "how many <to> in a <from>" — the asked-for unit comes
        // first, so require to_pos < from_pos to directions-match
        // ("how many inches in a centimetre" is 0.394, not 2.54).
        if let (Some(pf), Some(pt)) = (first_pos(from), first_pos(to)) {
            if pt < pf {
                return Some(sentence.to_string());
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Counting facts: bones, teeth, polygon sides, ...
// ---------------------------------------------------------------------------

fn count_answer(lower: &str) -> Option<String> {
    let words = words_of(lower);
    let has = |w: &str| has_word(&words, w);
    if has("bones") && has("body") {
        return Some("An adult human body has 206 bones.".to_string());
    }
    if has("teeth") {
        return Some("An adult human typically has 32 teeth.".to_string());
    }
    if has("ribs") {
        return Some("Humans usually have 24 ribs (12 pairs).".to_string());
    }
    if has("chambers") && has("heart") {
        return Some("The human heart has four chambers.".to_string());
    }
    if has("legs") && has("spider") {
        return Some("Spiders have 8 legs.".to_string());
    }
    if has("hearts") && has("octopus") {
        return Some("An octopus has three hearts.".to_string());
    }
    if has("strings") && has("guitar") {
        return Some("A standard guitar has 6 strings.".to_string());
    }
    if has("keys") && has("piano") {
        return Some("A standard piano has 88 keys.".to_string());
    }
    if has("weeks") && has("year") {
        return Some("There are 52 weeks in a year (plus one extra day — two in leap years).".to_string());
    }
    if has("days") && has("leap") {
        return Some("A leap year has 366 days.".to_string());
    }
    if has("players") || has("team") {
        if has("soccer") || has("football") {
            return Some("A soccer team has 11 players on the field.".to_string());
        }
        if has("basketball") {
            return Some("A basketball team has 5 players on the court.".to_string());
        }
        if has("baseball") {
            return Some("A baseball team has 9 players on the field.".to_string());
        }
    }
    if has("sides") {
        const SHAPES: &[(&str, u32)] = &[
            ("triangle", 3),
            ("square", 4),
            ("rectangle", 4),
            ("pentagon", 5),
            ("hexagon", 6),
            ("heptagon", 7),
            ("octagon", 8),
            ("nonagon", 9),
            ("decagon", 10),
            ("dodecagon", 12),
        ];
        for (shape, n) in SHAPES {
            if has(shape) {
                return Some(format!("A {} has {} sides.", shape, n));
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Phrase facts: superlatives, who/when history, people one-liners.
// Checked in order — keep specific World-War-II phrases before WWI.
// ---------------------------------------------------------------------------

const PHRASE_FACTS: &[(&[&str], &str)] = &[
    // Planets & space
    (&["largest planet"], "Jupiter is the largest planet in our solar system."),
    (&["smallest planet"], "Mercury is the smallest planet in our solar system."),
    (&["red planet"], "Mars is known as the red planet."),
    (&["hottest planet"], "Venus is the hottest planet, with surface temperatures around 460 °C."),
    (&["closest planet to the sun", "first planet from the sun"], "Mercury is the closest planet to the Sun."),
    (&["farthest planet from the sun", "furthest planet from the sun"], "Neptune is the farthest planet from the Sun."),
    (&["first person on the moon", "first man on the moon"], "Neil Armstrong was the first person to walk on the Moon, on 20 July 1969."),
    (&["moon landing", "land on the moon", "landed on the moon"], "Humans first landed on the Moon in 1969, with Apollo 11."),
    // Geography superlatives
    (&["largest ocean"], "The Pacific Ocean is the largest ocean on Earth."),
    (&["longest river"], "The Nile is generally considered the longest river in the world, at about 6,650 km."),
    (&["tallest mountain"], "Mount Everest is the tallest mountain on Earth, at 8,849 metres above sea level."),
    (&["largest desert"], "The Sahara is the largest hot desert; Antarctica is the largest desert overall."),
    (&["largest country"], "Russia is the largest country in the world by land area."),
    (&["smallest country"], "Vatican City is the smallest country in the world."),
    (&["most populous country"], "India is the most populous country in the world (it passed China in 2023)."),
    // Nature & body
    (&["largest mammal"], "The blue whale is the largest mammal — the largest known animal ever to have lived."),
    (&["fastest land animal"], "The cheetah is the fastest land animal, reaching about 60–70 km/h in short bursts."),
    (&["fastest bird"], "The peregrine falcon is the fastest bird, diving at over 380 km/h."),
    (&["largest organ"], "The skin is the largest organ of the human body."),
    (&["hardest mineral", "hardest naturally occurring"], "Diamond is the hardest naturally occurring mineral."),
    // Wars (WWII before WWI on purpose)
    (&["world war ii end", "world war ii ended", "world war 2 end", "world war 2 ended", "second world war end", "second world war ended", "ww2 end", "wwii end"], "World War II ended in 1945."),
    (&["world war ii start", "world war ii began", "world war 2 start", "world war 2 began", "second world war start", "second world war began", "ww2 start", "wwii start", "world war ii begin"], "World War II began in 1939."),
    (&["world war i end", "world war i ended", "first world war end", "world war 1 end"], "World War I ended in 1918."),
    (&["world war i start", "world war i began", "first world war start", "world war 1 start", "first world war begin"], "World War I began in 1914."),
    // Inventions & discoveries (when)
    (&["when was the telephone invented", "telephone invented", "telephone patent"], "Alexander Graham Bell patented the telephone in 1876."),
    (&["first powered flight", "first airplane flight", "first aeroplane flight"], "The Wright brothers made the first powered, controlled airplane flight on 17 December 1903."),
    (&["internet invented", "internet created", "when was the internet", "invented the internet"], "The internet grew out of ARPANET in the late 1960s (its first host-to-host message was in 1969); the modern TCP/IP internet dates to 1983."),
    (&["united states founded", "founding of the united states", "american independence", "us independence"], "The United States declared independence on 4 July 1776."),
    // Who questions
    (&["who wrote romeo and juliet", "who wrote hamlet", "who wrote macbeth"], "William Shakespeare wrote it."),
    (&["who wrote harry potter"], "J.K. Rowling wrote the Harry Potter books."),
    (&["who wrote alice in wonderland", "who wrote alice's adventures"], "Lewis Carroll wrote Alice's Adventures in Wonderland."),
    (&["who wrote the odyssey"], "The Odyssey is attributed to Homer."),
    (&["who painted the mona lisa"], "Leonardo da Vinci painted the Mona Lisa."),
    (&["who painted the starry night"], "Vincent van Gogh painted The Starry Night."),
    (&["who invented the telephone"], "Alexander Graham Bell is credited with inventing the telephone (patented in 1876)."),
    (&["who invented the light bulb"], "Thomas Edison is usually credited with the first practical incandescent light bulb (patented in 1880); Joseph Swan developed a similar lamp in England."),
    (&["who invented the airplane", "who invented the aeroplane", "invented the airplane", "invented the aeroplane"], "Orville and Wilbur Wright invented the airplane and made the first powered flight in 1903."),
    (&["who discovered penicillin"], "Alexander Fleming discovered penicillin in 1928."),
    (&["who discovered gravity"], "Isaac Newton formulated the law of universal gravitation — he is commonly credited with 'discovering' gravity."),
    (&["theory of relativity"], "Albert Einstein developed the theory of relativity (special relativity in 1905, general relativity in 1915)."),
    (&["who landed on the moon"], "Neil Armstrong was the first person to land on (walk on) the Moon, in 1969."),
    // People one-liners
    (&["who is albert einstein", "who was albert einstein", "who is einstein"], "Albert Einstein was a physicist famous for the theory of relativity and the equation E = mc²."),
    (&["who is isaac newton", "who was isaac newton"], "Isaac Newton was a physicist and mathematician who formulated the laws of motion and universal gravitation."),
    (&["who is marie curie", "who was marie curie"], "Marie Curie was a physicist and chemist who pioneered research on radioactivity; she won Nobel Prizes in both Physics and Chemistry."),
    (&["who is william shakespeare", "who was william shakespeare"], "William Shakespeare was an English playwright and poet — author of Hamlet, Romeo and Juliet, and Macbeth."),
    (&["who is leonardo da vinci"], "Leonardo da Vinci was an Italian polymath — painter of the Mona Lisa, scientist, engineer, and anatomist."),
    (&["who is mahatma gandhi", "who was mahatma gandhi"], "Mahatma Gandhi was the leader of India's independence movement, known for his philosophy of nonviolence."),
    (&["who is nelson mandela", "who was nelson mandela"], "Nelson Mandela was a South African anti-apartheid revolutionary who became his country's first democratically elected president."),
    (&["who is charles darwin", "who was charles darwin"], "Charles Darwin was a naturalist who proposed evolution by natural selection in 'On the Origin of Species' (1859)."),
    (&["closest star to earth", "closest star to the earth"], "The Sun is the closest star to Earth, about 150 million km away."),
    (&["nearest star besides the sun", "nearest star other than the sun", "nearest star"], "Proxima Centauri is the nearest star besides the Sun, about 4.24 light-years away."),
    (&["light from the sun", "sunlight take", "sunlight travel"], "Light from the Sun takes about 8 minutes 20 seconds to reach Earth."),
    (&["most abundant gas"], "Nitrogen is the most abundant gas in Earth's atmosphere (about 78%)."),
    (&["pumps blood"], "The heart pumps blood through the body."),
    (&["smallest unit of life"], "The cell is the smallest unit of life."),
    (&["powerhouse of the cell"], "The mitochondria are known as the powerhouse of the cell — they produce most of its energy (ATP)."),
    (&["chemical formula for water", "formula of water", "formula for water"], "The chemical formula for water is H2O — two hydrogen atoms and one oxygen atom."),
    (&["first element on the periodic table", "first element in the periodic table"], "Hydrogen is the first element on the periodic table (atomic number 1)."),
    (&["morning star", "evening star"], "Venus is known as both the morning star and the evening star."),
    (&["escape velocity"], "Earth's escape velocity is about 11.2 km/s."),
    (&["melting point of gold"], "Gold melts at 1,064 \u{00b0}C."),
    (&["largest continent"], "Asia is the largest continent by land area."),
    (&["smallest continent"], "Australia is the smallest continent by land area."),
    (&["deepest lake"], "Lake Baikal in Siberia is the deepest lake in the world, about 1,642 metres deep."),
    (&["first person in space", "first human in space"], "Yuri Gagarin was the first person in space, aboard Vostok 1 in 1961."),
    (&["titanic sink", "titanic sank", "when did the titanic"], "The Titanic sank on 15 April 1912 after hitting an iceberg."),
    (&["printing press"], "Johannes Gutenberg developed the movable-type printing press in Europe around 1440."),
    (&["largest moon"], "Ganymede, one of Jupiter's moons, is the largest moon in the solar system."),
    (&["origin of species"], "Charles Darwin wrote 'On the Origin of Species' (1859), proposing evolution by natural selection."),
    (&["how many teeth"], "An adult human typically has 32 teeth."),
    (&["largest island"], "Greenland is the largest island in the world."),
    (&["hearts does an octopus", "octopus heart"], "An octopus has three hearts — two branchial hearts pump blood through the gills and one systemic heart pumps it to the body."),
    (&["hardest substance"], "Diamond is the hardest naturally occurring substance known."),
    (&["first woman to win a nobel", "first woman nobel"], "Marie Curie was the first woman to win a Nobel Prize (in Physics, 1903; she later also won in Chemistry)."),
    (&["pride and prejudice"], "Jane Austen wrote 'Pride and Prejudice', published in 1813."),
    (&["pawns"], "Each chess player starts with 8 pawns — 16 pawns in total in a game."),
    (&["continents"], "There are 7 continents on Earth."),
    (&["how many oceans", "oceans are there"], "There are 5 oceans on Earth."),
    (&["deepest ocean trench", "deepest point in the ocean", "deepest part of the ocean", "mariana trench"], "The Mariana Trench is the deepest ocean trench, about 11 km below the surface."),
    (&["minutes are in a day", "minutes in a day"], "There are 1440 minutes in a day."),
    (&["seconds are in an hour", "seconds in an hour"], "There are 3600 seconds in an hour."),
    (&["second planet from the sun"], "Venus is the second planet from the Sun."),
    (&["third planet from the sun"], "Earth is the third planet from the Sun."),
    (&["smallest prime", "first prime"], "The smallest prime number is 2 — it is also the first prime."),
];

fn phrase_fact_answer(lower: &str) -> Option<String> {
    for (phrases, answer) in PHRASE_FACTS {
        if phrases.iter().any(|p| lower.contains(p)) {
            return Some(answer.to_string());
        }
    }
    // First US president — needs the US context to avoid answering
    // "first president of France" with George Washington.
    let words = words_of(lower);
    if has_word(&words, "president") && has_word(&words, "first") {
        let us_context = lower.contains("united states")
            || lower.contains("america")
            || lower.contains("u.s.");
        if us_context {
            return Some(
                "George Washington was the first president of the United States.".to_string(),
            );
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Currencies & languages: "currency of Japan", "language spoken in Brazil"
// ---------------------------------------------------------------------------

const CURRENCIES: &[(&str, &str)] = &[
    ("united states", "the US dollar (USD)"),
    ("united kingdom", "pound sterling (GBP)"),
    ("south korea", "the South Korean won (KRW)"),
    ("south africa", "the South African rand (ZAR)"),
    ("new zealand", "the New Zealand dollar (NZD)"),
    ("saudi arabia", "the Saudi riyal (SAR)"),
    ("france", "the euro (EUR)"),
    ("germany", "the euro (EUR)"),
    ("italy", "the euro (EUR)"),
    ("spain", "the euro (EUR)"),
    ("netherlands", "the euro (EUR)"),
    ("belgium", "the euro (EUR)"),
    ("austria", "the euro (EUR)"),
    ("portugal", "the euro (EUR)"),
    ("ireland", "the euro (EUR)"),
    ("greece", "the euro (EUR)"),
    ("finland", "the euro (EUR)"),
    ("england", "pound sterling (GBP)"),
    ("america", "the US dollar (USD)"),
    ("japan", "the Japanese yen (JPY)"),
    ("china", "the Chinese yuan (CNY)"),
    ("india", "the Indian rupee (INR)"),
    ("switzerland", "the Swiss franc (CHF)"),
    ("sweden", "the Swedish krona (SEK)"),
    ("norway", "the Norwegian krone (NOK)"),
    ("denmark", "the Danish krone (DKK)"),
    ("poland", "the Polish złoty (PLN)"),
    ("russia", "the Russian ruble (RUB)"),
    ("canada", "the Canadian dollar (CAD)"),
    ("australia", "the Australian dollar (AUD)"),
    ("brazil", "the Brazilian real (BRL)"),
    ("mexico", "the Mexican peso (MXN)"),
    ("turkey", "the Turkish lira (TRY)"),
    ("egypt", "the Egyptian pound (EGP)"),
    ("nigeria", "the Nigerian naira (NGN)"),
    ("kenya", "the Kenyan shilling (KES)"),
    ("pakistan", "the Pakistani rupee (PKR)"),
    ("bangladesh", "the Bangladeshi taka (BDT)"),
    ("indonesia", "the Indonesian rupiah (IDR)"),
    ("thailand", "the Thai baht (THB)"),
    ("vietnam", "the Vietnamese đồng (VND)"),
    ("philippines", "the Philippine peso (PHP)"),
    ("malaysia", "the Malaysian ringgit (MYR)"),
    ("singapore", "the Singapore dollar (SGD)"),
    ("argentina", "the Argentine peso (ARS)"),
    ("chile", "the Chilean peso (CLP)"),
    ("colombia", "the Colombian peso (COP)"),
    ("peru", "the Peruvian sol (PEN)"),
    ("iran", "the Iranian rial (IRR)"),
    ("iraq", "the Iraqi dinar (IQD)"),
    ("israel", "the Israeli new shekel (ILS)"),
];

fn currency_answer(lower: &str) -> Option<String> {
    if !lower.contains("currency") && !lower.contains("currencies") {
        return None;
    }
    let words = words_of(lower);
    for &(country, currency) in CURRENCIES {
        let key: Vec<&str> = country.split(' ').collect();
        if contains_seq(&words, &key) {
            return Some(format!(
                "The currency of {} is {}.",
                title_case(country),
                currency
            ));
        }
    }
    None
}

const COUNTRY_LANGUAGES: &[(&str, &str)] = &[
    ("united states", "English"),
    ("united kingdom", "English"),
    ("south korea", "Korean"),
    ("south africa", "11 official languages, including Zulu, Xhosa, and English"),
    ("new zealand", "English (Māori is also official)"),
    ("saudi arabia", "Arabic"),
    ("sri lanka", "Sinhala and Tamil"),
    ("czech republic", "Czech"),
    ("france", "French"),
    ("germany", "German"),
    ("austria", "German"),
    ("italy", "Italian"),
    ("spain", "Spanish"),
    ("mexico", "Spanish"),
    ("argentina", "Spanish"),
    ("chile", "Spanish"),
    ("colombia", "Spanish"),
    ("peru", "Spanish (Quechua is also official)"),
    ("portugal", "Portuguese"),
    ("brazil", "Portuguese"),
    ("japan", "Japanese"),
    ("china", "Mandarin Chinese"),
    ("korea", "Korean"),
    ("russia", "Russian"),
    ("england", "English"),
    ("america", "English"),
    ("australia", "English"),
    ("canada", "English and French"),
    ("netherlands", "Dutch"),
    ("sweden", "Swedish"),
    ("norway", "Norwegian"),
    ("denmark", "Danish"),
    ("finland", "Finnish (Swedish is also official)"),
    ("poland", "Polish"),
    ("turkey", "Turkish"),
    ("greece", "Greek"),
    ("egypt", "Arabic"),
    ("iran", "Persian (Farsi)"),
    ("iraq", "Arabic"),
    ("pakistan", "Urdu"),
    ("india", "Hindi and English"),
    ("bangladesh", "Bengali"),
    ("indonesia", "Indonesian"),
    ("thailand", "Thai"),
    ("vietnam", "Vietnamese"),
    ("philippines", "Filipino and English"),
    ("malaysia", "Malay"),
    ("mongolia", "Mongolian"),
    ("nepal", "Nepali"),
    ("myanmar", "Burmese"),
    ("cambodia", "Khmer"),
    ("laos", "Lao"),
    ("ethiopia", "Amharic"),
    ("kenya", "Swahili and English"),
    ("nigeria", "English"),
    ("hungary", "Hungarian"),
    ("romania", "Romanian"),
    ("bulgaria", "Bulgarian"),
    ("croatia", "Croatian"),
    ("ukraine", "Ukrainian"),
    ("iceland", "Icelandic"),
    ("ireland", "Irish and English"),
    ("belgium", "Dutch, French, and German"),
    ("switzerland", "German, French, Italian, and Romansh"),
];

fn language_answer(lower: &str) -> Option<String> {
    if !lower.contains("language") && !lower.contains("spoken in") && !lower.contains("speak in") {
        return None;
    }
    let words = words_of(lower);
    for &(country, language) in COUNTRY_LANGUAGES {
        let key: Vec<&str> = country.split(' ').collect();
        if contains_seq(&words, &key) {
            return Some(format!(
                "The language commonly spoken in {} is {}.",
                title_case(country),
                language
            ));
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Physical constants: "what is the gravitational constant?"
// ---------------------------------------------------------------------------

const CONSTANTS: &[(&[&str], &str)] = &[
    (&["reduced planck"], "ħ ≈ 1.055 × 10⁻³⁴ J·s"),
    (&["planck constant", "planck's constant"], "h ≈ 6.626 × 10⁻³⁴ J·s"),
    (&["gravitational constant"], "G ≈ 6.674 × 10⁻¹¹ N·m²/kg²"),
    (&["boltzmann constant", "boltzmann's constant"], "k ≈ 1.381 × 10⁻²³ J/K"),
    (&["avogadro"], "Nₐ ≈ 6.022 × 10²³ mol⁻¹"),
    (&["rydberg constant"], "R ≈ 1.097 × 10⁷ m⁻¹"),
    (&["electron charge", "elementary charge"], "≈ 1.602 × 10⁻¹⁹ coulombs"),
    (&["atmospheric pressure"], "101,325 pascals (1 standard atmosphere)"),
    (&["acceleration due to gravity", "gravitational acceleration"], "≈ 9.81 m/s²"),
    (&["speed of sound"], "about 343 m/s in air at 20 °C"),
    (&["value of pi"], "π ≈ 3.141592653589793"),
    (&["value of e", "euler's number", "eulers number"], "e ≈ 2.718281828459045"),
];

fn constants_answer(lower: &str) -> Option<String> {
    if !lower.contains("constant")
        && !lower.contains("value of")
        && !lower.contains("speed of sound")
        && !lower.contains("atmospheric pressure")
        && !lower.contains("acceleration due to gravity")
    {
        return None;
    }
    for (phrases, value) in CONSTANTS {
        if let Some(p) = phrases.iter().find(|ph| lower.contains(**ph)) {
            return Some(format!("{}: {}.", title_case(p), value));
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Simple definitions: "what is photosynthesis?", "define gravity"
// The topic must match a key exactly (after stripping articles),
// so math questions like "what is 2 + 2" never land here.
// ---------------------------------------------------------------------------

const DEFINITIONS: &[(&str, &str)] = &[
    ("gravity", "Gravity is the force that attracts objects with mass toward one another — it's why things fall toward Earth and why planets orbit the Sun."),
    ("photosynthesis", "Photosynthesis is how green plants use sunlight, water, and carbon dioxide to make oxygen and energy-rich sugars."),
    ("evaporation", "Evaporation is when liquid water turns into vapour (gas), usually because of heat — it's how puddles dry up."),
    ("atom", "An atom is the smallest unit of ordinary matter: a nucleus of protons and neutrons surrounded by electrons."),
    ("molecule", "A molecule is a group of two or more atoms held together by chemical bonds."),
    ("cell", "A cell is the smallest structural and functional unit of a living organism — the basic building block of life."),
    ("dna", "DNA (deoxyribonucleic acid) is the molecule that carries genetic instructions for the growth, development, functioning, and reproduction of organisms."),
    ("electricity", "Electricity is energy caused by the movement or presence of electric charge; it powers lights, motors, and electronics."),
    ("magnetism", "Magnetism is the force exerted by magnets on other magnets and on moving electric charges; magnets have a north and a south pole."),
    ("magnet", "A magnet is an object that produces a magnetic field, attracting iron and other magnetic materials and repelling or attracting other magnets pole-to-pole."),
    ("vaccine", "A vaccine is a substance that trains the immune system to recognise and fight a disease-causing agent before you catch it."),
    ("earthquake", "An earthquake is a sudden shaking of the ground caused by movement of rock below Earth's surface, usually along a fault."),
    ("volcano", "A volcano is an opening in Earth's crust from which lava, ash, and gases can erupt."),
    ("ecosystem", "An ecosystem is a community of living organisms interacting with their physical environment."),
    ("black hole", "A black hole is a region of space where gravity is so strong that nothing — not even light — can escape from it."),
    ("galaxy", "A galaxy is a huge collection of stars, gas, and dust held together by gravity; ours is the Milky Way."),
    ("universe", "The universe is everything that exists — all matter, energy, space, and time."),
    ("evolution", "Evolution is change in the heritable characteristics of biological populations over generations, driven by mutation, selection, and drift."),
    ("fossil", "A fossil is the preserved remains or traces of an organism that lived long ago, usually in rock."),
    ("oxygen", "Oxygen is a chemical element (symbol O) that most living things need to breathe; it makes up about 21% of Earth's atmosphere."),
    ("climate", "Climate is the long-term pattern of weather in a region, typically averaged over 30 years or more."),
    ("weather", "Weather is the day-to-day state of the atmosphere — temperature, wind, and rain — at a particular place and time."),
    ("internet", "The internet is a global network of computers that communicate using standard protocols such as TCP/IP to share information and services."),
    ("computer", "A computer is an electronic device that processes information according to instructions (a program) to perform calculations and tasks."),
    ("robot", "A robot is a programmable machine that can sense its environment and perform actions, typically automatically."),
    ("diamond", "A diamond is a mineral made of pure carbon crystals; it is the hardest natural material known."),
    ("solar eclipse", "A solar eclipse happens when the Moon passes between Earth and the Sun, briefly blocking the Sun's light."),
    ("lunar eclipse", "A lunar eclipse happens when Earth passes between the Sun and the Moon, casting Earth's shadow on the Moon."),
    ("acid", "An acid is a substance that tastes sour and turns blue litmus red; acids release hydrogen ions (H+) in water."),
    ("base", "A base is a substance that tastes bitter, feels slippery, and turns red litmus blue; bases neutralise acids."),
    ("energy", "Energy is the capacity to do work or cause change; it exists in forms such as kinetic, potential, thermal, electrical, and chemical."),
    ("force", "In physics, a force is a push or pull that can accelerate an object; it is measured in newtons."),
    ("relativity", "Relativity is Einstein's theory describing space, time, and gravity — it replaced Newton's laws at very high speeds and in strong gravitational fields."),
    ("fossil fuel", "Fossil fuels are fuels formed from the remains of ancient organisms — coal, oil, and natural gas."),
    ("renewable energy", "Renewable energy comes from sources that replenish naturally and don't run out, such as sunlight, wind, flowing water, and geothermal heat."),
    ("democracy", "Democracy is a system of government in which citizens exercise power — typically by voting to elect representatives."),
    ("inflation", "Inflation is a general rise in prices over time, which reduces the purchasing power of money."),
    ("volcanoes", "Volcanoes are openings in Earth's crust from which lava, ash, and gases can erupt."),
    ("inertia", "Inertia is the tendency of an object to resist changes in its motion — a property of its mass."),
    ("momentum", "Momentum is mass times velocity (p = mv): a measure of how much motion an object has."),
    ("friction", "Friction is a force that opposes motion between surfaces in contact."),
    ("velocity", "Velocity is speed in a particular direction — how fast an object's position changes."),
    ("acceleration", "Acceleration is the rate of change of velocity over time, measured in m/s²."),
    ("density", "Density is mass per unit volume (ρ = m/V) — how much matter is packed into a space."),
    ("pressure", "Pressure is force applied per unit area (P = F/A), measured in pascals."),
    ("entropy", "Entropy is a measure of disorder (or energy dispersal) in a system; the second law of thermodynamics says the universe's entropy tends to increase."),
    ("chromosome", "A chromosome is a long DNA molecule carrying many genes; humans have 46 in most cells."),
    ("gene", "A gene is a segment of DNA carrying instructions for building a protein (or functional RNA) and influencing a trait."),
    ("protein", "Proteins are large molecules made of amino acids that perform most of a cell's jobs — enzymes, structure, transport, and more."),
    ("virus", "A virus is genetic material in a protein coat that is not a living cell; it must infect a host cell to replicate."),
    ("bacteria", "Bacteria are single-celled microorganisms; many are harmless or helpful, though some cause disease."),
    ("fraction", "A fraction represents part of a whole, written as a numerator over a denominator, like 3/4."),
    ("integer", "An integer is a whole number — positive, negative, or zero — with no fractional part."),
    ("prime number", "A prime number is an integer greater than 1 whose only positive divisors are 1 and itself."),
    ("rational number", "A rational number is any number that can be written as a fraction p/q of two integers (q ≠ 0)."),
    ("diameter", "The diameter of a circle is a straight line through its centre from one side to the other — twice the radius."),
    ("radius", "The radius of a circle is the distance from its centre to its edge."),
    ("circumference", "The circumference of a circle is its perimeter: C = 2πr."),
    ("perimeter", "The perimeter is the total distance around a shape's boundary."),
    ("polygon", "A polygon is a closed shape with straight sides, like a triangle or a pentagon."),
    ("angle", "An angle is the amount of turn between two lines meeting at a point, measured in degrees (or radians)."),
    ("triangle", "A triangle is a polygon with three sides and three angles."),
    ("parallel", "Parallel lines never meet and stay the same distance apart."),
    ("perpendicular", "Perpendicular lines meet at a right angle (90°)."),
];

fn definition_answer(lower: &str) -> Option<String> {
    let mut topic: Option<&str> = None;
    if let Some(rest) = lower.strip_prefix("what is ") {
        topic = Some(rest);
    } else if let Some(rest) = lower.strip_prefix("what's ") {
        topic = Some(rest);
    } else if let Some(rest) = lower.strip_prefix("define ") {
        topic = Some(rest);
    } else if let Some(rest) = lower.strip_prefix("meaning of ") {
        topic = Some(rest);
    } else if lower.starts_with("what does ") && lower.ends_with(" mean") {
        topic = Some(&lower["what does ".len()..lower.len() - " mean".len()]);
    }
    let topic = topic?;
    let words = words_of(topic);
    let mut candidate = words.join(" ");
    for article in ["the ", "a ", "an "] {
        if let Some(stripped) = candidate.strip_prefix(article) {
            candidate = stripped.to_string();
            break;
        }
    }
    for (key, def) in DEFINITIONS {
        if candidate == *key {
            return Some(def.to_string());
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(q: &str) -> Option<String> {
        answer_general(&q.to_lowercase())
    }

    #[test]
    fn capital_questions() {
        assert_eq!(
            ask("What is the capital of Norway?").as_deref(),
            Some("The capital of Norway is Oslo.")
        );
        assert_eq!(
            ask("capital of Finland").as_deref(),
            Some("The capital of Finland is Helsinki.")
        );
        assert!(ask("what is the capital of narnia").is_none());
    }

    #[test]
    fn element_questions() {
        let a = ask("what is the chemical symbol for gold").unwrap();
        assert!(a.contains("Au"), "got: {a}");
        let a = ask("what is the atomic number of oxygen").unwrap();
        assert!(a.contains("is 8"), "got: {a}");
        let a = ask("what element is fe").unwrap();
        assert!(a.contains("Iron"), "got: {a}");
    }

    #[test]
    fn definition_questions() {
        let a = ask("what is photosynthesis").unwrap();
        assert!(a.contains("sunlight"), "got: {a}");
        let a = ask("define gravity").unwrap();
        assert!(a.contains("force"), "got: {a}");
        // Math phrasing must not be swallowed by definitions.
        assert!(ask("what is 2 + 2").is_none());
        assert!(ask("what is the derivative of x^3").is_none());
    }

    #[test]
    fn superlative_and_history_questions() {
        assert!(ask("what is the largest planet").unwrap().contains("Jupiter"));
        assert!(ask("what is the red planet").unwrap().contains("Mars"));
        assert!(ask("who wrote romeo and juliet").unwrap().contains("Shakespeare"));
        assert!(ask("when did world war ii end").unwrap().contains("1945"));
        assert!(ask("who was the first president of the united states").unwrap().contains("Washington"));
        assert!(ask("when did humans first land on the moon").unwrap().contains("1969"));
    }

    #[test]
    fn count_and_conversion_questions() {
        assert!(ask("how many bones are in the human body").unwrap().contains("206"));
        assert!(ask("how many sides does a hexagon have").unwrap().contains("6 sides"));
        assert!(ask("how many kilometres are in a mile").unwrap().contains("1.609"));
        assert!(ask("how many inches in a centimeter").unwrap().contains("0.394"));
    }

    #[test]
    fn translation_and_acronym_questions() {
        let a = ask("how do you say hello in spanish").unwrap();
        assert!(a.contains("hola"), "got: {a}");
        let a = ask("how do you say thank you in french").unwrap();
        assert!(a.contains("merci"), "got: {a}");
        let a = ask("what does nasa stand for").unwrap();
        assert!(a.contains("National Aeronautics"), "got: {a}");
    }

    #[test]
    fn playful_questions() {
        let a = ask("tell me a joke").unwrap();
        assert!(a.len() > 15, "got: {a}");
        let a = ask("flip a coin").unwrap();
        assert!(a.contains("Heads") || a.contains("Tails"), "got: {a}");
        let a = ask("roll a die").unwrap();
        assert!(a.chars().any(|c| ('1'..='6').contains(&c)), "got: {a}");
    }

    #[test]
    fn currency_language_constant_and_mass() {
        let a = ask("what is the currency of japan").unwrap();
        assert!(a.contains("yen"), "got: {a}");
        let a = ask("what language is spoken in brazil").unwrap();
        assert!(a.contains("Portuguese"), "got: {a}");
        let a = ask("what is the gravitational constant").unwrap();
        assert!(a.contains("6.674"), "got: {a}");
        let a = ask("what is the atomic mass of gold").unwrap();
        assert!(a.contains("196.967"), "got: {a}");
        let a = ask("what is a prime number").unwrap();
        assert!(a.contains("divisors"), "got: {a}");
        let a = ask("what is inertia").unwrap();
        assert!(a.contains("resist"), "got: {a}");
    }

    #[test]
    fn unknown_questions_fall_through() {
        assert!(ask("what is the airspeed velocity of a swallow").is_none());
        assert!(ask("explain quantum chromodynamics in depth").is_none());
    }
}
