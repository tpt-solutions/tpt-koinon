use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

/// A named role in the system (e.g. "agent", "auditor", "operator").
pub type Role = String;

/// A named permission (e.g. "transfer", "issue_mandate", "view_audit_log").
pub type Permission = String;

/// RBAC policy: maps roles to sets of permissions, and agents to roles.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RbacPolicy {
    /// role -> set of permissions
    role_permissions: HashMap<Role, HashSet<Permission>>,
    /// agent_id -> set of roles
    agent_roles: HashMap<Uuid, HashSet<Role>>,
}

impl RbacPolicy {
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a role with a set of permissions.
    pub fn define_role(&mut self, role: Role, permissions: Vec<Permission>) {
        self.role_permissions
            .insert(role, permissions.into_iter().collect());
    }

    /// Assign a role to an agent.
    pub fn assign_role(&mut self, agent_id: Uuid, role: Role) {
        self.agent_roles.entry(agent_id).or_default().insert(role);
    }

    /// Remove a role from an agent.
    pub fn revoke_role(&mut self, agent_id: Uuid, role: &str) {
        if let Some(roles) = self.agent_roles.get_mut(&agent_id) {
            roles.remove(role);
        }
    }

    /// Check whether an agent has a specific permission.
    pub fn has_permission(&self, agent_id: &Uuid, permission: &str) -> bool {
        let roles = match self.agent_roles.get(agent_id) {
            Some(r) => r,
            None => return false,
        };
        roles.iter().any(|role| {
            self.role_permissions
                .get(role)
                .map(|perms| perms.contains(permission))
                .unwrap_or(false)
        })
    }

    /// All permissions for an agent (union across all assigned roles).
    pub fn permissions_for(&self, agent_id: &Uuid) -> HashSet<Permission> {
        let roles = match self.agent_roles.get(agent_id) {
            Some(r) => r,
            None => return HashSet::new(),
        };
        let mut perms = HashSet::new();
        for role in roles {
            if let Some(role_perms) = self.role_permissions.get(role) {
                perms.extend(role_perms.iter().cloned());
            }
        }
        perms
    }

    /// All agents with a given role.
    pub fn agents_with_role(&self, role: &str) -> Vec<Uuid> {
        self.agent_roles
            .iter()
            .filter(|(_, roles)| roles.contains(role))
            .map(|(id, _)| *id)
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RbacError {
    #[error("agent {agent} lacks permission '{permission}'")]
    PermissionDenied { agent: Uuid, permission: String },
    #[error("role '{0}' not defined")]
    UndefinedRole(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grant_and_check() {
        let mut policy = RbacPolicy::new();
        policy.define_role(
            "agent".into(),
            vec!["transfer".into(), "view_balance".into()],
        );
        policy.define_role("auditor".into(), vec!["view_audit_log".into()]);

        let alice = Uuid::new_v4();
        let bob = Uuid::new_v4();

        policy.assign_role(alice, "agent".into());
        policy.assign_role(bob, "auditor".into());

        assert!(policy.has_permission(&alice, "transfer"));
        assert!(policy.has_permission(&alice, "view_balance"));
        assert!(!policy.has_permission(&alice, "view_audit_log"));
        assert!(policy.has_permission(&bob, "view_audit_log"));
        assert!(!policy.has_permission(&bob, "transfer"));
    }

    #[test]
    fn revoke_role() {
        let mut policy = RbacPolicy::new();
        policy.define_role("agent".into(), vec!["transfer".into()]);

        let alice = Uuid::new_v4();
        policy.assign_role(alice, "agent".into());
        assert!(policy.has_permission(&alice, "transfer"));

        policy.revoke_role(alice, "agent");
        assert!(!policy.has_permission(&alice, "transfer"));
    }

    #[test]
    fn multi_role_permissions_union() {
        let mut policy = RbacPolicy::new();
        policy.define_role("agent".into(), vec!["transfer".into()]);
        policy.define_role(
            "admin".into(),
            vec!["issue_mandate".into(), "revoke_mandate".into()],
        );

        let alice = Uuid::new_v4();
        policy.assign_role(alice, "agent".into());
        policy.assign_role(alice, "admin".into());

        let perms = policy.permissions_for(&alice);
        assert!(perms.contains("transfer"));
        assert!(perms.contains("issue_mandate"));
        assert!(perms.contains("revoke_mandate"));
    }
}
