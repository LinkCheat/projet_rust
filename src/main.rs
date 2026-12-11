//! Adaptateur HTTP fourni. Le navigateur n'implémente aucune règle du jeu.
use axum::{
    extract::State,
    http::StatusCode,
    response::{Html, IntoResponse},
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use tactical_arena::{
    model::*,
    service::{Shared, View},
};
type ApiResult = Result<Json<View>, (StatusCode, String)>;
fn bad(e: impl ToString) -> (StatusCode, String) {
    (StatusCode::BAD_REQUEST, e.to_string())
}
#[derive(Deserialize)]
struct NewGame {
    seed: Option<u32>,
    blue: People,
    red: People,
    controllers: [Controller; 2],
}
#[derive(Deserialize)]
struct Request {
    revision: u64,
    action: Action,
}
#[derive(Deserialize)]
struct Revision {
    revision: u64,
}
fn seed() -> u32 {
    rand::random::<u32>()
}
async fn state(State(shared): State<Shared>) -> Json<View> {
    Json(shared.session.lock().await.view())
}
async fn new_game(State(shared): State<Shared>, Json(n): Json<NewGame>) -> Json<View> {
    let game = Game::new(n.seed.unwrap_or_else(seed), [n.blue, n.red], n.controllers);
    let mut s = shared.session.lock().await;
    s.replace(game);
    Json(s.view())
}
async fn action(State(shared): State<Shared>, Json(r): Json<Request>) -> ApiResult {
    shared
        .human_turn(r.revision, r.action)
        .await
        .map(Json)
        .map_err(bad)
}
async fn ai_turn(State(shared): State<Shared>, Json(r): Json<Revision>) -> ApiResult {
    shared.ai_turn(r.revision).await.map(Json).map_err(bad)
}
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let shared = Shared::new(Game::new(
        seed(),
        [People::Romans, People::Romans],
        [
            Controller::Human,
            Controller::Ai {
                difficulty: Difficulty::Recruit,
                parallel: true,
            },
        ],
    ));
    let app = Router::new()
        .route(
            "/",
            get(|| async { Html(include_str!("../web/index.html")) }),
        )
        .route(
            "/style.css",
            get(|| async {
                (
                    [(axum::http::header::CONTENT_TYPE, "text/css; charset=utf-8")],
                    include_str!("../web/style.css"),
                )
                    .into_response()
            }),
        )
        .route(
            "/app.js",
            get(|| async {
                (
                    [(
                        axum::http::header::CONTENT_TYPE,
                        "application/javascript; charset=utf-8",
                    )],
                    include_str!("../web/app.js"),
                )
                    .into_response()
            }),
        )
        .route("/api/state", get(state))
        .route("/api/new", post(new_game))
        .route("/api/action", post(action))
        .route("/api/ai", post(ai_turn))
        .with_state(shared);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:8080").await?;
    println!("Tactical Arena — ouvrir http://127.0.0.1:8080 dans un navigateur.");
    axum::serve(listener, app).await?;
    Ok(())
}
