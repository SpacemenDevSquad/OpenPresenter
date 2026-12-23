//! Which translations are in the computer's language, to list them first.
//! The Free Use Bible API names languages with three letters ("eng"),
//! YouVersion and the system mostly with two ("en", "en-US"), so both are
//! matched through the ISO 639 table below.

/// A language, with every code it goes by.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Language {
    /// Lowercase codes, such as "en" and "eng". Empty: no language known,
    /// and nothing matches.
    codes: Vec<String>,
}

impl Language {
    /// The language of a system locale or language tag, such as "en-US",
    /// "pt_BR", "zh-Hans-CN" or "eng".
    pub fn from_tag(tag: &str) -> Self {
        let primary = primary_subtag(tag);
        if primary.is_empty() {
            return Self::default();
        }
        let mut codes = vec![primary.clone()];
        for (two, threes) in ISO_639 {
            if *two == primary || threes.contains(&primary.as_str()) {
                codes.push((*two).to_string());
                codes.extend(threes.iter().map(|three| (*three).to_string()));
            }
        }
        codes.sort();
        codes.dedup();
        Self { codes }
    }

    /// Whether `tag` ("en", "eng", "en-GB") is this language.
    pub fn matches(&self, tag: &str) -> bool {
        let primary = primary_subtag(tag);
        !primary.is_empty() && self.codes.contains(&primary)
    }
}

/// Moves the items in `language` to the front, keeping the order within
/// each part.
pub fn language_first<T>(items: &mut [T], language: &Language, tag: impl Fn(&T) -> &str) {
    items.sort_by_key(|item| !language.matches(tag(item)));
}

