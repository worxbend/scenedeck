use std::sync::Arc;

use super::{load_dial, security_for};
use crate::controller::dependencies::ControllerDependencies;
use crate::controller::test_support::deps::{
    NoPassword, NoServices, StaticConfigProvider, UnusableConfigProvider,
};
use crate::domain::connection::id::ConnectionId;
use crate::domain::connection::tls::ConnectionSecurity;
use crate::fl;
use crate::infra::error::AppError;
use crate::infra::i18n::LANGUAGE_LOADER;
use crate::storage::config::{AppConfig, SavedConnection};

#[test]
fn an_unusable_config_stops_the_dial() {
    let dependencies =
        ControllerDependencies::new(Arc::new(UnusableConfigProvider), Arc::new(NoServices));
    assert!(matches!(
        load_dial(&dependencies),
        Err(AppError::Storage(_))
    ));
}

#[test]
fn a_selected_id_missing_from_the_profiles_does_not_dial() {
    let config = AppConfig {
        connections: vec![SavedConnection {
            id: ConnectionId::from("studio"),
            name: "Studio".into(),
            obs: Default::default(),
            security: ConnectionSecurity {
                tls: true,
                ..ConnectionSecurity::default()
            },
        }],
        ..AppConfig::default()
    };
    match security_for(&config) {
        Err(AppError::Connection(detail))
            if detail == fl!(LANGUAGE_LOADER, "controller-endpoint-invalid") => {}
        other => panic!("missing profile must not dial, got {other:?}"),
    }
    let dependencies =
        ControllerDependencies::new(Arc::new(StaticConfigProvider(config)), Arc::new(NoServices));
    assert!(matches!(
        load_dial(&dependencies),
        Err(AppError::Connection(_))
    ));
}

#[test]
fn an_empty_profile_list_keeps_cleartext_security() {
    let config = AppConfig::default();
    let Ok(security) = security_for(&config) else {
        panic!("an empty profile list synthesizes the selected connection");
    };
    assert!(!security.tls);
    let dependencies =
        ControllerDependencies::new(Arc::new(StaticConfigProvider(config)), Arc::new(NoPassword));
    let Ok(dial) = load_dial(&dependencies) else {
        panic!("an empty profile list still dials");
    };
    assert!(!dial.security.tls);
}
