fn main() {
    translations();
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        println!("cargo:rerun-if-changed=assets/windows.rc");
        println!("cargo:rerun-if-changed=assets/duskcode.ico");
        embed_resource::compile("assets/windows.rc", embed_resource::NONE)
            .manifest_required()
            .expect("Windows icon resource");
    }
}

fn catalog(locale: &str) -> std::collections::BTreeMap<String, String> {
    let file = format!("locales/{locale}.json");
    println!("cargo:rerun-if-changed={file}");
    serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap()
}
fn translations() {
    println!("cargo:rerun-if-changed=locales");
    let mut codes = vec!["en".to_string()];
    for entry in std::fs::read_dir("locales").unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|x| x != "json") {
            continue;
        }
        let code = path.file_stem().unwrap().to_str().unwrap();
        assert!(code.bytes().all(|c| c.is_ascii_lowercase() || c == b'-'));
        if code != "en" {
            codes.push(code.to_owned());
        }
    }
    codes[1..].sort();
    let catalogs: Vec<_> = codes.iter().map(|code| catalog(code)).collect();
    let en = &catalogs[0];
    let mut variants = String::new();
    let mut languages = String::new();
    for (i, (code, locale)) in codes.iter().zip(&catalogs).enumerate() {
        assert!(en.keys().eq(locale.keys()), "Key mismatch in {code}");
        let name = &locale["LANGUAGE_NAME"];
        languages.push_str(&format!("(Language({i}),{name:?}),"));
        variants.push_str(&format!("{code:?}=>Language({i}),"));
    }
    let mut keys = String::new();
    let mut shared = String::new();
    for (key, english) in en {
        if key == "LANGUAGE_NAME" {
            continue;
        }
        let values: Vec<_> = catalogs.iter().map(|locale| &locale[key]).collect();
        for value in &values {
            assert!(!value.is_empty(), "Missing translation: {key}");
            for arg in ["{}", "{n}"] {
                assert_eq!(
                    english.matches(arg).count(),
                    value.matches(arg).count(),
                    "Placeholder mismatch in {key}"
                );
            }
        }
        keys.push_str(&format!("pub const {key}: Text=Text(&{values:?});\n"));
        shared.push_str(&format!("{english:?}=>{key}.get(),\n"));
    }
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    std::fs::write(
        out.join("catalog.rs"),
        format!(
            r#"
        pub const LANGUAGES:&[(Language,&str)]=&[{languages}];
        const CODES:&[&str]=&{codes:?};
        fn language(code:&str)->Language {{ match code {{{variants} _=>Language(0)}} }}
        {keys}
        pub fn shared(s:&str)->&str {{match s {{{shared} _=>s}}}}
    "#
        ),
    )
    .unwrap();
}
