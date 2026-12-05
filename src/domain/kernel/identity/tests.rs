use super::*;

fn reference(name: &str, uuid: Option<&str>) -> ObsRef<String> {
    ObsRef {
        name: name.into(),
        uuid: uuid.and_then(ObsUuid::parse),
    }
}

#[test]
fn a_name_is_stored_as_the_plain_string_and_keys_maps_by_str() {
    let scene = SceneName::from("Main");
    assert_eq!(serde_json::to_string(&scene).unwrap(), r#""Main""#);
    assert_eq!(
        serde_json::from_str::<SceneName>(r#""Main""#).unwrap(),
        scene
    );
    let mut levels = std::collections::HashMap::new();
    levels.insert(InputName::from("Mic"), 1);
    assert_eq!(levels.get("Mic"), Some(&1));
    assert_eq!(scene.to_string(), "Main");
}

#[test]
fn a_uuid_carries_identity_only_when_it_is_neither_empty_nor_nil() {
    assert_eq!(ObsUuid::parse(""), None);
    assert_eq!(ObsUuid::parse(NIL_UUID), None);
    assert_eq!(
        ObsUuid::parse("00000000-0000-0000-0000-000000000001").as_deref(),
        Some("00000000-0000-0000-0000-000000000001")
    );
}

#[test]
fn a_reference_keeps_its_stored_shape_and_refuses_a_uuid_without_identity() {
    let stored = r#"{"name":"Mic","uuid":"mic-1"}"#;
    let parsed: ObsRef<String> = serde_json::from_str(stored).unwrap();
    assert_eq!(parsed, reference("Mic", Some("mic-1")));
    assert_eq!(serde_json::to_string(&parsed).unwrap(), stored);
    assert_eq!(
        serde_json::to_string(&reference("Mic", None)).unwrap(),
        r#"{"name":"Mic","uuid":null}"#
    );
    for empty in [
        r#"{"name":"Mic","uuid":""}"#,
        &stored.replace("mic-1", NIL_UUID),
    ] {
        assert!(serde_json::from_str::<ObsRef<String>>(empty).is_err());
    }
}

/// An observed object as a context reports it, with a name of its own type.
struct Observed(SceneName, Option<ObsUuid>);

impl ObsIdentified for Observed {
    fn obs_name(&self) -> &str {
        &self.0
    }

    fn obs_uuid(&self) -> Option<&ObsUuid> {
        self.1.as_ref()
    }
}

#[test]
fn a_target_from_an_observed_object_keeps_its_current_name_and_identity() {
    for uuid in [Some("scene-1"), None] {
        let observed = Observed("Main".into(), uuid.and_then(ObsUuid::parse));
        assert_eq!(
            ActionTarget::from_observed(&observed),
            reference("Main", uuid)
        );
    }
}

#[test]
fn a_known_uuid_never_falls_back_to_a_name() {
    let cases = [
        (reference("Mic", Some("one")), "Renamed", Some("one"), true),
        (reference("Mic", Some("one")), "Mic", Some("two"), false),
        (reference("Mic", Some("one")), "Mic", None, false),
        (reference("Mic", None), "Mic", None, true),
        (reference("Mic", None), "Mic", Some("one"), false),
        (reference("Mic", None), "Other", None, false),
    ];
    for (target, name, uuid, expected) in cases {
        assert_eq!(
            target.matches(name, uuid),
            expected,
            "{target:?} vs {name} {uuid:?}"
        );
    }
}

#[derive(Debug, PartialEq)]
enum Outcome {
    Unique(String),
    Missing,
    Ambiguous,
}

fn outcome(resolution: Resolution<'_, ObsRef<String>>) -> Outcome {
    match resolution {
        Resolution::Unique(found) => Outcome::Unique(found.name.clone()),
        Resolution::Missing => Outcome::Missing,
        Resolution::Ambiguous => Outcome::Ambiguous,
    }
}

#[test]
fn resolution_needs_exactly_one_identity_match_and_a_unique_name() {
    let cases = [
        (
            "rename by uuid",
            reference("Old", Some("one")),
            vec![reference("Renamed", Some("one"))],
            Outcome::Unique("Renamed".into()),
        ),
        (
            "name reused with a new uuid",
            reference("Old", Some("one")),
            vec![reference("Old", Some("two"))],
            Outcome::Missing,
        ),
        (
            "duplicate uuid",
            reference("Old", Some("one")),
            vec![
                reference("Old", Some("one")),
                reference("Copy", Some("one")),
            ],
            Outcome::Ambiguous,
        ),
        (
            "duplicate name",
            reference("Mic", Some("one")),
            vec![reference("Mic", Some("one")), reference("Mic", Some("two"))],
            Outcome::Ambiguous,
        ),
        (
            "name-only target",
            reference("Mic", None),
            vec![reference("Mic", None), reference("Camera", None)],
            Outcome::Unique("Mic".into()),
        ),
        (
            "name-only target after OBS reported a uuid",
            reference("Mic", None),
            vec![reference("Mic", Some("one"))],
            Outcome::Missing,
        ),
        (
            "duplicate name-only objects",
            reference("Mic", None),
            vec![reference("Mic", None), reference("Mic", None)],
            Outcome::Ambiguous,
        ),
        (
            "empty inventory",
            reference("Mic", None),
            vec![],
            Outcome::Missing,
        ),
    ];
    for (case, target, items, expected) in cases {
        assert_eq!(outcome(resolve(&items, &target)), expected, "{case}");
    }
}

#[test]
fn a_set_is_distinct_only_when_no_two_targets_share_a_name_or_an_identity() {
    let cases = [
        ("empty", vec![], true),
        (
            "different names and uuids",
            vec![
                reference("Mic", Some("one")),
                reference("Desk", Some("two")),
            ],
            true,
        ),
        (
            "same name, different uuids",
            vec![reference("Mic", Some("one")), reference("Mic", Some("two"))],
            false,
        ),
        (
            "same uuid, different names",
            vec![
                reference("Mic", Some("one")),
                reference("Desk", Some("one")),
            ],
            false,
        ),
        (
            "name-only and identified with one name",
            vec![reference("Mic", None), reference("Mic", Some("one"))],
            false,
        ),
        (
            "different name-only targets",
            vec![reference("Mic", None), reference("Desk", None)],
            true,
        ),
    ];
    for (case, targets, expected) in cases {
        let targets: Vec<&ObsRef<String>> = targets.iter().collect();
        assert_eq!(targets_distinct(&targets), expected, "{case}");
    }
}
