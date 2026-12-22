//! What each plan allows. The server is the only place where this is enforced.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Plan {
    /// The local CLI. An organization on it can prepare one repository here, not query it.
    #[default]
    Free,
    Pro,
    Team,
}

impl Plan {
    pub const ALL: [Self; 3] = [Self::Free, Self::Pro, Self::Team];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Free => "free",
            Self::Pro => "pro",
            Self::Team => "team",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.as_str() == name)
    }

    pub fn euros_per_month(self) -> u32 {
        match self {
            Self::Free => 0,
            Self::Pro => 10,
            Self::Team => 20,
        }
    }

    fn limit(self, resource: Resource) -> usize {
        match (self, resource) {
            (Self::Free, Resource::ApiKeys | Resource::Integrations) => 0,
            (Self::Free, _) => 1,
            (Self::Pro, _) => 10,
            (Self::Team, Resource::Members) => 100,
            (Self::Team, _) => 30,
        }
    }
}

/// What a plan counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Resource {
    Members,
    Repos,
    Workspaces,
    ApiKeys,
    Integrations,
}

impl Resource {
    pub const ALL: [Self; 5] = [
        Self::Members,
        Self::Repos,
        Self::Workspaces,
        Self::ApiKeys,
        Self::Integrations,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Members => "members",
            Self::Repos => "repositories",
            Self::Workspaces => "workspaces",
            Self::ApiKeys => "active API keys",
            Self::Integrations => "webhook integrations",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Edition {
    #[default]
    Cloud,
    /// A private server: plans exist but limit nothing.
    SelfHostedUnlimited,
}

impl Edition {
    /// `None` means no limit.
    pub fn limit(self, plan: Plan, resource: Resource) -> Option<usize> {
        (self == Self::Cloud).then(|| plan.limit(resource))
    }

    /// Whether the plan includes hosted queries and syncs.
    pub fn hosts(self, plan: Plan) -> bool {
        self == Self::SelfHostedUnlimited || plan != Plan::Free
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error(
    "quota reached: {used}/{limit} {} on the {} plan; remove some or upgrade",
    resource.label(),
    plan.as_str()
)]
pub struct QuotaError {
    pub resource: Resource,
    pub used: usize,
    pub limit: usize,
    pub plan: Plan,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_are_the_published_ones() {
        let limits = |p: Plan| Resource::ALL.map(|r| Edition::Cloud.limit(p, r).unwrap());
        // members, repositories, workspaces, keys, integrations
        assert_eq!(limits(Plan::Free), [1, 1, 1, 0, 0]);
        assert_eq!(limits(Plan::Pro), [10; 5]);
        assert_eq!(limits(Plan::Team), [100, 30, 30, 30, 30]);
        assert_eq!(Plan::ALL.map(Plan::euros_per_month), [0, 10, 20]);
        assert_eq!(
            Edition::SelfHostedUnlimited.limit(Plan::Free, Resource::Repos),
            None
        );
        assert!(!Edition::Cloud.hosts(Plan::Free));
    }
}
