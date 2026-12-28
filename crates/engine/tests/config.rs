use gestures_engine::*;
#[test]
fn defaults_match_spec() {
    let spec = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/app-spec.md"
    ))
    .unwrap();
    let json = spec
        .split("```json")
        .nth(1)
        .unwrap()
        .split("```")
        .next()
        .unwrap();
    let expected: serde_json::Value = serde_json::from_str(json).unwrap();
    assert_eq!(
        default_config(),
        serde_json::from_value::<Config>(expected).unwrap()
    );
    assert!(validate(&Config::default()).is_empty());
}
#[test]
fn roundtrip_custom_and_unknown_fields() {
    let mut c = Config::default();
    c.bindings.insert(
        "edge_left".into(),
        Action::Adjust {
            target: AdjustTarget::Custom {
                increase: "Ctrl+Shift+T".into(),
                decrease: "Ctrl+W".into(),
            },
            step: 2.,
            reverse: true,
        },
    );
    let mut json = serde_json::to_value(&c).unwrap();
    assert_eq!(json["bindings"]["edge_left"]["target"], "custom");
    assert_eq!(json["bindings"]["edge_left"]["increase"], "Ctrl+Shift+T");
    json["future"] = true.into();
    assert_eq!(serde_json::from_value::<Config>(json).unwrap(), c);
}
#[test]
fn scroll_targets_roundtrip() {
    let mut c = Config::default();
    for (target, json) in [
        (AdjustTarget::ScrollH, "scroll_h"),
        (AdjustTarget::ScrollV, "scroll_v"),
    ] {
        c.bindings.insert(
            "edge_left".into(),
            Action::Adjust {
                target,
                step: 3.,
                reverse: false,
            },
        );
        let value = serde_json::to_value(&c).unwrap();
        assert_eq!(value["bindings"]["edge_left"]["target"], json);
        assert_eq!(serde_json::from_value::<Config>(value).unwrap(), c);
    }
    assert!(adjust_targets().iter().any(|i| i.target == "scroll_v"));
}
#[test]
fn validation() {
    for (id, a) in [
        (
            "edge_left",
            Action::Keys {
                keys: "Ctrl+A".into(),
            },
        ),
        (
            "tap3",
            Action::Adjust {
                target: AdjustTarget::Volume,
                step: 0.,
                reverse: false,
            },
        ),
        (
            "tap3",
            Action::Keys {
                keys: "Ctrl+NotAKey".into(),
            },
        ),
        (
            "tap3",
            Action::Preset {
                name: "bogus".into(),
            },
        ),
        ("bogus", Action::None),
    ] {
        let mut c = Config::default();
        c.bindings.insert(id.into(), a);
        assert!(!validate(&c).is_empty());
    }
    let c = Config {
        edge_width_mm: f64::NAN,
        ..Config::default()
    };
    assert!(!validate(&c).is_empty());
}
#[test]
fn missing_bad_and_atomic_replacement() {
    let dir = std::env::temp_dir().join(format!("gestures-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.json");
    assert_eq!(load_from(&path), (Config::default(), None));
    std::fs::write(&path, "{broken").unwrap();
    let (c, w) = load_from(&path);
    assert_eq!(c, Config::default());
    assert!(w.is_some());
    assert!(path.with_extension("json.bad").exists());
    save_to(&c, &path).unwrap();
    let mut c = c;
    c.drag3 = true;
    save_to(&c, &path).unwrap();
    assert_eq!(load_from(&path), (c, None));
    assert!(!path.with_extension("json.tmp").exists());
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn problems_describe_the_validation_errors() {
    let mut c = Config::default();
    c.version = 2;
    c.edge_width_mm = 0.;
    c.bindings.insert(
        "edge_left".into(),
        Action::Keys {
            keys: "Ctrl+A".into(),
        },
    );
    c.bindings.insert(
        "tap3".into(),
        Action::Preset {
            name: "bogus".into(),
        },
    );
    c.bindings.insert("bogus".into(), Action::None);
    let found = problems(&c);
    // Unknown triggers come first: bindings is sorted by id, and "bogus" sorts before the rest.
    assert_eq!(
        found,
        vec![
            Problem::UnsupportedVersion,
            Problem::NotPositive("edge_width_mm"),
            Problem::UnknownTrigger("bogus".into()),
            Problem::WrongActionKind("edge_left".into()),
            Problem::UnknownPreset {
                trigger: "tap3".into(),
                preset: "bogus".into()
            },
        ]
    );
    assert_eq!(
        validate(&c),
        found.iter().map(ToString::to_string).collect::<Vec<_>>()
    );
    assert_eq!(validate(&c)[0], "Unsupported config version");
    assert_eq!(validate(&c)[1], "edge_width_mm must be positive and finite");

    let mut c = Config::default();
    c.bindings.insert(
        "tap4".into(),
        Action::Keys {
            keys: "Ctrl+wat".into(),
        },
    );
    assert_eq!(
        problems(&c),
        vec![Problem::Chord {
            trigger: "tap4".into(),
            chord: "Ctrl+wat".into(),
            error: ChordError::UnknownKey("wat".into())
        }]
    );
    assert_eq!(validate(&c), vec!["tap4: Unknown key: wat"]);
}
#[test]
fn config_issues_keep_their_english_text() {
    let dir = std::env::temp_dir().join(format!("gestures-issue-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.json");
    std::fs::write(&path, "{broken").unwrap();
    let (c, issue) = load_from_detailed(&path);
    assert_eq!(c, Config::default());
    let issue = issue.unwrap();
    assert!(matches!(
        issue,
        ConfigIssue::Invalid {
            ref problems,
            parse_error: Some(_),
            backup_failed: None
        } if problems.is_empty()
    ));
    assert!(issue.to_string().starts_with("Invalid config: "));

    let mut bad = Config::default();
    bad.version = 3;
    std::fs::write(&path, serde_json::to_vec(&bad).unwrap()).unwrap();
    let (_, issue) = load_from_detailed(&path);
    assert_eq!(
        issue,
        Some(ConfigIssue::Invalid {
            problems: vec![Problem::UnsupportedVersion],
            parse_error: None,
            backup_failed: None
        })
    );
    assert_eq!(
        issue.unwrap().to_string(),
        "Invalid config: Unsupported config version"
    );
    std::fs::remove_dir_all(dir).unwrap();
}
