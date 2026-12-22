//! The books of the Bible in English, with their USFM codes and the
//! abbreviations people type, so "Jn 3" finds John in any translation.
//! A translation's own book names are matched as well (see
//! [`crate::reference`]), which covers other languages and the books some
//! translations add.

/// One book: its USFM code, its English name and other ways to write it,
/// all in lowercase without spaces or periods.
pub(crate) struct EnglishBook {
    /// Its USFM code, such as "JHN".
    pub(crate) id: &'static str,
    /// Its name and abbreviations, the name first.
    pub(crate) names: &'static [&'static str],
}

/// The 66 books, in order. A typed beginning of a name picks the first
/// book it fits, so "jo" is Joshua, as in most Bible software.
pub(crate) const ENGLISH_BOOKS: &[EnglishBook] = &[
    book("GEN", &["genesis", "gen", "gn"]),
    book("EXO", &["exodus", "exod", "ex"]),
    book("LEV", &["leviticus", "lev", "lv"]),
    book("NUM", &["numbers", "num", "nm"]),
    book("DEU", &["deuteronomy", "deut", "dt"]),
    book("JOS", &["joshua", "josh", "jos"]),
    book("JDG", &["judges", "judg", "jdg"]),
    book("RUT", &["ruth", "rth", "ru"]),
    book("1SA", &["1samuel", "1sam", "1sa", "1sm"]),
    book("2SA", &["2samuel", "2sam", "2sa", "2sm"]),
    book("1KI", &["1kings", "1kgs", "1ki"]),
    book("2KI", &["2kings", "2kgs", "2ki"]),
    book("1CH", &["1chronicles", "1chron", "1chr", "1ch"]),
    book("2CH", &["2chronicles", "2chron", "2chr", "2ch"]),
    book("EZR", &["ezra", "ezr"]),
    book("NEH", &["nehemiah", "neh"]),
    book("EST", &["esther", "esth", "est"]),
    book("JOB", &["job", "jb"]),
    book("PSA", &["psalms", "psalm", "pss", "ps"]),
    book("PRO", &["proverbs", "prov", "prv", "pr"]),
    book("ECC", &["ecclesiastes", "eccl", "eccles", "ecc", "qoh"]),
    book(
        "SNG",
        &["songofsongs", "songofsolomon", "song", "sos", "sg"],
    ),
    book("ISA", &["isaiah", "isa", "is"]),
    book("JER", &["jeremiah", "jer"]),
    book("LAM", &["lamentations", "lam"]),
    book("EZK", &["ezekiel", "ezek", "ezk"]),
    book("DAN", &["daniel", "dan", "dn"]),
    book("HOS", &["hosea", "hos"]),
    book("JOL", &["joel", "jl"]),
    book("AMO", &["amos", "am"]),
    book("OBA", &["obadiah", "obad", "ob"]),
    book("JON", &["jonah", "jon"]),
    book("MIC", &["micah", "mic"]),
    book("NAM", &["nahum", "nah"]),
    book("HAB", &["habakkuk", "hab"]),
    book("ZEP", &["zephaniah", "zeph", "zep"]),
    book("HAG", &["haggai", "hag"]),
    book("ZEC", &["zechariah", "zech", "zec"]),
    book("MAL", &["malachi", "mal"]),
    book("MAT", &["matthew", "matt", "mat", "mt"]),
    book("MRK", &["mark", "mrk", "mk"]),
    book("LUK", &["luke", "luk", "lk"]),
    book("JHN", &["john", "jhn", "jn"]),
    book("ACT", &["acts", "act"]),
    book("ROM", &["romans", "rom", "rm"]),
    book("1CO", &["1corinthians", "1cor", "1co"]),
    book("2CO", &["2corinthians", "2cor", "2co"]),
    book("GAL", &["galatians", "gal"]),
    book("EPH", &["ephesians", "eph"]),
    book("PHP", &["philippians", "phil", "php"]),
    book("COL", &["colossians", "col"]),
    book("1TH", &["1thessalonians", "1thess", "1th"]),
    book("2TH", &["2thessalonians", "2thess", "2th"]),
    book("1TI", &["1timothy", "1tim", "1ti"]),
    book("2TI", &["2timothy", "2tim", "2ti"]),
    book("TIT", &["titus", "tit"]),
    book("PHM", &["philemon", "phlm", "phm"]),
    book("HEB", &["hebrews", "heb"]),
    book("JAS", &["james", "jas", "jm"]),
    book("1PE", &["1peter", "1pet", "1pe", "1pt"]),
    book("2PE", &["2peter", "2pet", "2pe", "2pt"]),
    book("1JN", &["1john", "1jn", "1jhn"]),
    book("2JN", &["2john", "2jn", "2jhn"]),
    book("3JN", &["3john", "3jn", "3jhn"]),
    book("JUD", &["jude", "jud", "jd"]),
    book("REV", &["revelation", "rev", "rv"]),
];

const fn book(id: &'static str, names: &'static [&'static str]) -> EnglishBook {
    EnglishBook { id, names }
}
