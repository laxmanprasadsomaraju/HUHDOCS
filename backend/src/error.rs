use axum::{http::StatusCode, response::{IntoResponse, Response}, Json};
use serde_json::json;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("unauthorized")]
    Unauthorized,
    #[error("forbidden: {0}")]
    Forbidden(String),
    #[error("not found")]
    NotFound,
    #[error("bad request: {0}")]
    BadRequest(String),
    #[error("conflict: {0}")]
    Conflict(String),
    #[error("limit reached: {0}")]
    Limit(String),
    #[error("{0}")]
    Billing(String),
    #[error("too many requests")]
    RateLimited,
    #[error(transparent)]
    Db(#[from] sqlx::Error),
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

pub type AppResult<T> = Result<T, AppError>;

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, code) = match &self {
            AppError::Unauthorized => (StatusCode::UNAUTHORIZED, "unauthorized"),
            AppError::Forbidden(_) => (StatusCode::FORBIDDEN, "forbidden"),
            // Cross-tenant lookups return 404 (not 403) so object existence is not leaked.
            AppError::NotFound => (StatusCode::NOT_FOUND, "not_found"),
            AppError::BadRequest(_) => (StatusCode::BAD_REQUEST, "bad_request"),
            AppError::Conflict(_) => (StatusCode::CONFLICT, "conflict"),
            AppError::Limit(_) => (StatusCode::PAYMENT_REQUIRED, "plan_limit"),
            AppError::Billing(_) => (StatusCode::PAYMENT_REQUIRED, "billing_required"),
            AppError::RateLimited => (StatusCode::TOO_MANY_REQUESTS, "rate_limited"),
            AppError::Db(sqlx::Error::RowNotFound) => (StatusCode::NOT_FOUND, "not_found"),
            AppError::Db(e) => {
                if let Some(db) = e.as_database_error() {
                    if db.is_unique_violation() {
                        return (StatusCode::CONFLICT, Json(json!({"error":"conflict","message":"already exists"}))).into_response();
                    }
                }
                tracing::error!(error=%e, "db error");
                (StatusCode::INTERNAL_SERVER_ERROR, "internal")
            }
            AppError::Other(e) => {
                tracing::error!(error=%e, "internal error");
                (StatusCode::INTERNAL_SERVER_ERROR, "internal")
            }
        };
        let message = match &self {
            AppError::Db(_) | AppError::Other(_) => "internal error".to_string(),
            other => other.to_string(),
        };
        (status, Json(json!({ "error": code, "message": message }))).into_response()
    }
}
