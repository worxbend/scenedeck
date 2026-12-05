//! Readiness plans belong to the actual connection, independently of collection.
use super::AppConfig;
use crate::domain::connection::{endpoint::ObsEndpoint, id::ConnectionId};
use crate::domain::diagnostics::preflight::PreflightPlan;

impl AppConfig {
    pub(crate) fn preflight_plan(
        &self,
        connection: &ConnectionId,
        endpoint: &ObsEndpoint,
    ) -> Option<&PreflightPlan> {
        let mut matches = self
            .preflight_plans
            .iter()
            .filter(|saved| &saved.connection == connection && &saved.endpoint == endpoint);
        let saved = matches.next()?;
        matches.next().is_none().then_some(&saved.plan)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::diagnostics::preflight::SavedPreflight;

    fn endpoint(text: &str) -> ObsEndpoint {
        text.parse().unwrap()
    }

    fn connection(text: &str) -> ConnectionId {
        text.into()
    }

    #[test]
    fn plans_round_trip_with_connection_and_endpoint_isolation() {
        let mut config: AppConfig = serde_json::from_str("{}").unwrap();
        assert!(config.preflight_plans.is_empty());
        let plan = PreflightPlan {
            expected_collection: "Podcast".into(),
            manual_items: vec!["Guests ready".into()],
            ..Default::default()
        };
        let studio = endpoint("studio:4455");
        config.preflight_plans.push(SavedPreflight {
            connection: connection("one"),
            endpoint: studio.clone(),
            plan: plan.clone(),
        });
        let encoded = serde_json::to_string(&config).unwrap();
        let parsed: AppConfig = serde_json::from_str(&encoded).unwrap();
        assert_eq!(
            parsed.preflight_plan(&connection("one"), &studio),
            Some(&plan)
        );
        assert!(parsed.preflight_plan(&connection("two"), &studio).is_none());
        assert!(parsed
            .preflight_plan(&connection("one"), &endpoint("laptop:4455"))
            .is_none());
        config
            .preflight_plans
            .push(config.preflight_plans[0].clone());
        assert!(
            config.preflight_plan(&connection("one"), &studio).is_none(),
            "ambiguous plans must not silently select one"
        );
    }
}
