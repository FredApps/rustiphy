//! Push notifications. Nothing in a body is read before its signature or token
//! is checked, and a body only ever selects repositories already declared.

use std::sync::Arc;

use axum::http::HeaderMap;
use serde_json::{Value, json};

use crate::App;
use crate::crypto::{hmac_hex, same};
use crate::error::AppError;
use crate::git::remote_id;
use crate::sync;
use crate::tenant::{GitHost, Integration, RepoKey};

/// Secret of an integration, derived so that the store holds nothing to steal.
pub fn secret(app: &App, integration_id: &str) -> String {
    hmac_hex(
        app.config.secrets.master_key.expose().as_bytes(),
        format!("webhook:{integration_id}").as_bytes(),
    )
}

fn header<'a>(headers: &'a HeaderMap, name: &str) -> &'a str {
    headers
        .get(name)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
}

/// The integration `id` once the sender has proved it knows the secret.
fn verify(
    app: &App,
    host: GitHost,
    id: &str,
    headers: &HeaderMap,
    body: &[u8],
) -> Result<Integration, AppError> {
    let secret = secret(app, id);
    let proven = match host {
        GitHost::Github => {
            let expected = format!("sha256={}", hmac_hex(secret.as_bytes(), body));
            same(header(headers, "x-hub-signature-256"), &expected)
        }
        GitHost::Gitlab => same(header(headers, "x-gitlab-token"), &secret),
    };
    app.store
        .integration(id)?
        .filter(|i| proven && i.host == host)
        .ok_or(AppError::Unauthorized)
}

struct Push {
    remote: String,
    branch: String,
}

/// `None` for an event that moves no branch.
fn parse(host: GitHost, headers: &HeaderMap, body: &[u8]) -> Result<Option<Push>, AppError> {
    let (event, wanted, url) = match host {
        GitHost::Github => ("x-github-event", "push", "/repository/clone_url"),
        GitHost::Gitlab => ("x-gitlab-event", "Push Hook", "/project/git_http_url"),
    };
    if header(headers, event) != wanted {
        return Ok(None);
    }
    let body: Value = serde_json::from_slice(body)
        .map_err(|_| AppError::invalid("the body is not JSON: choose application/json"))?;
    let text = |at: &str| body.pointer(at).and_then(Value::as_str);
    let zeros = |s: &str| !s.is_empty() && s.bytes().all(|b| b == b'0');
    if text("/after").is_some_and(zeros) {
        // The branch was deleted.
        return Ok(None);
    }
    let branch = text("/ref").and_then(|r| r.strip_prefix("refs/heads/"));
    let remote = text(url).ok_or_else(|| AppError::invalid("the push names no repository"))?;
    Ok(branch.map(|branch| Push {
        remote: remote.to_owned(),
        branch: branch.to_owned(),
    }))
}

pub fn receive(
    app: &Arc<App>,
    host: GitHost,
    id: &str,
    headers: &HeaderMap,
    body: &[u8],
) -> Result<Value, AppError> {
    let integration = verify(app, host, id, headers, body)?;
    let Some(push) = parse(host, headers, body)? else {
        return Ok(json!({ "queued": [], "note": "event ignored" }));
    };
    let org = app.store.org(&integration.org)?;
    let pushed = remote_id(&push.remote);
    let mut queued = Vec::new();
    for (workspace, ws) in &org.workspaces {
        for (repo, r) in &ws.repos {
            if pushed.is_none() || remote_id(&r.remote) != pushed || r.branch != push.branch {
                continue;
            }
            let key = RepoKey {
                org: org.slug.clone(),
                workspace: workspace.clone(),
                repo: repo.clone(),
            };
            sync::enqueue(app, key, host.as_str())?;
            queued.push(format!("{workspace}/{repo}"));
        }
    }
    Ok(json!({ "queued": queued }))
}
