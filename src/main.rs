use std::{env, str::FromStr};

use askama::Template;
use axum::{
    Router,
    extract::State,
    http::{StatusCode, header},
    response::{Html, IntoResponse, Response},
    routing::get,
};
use sqlx::{
    SqlitePool,
    sqlite::{SqliteConnectOptions, SqlitePoolOptions},
};

#[derive(Template)]
#[template(path = "tv.html")]
struct TvPage;

#[derive(Template)]
#[template(path = "admin.html")]
struct AdminPage;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let addr = env::var("LISTEN_ADDR").unwrap_or_else(|_| "0.0.0.0:8080".into());
    let db_url = env::var("DATABASE_URL").unwrap_or_else(|_| "sqlite://data/calendar.db".into());

    let pool = connect(&db_url).await?;
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    println!("calenDAr listening on http://{addr}");
    axum::serve(listener, app(pool)).await?;
    Ok(())
}

/// Opens (and creates if missing) the SQLite database, then runs migrations.
async fn connect(url: &str) -> Result<SqlitePool, Box<dyn std::error::Error>> {
    let opts = SqliteConnectOptions::from_str(url)?.create_if_missing(true);
    if let Some(dir) = opts
        .get_filename()
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
    {
        std::fs::create_dir_all(dir)?;
    }
    let pool = SqlitePoolOptions::new().connect_with(opts).await?;
    sqlx::migrate!().run(&pool).await?;
    Ok(pool)
}

fn app(pool: SqlitePool) -> Router {
    Router::new()
        .route("/tv", get(|| page(TvPage)))
        .route("/admin", get(|| page(AdminPage)))
        .route("/api/health", get(health))
        // Embedded so the deploy stays a single binary.
        .route(
            "/static/app.css",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/css")],
                    include_str!("../static/app.css"),
                )
            }),
        )
        .with_state(pool)
}

async fn page(t: impl Template) -> Response {
    match t.render() {
        Ok(html) => Html(html).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn health(State(pool): State<SqlitePool>) -> (StatusCode, &'static str) {
    match sqlx::query("SELECT 1").execute(&pool).await {
        Ok(_) => (StatusCode::OK, "ok"),
        Err(_) => (StatusCode::SERVICE_UNAVAILABLE, "db unavailable"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    async fn get_body(path: &str) -> (StatusCode, String) {
        let pool = connect("sqlite::memory:").await.unwrap();
        let res = app(pool)
            .oneshot(Request::get(path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        let status = res.status();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        (status, String::from_utf8(bytes.to_vec()).unwrap())
    }

    #[tokio::test]
    async fn routes_respond() {
        assert_eq!(get_body("/api/health").await, (StatusCode::OK, "ok".into()));

        let (status, tv) = get_body("/tv").await;
        assert_eq!(status, StatusCode::OK);
        assert!(tv.contains("/static/app.css"));

        let (status, admin) = get_body("/admin").await;
        assert_eq!(status, StatusCode::OK);
        assert!(admin.contains("Admin"));

        assert_eq!(get_body("/nope").await.0, StatusCode::NOT_FOUND);
    }
}