/// The language part of a tag, lowercase: "en" of "en-US" or "en_US.UTF-8".
fn primary_subtag(tag: &str) -> String {
    tag.trim()
        .split(['-', '_', '.', '@'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
}

/// Each two-letter code with the three-letter codes it goes by: its own,
/// and for a macrolanguage the main languages in it (Chinese "zho" is
/// mostly Mandarin, "cmn").
const ISO_639: &[(&str, &[&str])] = &[
    ("aa", &["aar"]),
    ("ab", &["abk"]),
    ("ae", &["ave"]),
    ("af", &["afr"]),
    ("ak", &["aka", "twi", "fat"]),
    ("am", &["amh"]),
    ("an", &["arg"]),
    ("ar", &["ara", "arb"]),
    ("as", &["asm"]),
    ("av", &["ava"]),
    ("ay", &["aym", "ayr"]),
    ("az", &["aze", "azj", "azb"]),
    ("ba", &["bak"]),
    ("be", &["bel"]),
    ("bg", &["bul"]),
    ("bi", &["bis"]),
    ("bm", &["bam"]),
    ("bn", &["ben"]),
    ("bo", &["bod", "tib"]),
    ("br", &["bre"]),
    ("bs", &["bos"]),
    ("ca", &["cat"]),
    ("ce", &["che"]),
    ("ch", &["cha"]),
    ("co", &["cos"]),
    ("cr", &["cre"]),
    ("cs", &["ces", "cze"]),
    ("cu", &["chu"]),
    ("cv", &["chv"]),
    ("cy", &["cym", "wel"]),
    ("da", &["dan"]),
    ("de", &["deu", "ger"]),
    ("dv", &["div"]),
    ("dz", &["dzo"]),
    ("ee", &["ewe"]),
    ("el", &["ell", "gre"]),
    ("en", &["eng"]),
    ("eo", &["epo"]),
    ("es", &["spa"]),
    ("et", &["est", "ekk"]),
    ("eu", &["eus", "baq"]),
    ("fa", &["fas", "per", "pes", "prs"]),
    ("ff", &["ful", "fuf", "fuv"]),
    ("fi", &["fin"]),
    ("fj", &["fij"]),
    ("fo", &["fao"]),
    ("fr", &["fra", "fre"]),
    ("fy", &["fry"]),
    ("ga", &["gle"]),
    ("gd", &["gla"]),
    ("gl", &["glg"]),
    ("gn", &["grn", "gug"]),
    ("gu", &["guj"]),
    ("gv", &["glv"]),
    ("ha", &["hau"]),
    ("he", &["heb"]),
    ("hi", &["hin"]),
    ("ho", &["hmo"]),
    ("hr", &["hrv"]),
    ("ht", &["hat"]),
    ("hu", &["hun"]),
    ("hy", &["hye", "arm"]),
    ("hz", &["her"]),
    ("ia", &["ina"]),
    ("id", &["ind"]),
    ("ie", &["ile"]),
    ("ig", &["ibo"]),
    ("ii", &["iii"]),
    ("ik", &["ipk"]),
    ("io", &["ido"]),
    ("is", &["isl", "ice"]),
    ("it", &["ita"]),
    ("iu", &["iku"]),
    ("ja", &["jpn"]),
    ("jv", &["jav"]),
    ("ka", &["kat", "geo"]),
    ("kg", &["kon", "kng", "kwy", "ldi"]),
    ("ki", &["kik"]),
    ("kj", &["kua"]),
    ("kk", &["kaz"]),
    ("kl", &["kal"]),
    ("km", &["khm"]),
    ("kn", &["kan"]),
    ("ko", &["kor"]),
    ("kr", &["kau"]),
    ("ks", &["kas"]),
    ("ku", &["kur", "kmr", "ckb"]),
    ("kv", &["kom"]),
    ("kw", &["cor"]),
    ("ky", &["kir"]),
    ("la", &["lat"]),
    ("lb", &["ltz"]),
    ("lg", &["lug"]),
    ("li", &["lim"]),
    ("ln", &["lin"]),
    ("lo", &["lao"]),
    ("lt", &["lit"]),
    ("lu", &["lub"]),
    ("lv", &["lav", "lvs"]),
    ("mg", &["mlg", "plt"]),
    ("mh", &["mah"]),
    ("mi", &["mri", "mao"]),
    ("mk", &["mkd", "mac"]),
    ("ml", &["mal"]),
    ("mn", &["mon", "khk"]),
    ("mr", &["mar"]),
    ("ms", &["msa", "may", "zsm"]),
    ("mt", &["mlt"]),
    ("my", &["mya", "bur"]),
    ("na", &["nau"]),
    ("nb", &["nob", "nor"]),
    ("nd", &["nde"]),
    ("ne", &["nep", "npi"]),
    ("ng", &["ndo"]),
    ("nl", &["nld", "dut"]),
    ("nn", &["nno", "nor"]),
    ("no", &["nor", "nob", "nno"]),
    ("nr", &["nbl"]),
    ("nv", &["nav"]),
    ("ny", &["nya"]),
    ("oc", &["oci"]),
    ("oj", &["oji"]),
    ("om", &["orm", "gaz"]),
    ("or", &["ori", "ory"]),
    ("os", &["oss"]),
    ("pa", &["pan"]),
    ("pi", &["pli"]),
    ("pl", &["pol"]),
    ("ps", &["pus", "pbt"]),
    ("pt", &["por"]),
    ("qu", &["que", "quz", "quy"]),
    ("rm", &["roh"]),
    ("rn", &["run"]),
    ("ro", &["ron", "rum"]),
    ("ru", &["rus"]),
    ("rw", &["kin"]),
    ("sa", &["san"]),
    ("sc", &["srd"]),
    ("sd", &["snd"]),
    ("se", &["sme"]),
    ("sg", &["sag"]),
    ("si", &["sin"]),
    ("sk", &["slk", "slo"]),
    ("sl", &["slv"]),
    ("sm", &["smo"]),
    ("sn", &["sna"]),
    ("so", &["som"]),
    ("sq", &["sqi", "alb", "als"]),
    ("sr", &["srp"]),
    ("ss", &["ssw"]),
    ("st", &["sot"]),
    ("su", &["sun"]),
    ("sv", &["swe"]),
    ("sw", &["swa", "swh"]),
    ("ta", &["tam"]),
    ("te", &["tel"]),
    ("tg", &["tgk"]),
    ("th", &["tha"]),
    ("ti", &["tir"]),
    ("tk", &["tuk"]),
    ("tl", &["tgl", "fil"]),
    ("tn", &["tsn"]),
    ("to", &["ton"]),
    ("tr", &["tur"]),
    ("ts", &["tso"]),
    ("tt", &["tat"]),
    ("tw", &["twi"]),
    ("ty", &["tah"]),
    ("ug", &["uig"]),
    ("uk", &["ukr"]),
    ("ur", &["urd"]),
    ("uz", &["uzb", "uzn"]),
    ("ve", &["ven"]),
    ("vi", &["vie"]),
    ("vo", &["vol"]),
    ("wa", &["wln"]),
    ("wo", &["wol"]),
    ("xh", &["xho"]),
    ("yi", &["yid"]),
    ("yo", &["yor"]),
    ("za", &["zha"]),
    ("zh", &["zho", "chi", "cmn", "yue"]),
    ("zu", &["zul"]),
];

#[cfg(test)]
#[path = "../tests/unit/languages.rs"]
mod tests;
