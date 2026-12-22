use axum::extract::Path;
use axum::{Json, Router, routing::get, routing::post};

/// Same name as the contract's schema: not a link by itself.
pub struct User {
    pub id: String,
    pub email: String,
}

pub fn routes() -> Router {
    Router::new()
        .route("/users", post(create_user))
        .route("/users/{id}", get(get_user))
}

async fn create_user(Json(email): Json<String>) -> String {
    store(User { id: String::new(), email })
}

async fn get_user(Path(id): Path<String>) -> String {
    find(&id).map(|u| u.email).unwrap_or_default()
}

fn store(user: User) -> String {
    user.id
}

fn find(id: &str) -> Option<User> {
    Some(User {
        id: id.to_owned(),
        email: format!("{id}@demo.test"),
    })
}
