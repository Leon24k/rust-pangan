use laravel::auth::{Authenticate, RedirectIfAuthenticated, RequireVerifiedEmail};
use laravel::http::middleware::{PreventRequestForgery, Throttle, ValidateSignature};
use laravel::prelude::*;
use laravel::rate_limit::Limit;
use laravel::routing::resource;

use crate::http::handlers::auth::{
    email_verification_links, email_verifications, password_reset_links, password_resets, registrations, sessions,
};
use crate::http::handlers::watch_items::alert_rules;
use crate::http::handlers::{prices, regions, settings, telegram_links, telegram_webhooks, unsubscribes, watch_items};

pub fn routes(route: &mut Router) {
    route.get("/", prices::index);
    resource!(regions::commodities::{show});
    route
        .get("/berhenti-langganan/{user}/{list}", unsubscribes::create)
        .middleware(ValidateSignature);
    route
        .post("/berhenti-langganan/{user}/{list}", unsubscribes::store)
        .middleware(ValidateSignature)
        .without_middleware::<PreventRequestForgery>();
    route
        .post("/telegram/webhook", telegram_webhooks::store)
        .without_middleware::<PreventRequestForgery>();

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/register", registrations::create);
        route
            .post("/register", registrations::store)
            .middleware(Throttle::per_minute(5).and(Limit::per_hour(20)).bucket("register"));

        route.get("/login", sessions::create);
        route.post("/login", sessions::store);

        route.get("/forgot-password", password_reset_links::create);
        route.post("/forgot-password", password_reset_links::store).middleware(
            Throttle::per_minute(3)
                .and(Limit::per_hour(10))
                .bucket("password-reset-link"),
        );

        route.get("/reset-password/{token}", password_resets::create);
        route
            .post("/reset-password", password_resets::store)
            .middleware(Throttle::per_minute(6).bucket("password-reset"));
    });

    route.middleware(Authenticate).group(|route| {
        route.post("/logout", sessions::destroy);

        route.get("/verify-email", email_verification_links::create);
        route
            .post("/verify-email", email_verification_links::store)
            .middleware(Throttle::per_minute(6).bucket("verification-resend"));
        route
            .get("/verify-email/{id}/{hash}", email_verifications::store)
            .middleware(Throttle::per_minute(6).bucket("verification-verify"));
    });

    route
        .middleware(Authenticate)
        .middleware(RequireVerifiedEmail)
        .group(|route| {
            route.get("/pantauan", watch_items::index);
            route.post("/pantauan", watch_items::store);
            route.delete("/pantauan/{watch_item}", watch_items::destroy);

            route.post("/pantauan/{watch_item}/aturan", alert_rules::store);
            route.put("/pantauan/{watch_item}/aturan/{alert_rule}", alert_rules::update);
            route.delete("/pantauan/{watch_item}/aturan/{alert_rule}", alert_rules::destroy);

            route.get("/pengaturan", settings::edit);
            route.put("/pengaturan", settings::update);

            route.post("/pengaturan/telegram", telegram_links::store);
            route.put("/pengaturan/telegram", telegram_links::update);
            route.delete("/pengaturan/telegram", telegram_links::destroy);
        });

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}
