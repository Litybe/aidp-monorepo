//! Names and messages of `GET /api/providers/:id/models`, the catalog of one provider.

/// First path segment of the route, after `/api`.
pub const SEGMENT_PROVIDERS: &str = "providers";
/// Last segment of the route.
pub const SEGMENT_MODELS: &str = "models";
pub const PROVIDER_NOT_FOUND: &str = "provider not found";
