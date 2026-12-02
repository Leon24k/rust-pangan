use laravel::http::middleware::PreventRequestForgery;
use laravel::prelude::*;
use laravel::routing::resource;

use crate::http::handlers::{prices, regions};

pub fn routes(route: &mut Router) {
    route.get("/", prices::index);
    resource!(regions::commodities::{show});

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}
