//! Formato JSON y conversión de errores HTTP para los módulos web.

use axum::{Json, http::StatusCode, response::{IntoResponse, Response}};
use serde::Serialize;
use utoipa::ToSchema;

#[derive(Debug)]
pub(crate) struct ApiError {
    pub(crate) status: StatusCode,
    message: &'static str,
}

/// Error de validación, búsqueda o acceso a servicios y datos.
#[derive(Serialize, ToSchema)]
pub(crate) struct ErrorBody {
    #[schema(example = "La tarea ya no existe.")]
    error: &'static str,
}

impl ApiError {
    pub(crate) fn invalid(message: &'static str) -> Self {
        Self { status: StatusCode::BAD_REQUEST, message }
    }

    pub(crate) fn not_found(message: &'static str) -> Self {
        Self { status: StatusCode::NOT_FOUND, message }
    }

    pub(crate) fn bad_gateway(message: &'static str) -> Self {
        Self { status: StatusCode::BAD_GATEWAY, message }
    }

    pub(crate) fn busy() -> Self {
        Self { status: StatusCode::TOO_MANY_REQUESTS, message: "Espera un momento antes de volver a ejecutar." }
    }

    pub(crate) fn forbidden(message: &'static str) -> Self {
        Self { status: StatusCode::FORBIDDEN, message }
    }

    pub(crate) fn unavailable(message: &'static str) -> Self {
        Self { status: StatusCode::SERVICE_UNAVAILABLE, message }
    }

    pub(crate) fn gateway_timeout(message: &'static str) -> Self {
        Self { status: StatusCode::GATEWAY_TIMEOUT, message }
    }

    pub(crate) fn internal() -> Self {
        Self { status: StatusCode::INTERNAL_SERVER_ERROR, message: "No se pudo acceder a la base de datos." }
    }
}

impl From<rusqlite::Error> for ApiError {
    fn from(error: rusqlite::Error) -> Self {
        eprintln!("Error SQLite: {error}");
        Self::internal()
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, Json(ErrorBody { error: self.message })).into_response()
    }
}

