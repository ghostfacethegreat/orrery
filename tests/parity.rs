//! Fixture-based parity with the Python implementation.
//!
//! The JSON fixtures are produced by the Python CLI's configuration loader.
//! The Rust loader must resolve the same applications for every profile.

use std::path::PathBuf;

use dotbat::config::{Config, LoadOptions};

#[test]
fn config_resolution_matches_python_fixtures() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    for tier in ["minimal", "standard", "full"] {
        let fixture_path = root.join(format!("tests/fixtures/parity-{tier}.json"));
        let fixture: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&fixture_path).unwrap()).unwrap();
        let config = Config::load(LoadOptions {
            root: Some(root.clone()),
            profile: Some(tier.to_string()),
            user_path: Some(root.join("tests/fixtures/does-not-exist.toml")),
        })
        .unwrap();
        assert_eq!(
            config.tier(),
            fixture["tier"].as_str().unwrap(),
            "{tier}: tier"
        );
        assert_eq!(
            config.theme(),
            fixture["theme"].as_str().unwrap(),
            "{tier}: theme"
        );
        assert_eq!(
            config.nvim_profile(),
            fixture["nvim_profile"].as_str().unwrap(),
            "{tier}: nvim profile"
        );
        assert_eq!(
            config.agent(),
            fixture["agent"].as_str().unwrap(),
            "{tier}: agent"
        );
        assert_eq!(
            config.visual_editor(),
            fixture["visual"].as_str().unwrap(),
            "{tier}: visual editor"
        );
        let expected = fixture["applications"].as_object().unwrap();
        for (name, enabled) in expected {
            assert_eq!(
                config.enabled(name),
                enabled.as_bool().unwrap(),
                "{tier}: application {name}"
            );
        }
    }
}
