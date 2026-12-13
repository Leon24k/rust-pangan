# Harga Pangan Watcher

Price alerts for warung owners and caterers. The app imports daily food prices for 110 Indonesian cities, shows each city's price board and a chart per commodity, and lets users watch commodities. When a watched price moves past a user's rule, they get an email, a Telegram message, or both. Every Saturday morning they get a weekly digest.

Built with Laravel for Rust 0.1.4 (beta), PostgreSQL, and Inertia with React, TypeScript, and Tailwind.

## Data source

Prices come from [PIHPS Nasional](https://www.bi.go.id/hargapangan), Bank Indonesia's national strategic food price information center. They are average retail prices per market type, so they can differ from what a supplier charges. Every page, email, and Telegram message credits "PIHPS Nasional, Bank Indonesia". The importer waits `PIHPS_REQUEST_DELAY` seconds (3 by default) between requests and identifies itself with `PIHPS_USER_AGENT`.

## Local development

You need Rust, Node.js, and a PostgreSQL server, such as one from [DBngin](https://dbngin.com), with an empty `harga_pangan` database.

```shell
cargo run -- key:generate        # creates .env from .env.example with an APP_KEY
npm install
cargo run -- migrate
cargo run -- pihps:sync          # commodities and cities
cargo run -- prices:backfill --from 2026-06-01 --to 2026-12-02
npm run dev                      # web server, queue worker, and Vite
```

Point `DATABASE_URL` in `.env` at your database if it isn't `postgres://postgres@127.0.0.1/harga_pangan`. With `MAIL_MAILER=log`, emails are written to the log instead of sent. To try the Telegram bot locally, create a bot with [@BotFather](https://t.me/BotFather), set `TELEGRAM_BOT_TOKEN` and `TELEGRAM_BOT_USERNAME` in `.env`, and run `cargo run -- telegram:poll` next to `npm run dev`.

Checks: `cargo test`, `cargo clippy --all-targets`, `cargo fmt --check`, `npm run types:check`, and `npm run check`.

## Self-hosted production

### Build

```shell
npm ci && npm run build      # writes public/build
cargo build --release        # writes target/release/harga-pangan, migrations included
```

Copy the binary, `public/`, `resources/views/`, and `storage/` to the server, for example to `/srv/harga-pangan`. Start every process from that directory.

### Environment

Put these in `/srv/harga-pangan/.env`:

| Key | Value |
| --- | --- |
| `APP_ENV`, `APP_DEBUG` | `production`, `false` |
| `APP_KEY` | A new key from `./harga-pangan key:generate --show` |
| `APP_URL` | The public URL, such as `https://hargapangan.example.id` |
| `DATABASE_URL` | `postgres://user:password@127.0.0.1/harga_pangan` |
| `MAIL_MAILER`, `RESEND_API_KEY` | `resend` and its key (`ses` needs the `ses` Cargo feature) |
| `MAIL_FROM_ADDRESS`, `MAIL_FROM_NAME` | The sender of alerts and digests |
| `ADMIN_EMAIL` | Receives the report when a day's price import has problems |
| `TELEGRAM_BOT_TOKEN`, `TELEGRAM_BOT_USERNAME` | From @BotFather. Leave both empty to turn Telegram off |
| `TELEGRAM_WEBHOOK_SECRET` | A random string of letters, digits, `_` and `-`, for webhook mode |

Keep `QUEUE_CONNECTION=database` and `CACHE_STORE=database`. Rate limits, the Telegram poller's position, and `queue:restart` all live in the cache.

### First deploy

A new database has no cities, commodities, or prices, and the price board answers `404` until it does. After the first `migrate`, load them once:

```shell
./harga-pangan pihps:sync                                           # about 2 minutes
./harga-pangan prices:backfill --from 2026-06-01 --to 2026-12-11    # about 35 minutes for these 6 months
```

Pick the dates you want charts to reach back to, ending today. The backfill can be stopped and run again; it overwrites what it already stored. From then on the scheduler keeps prices current, and each run also fetches the previous 6 days again, so a server that was down for a few days catches up on its own. After a longer outage, backfill the gap.

### Deploy

On each deploy, replace the files, then run the migrations and restart the processes:

```shell
./harga-pangan migrate --force
sudo systemctl restart harga-pangan-web harga-pangan-queue harga-pangan-telegram
```

### Processes

Run three systemd units. They differ only in `ExecStart`:

```ini
# /etc/systemd/system/harga-pangan-web.service
[Unit]
Description=Harga Pangan Watcher web server
After=network.target postgresql.service

[Service]
User=hargapangan
WorkingDirectory=/srv/harga-pangan
ExecStart=/srv/harga-pangan/harga-pangan serve --host 127.0.0.1 --port 8000
Restart=always
KillSignal=SIGTERM
TimeoutStopSec=30

[Install]
WantedBy=multi-user.target
```

- `harga-pangan-queue`: `ExecStart=/srv/harga-pangan/harga-pangan queue:work --concurrency=4` and `TimeoutStopSec=300`. The daily import, alert checks, emails, and Telegram messages all run here. A restart that cuts off an import is safe, because the next hourly run imports whatever is still missing.
- `harga-pangan-telegram`: `ExecStart=/srv/harga-pangan/harga-pangan telegram:poll`, only when the server has no public HTTPS. With HTTPS, skip this unit and run `./harga-pangan telegram:webhook --set` once instead. Telegram then posts to `APP_URL/telegram/webhook`, which the web server answers. `telegram:webhook --delete` switches back to polling.

The scheduler runs from one cron line. It imports prices on weekday afternoons, refreshes the city list on Mondays, and sends digests on Saturdays:

```shell
* * * * * cd /srv/harga-pangan && ./harga-pangan schedule:run >> /dev/null 2>&1
```

### Reverse proxy

Put Caddy or nginx in front of port 8000 to terminate TLS, and have it send `X-Forwarded-For` and `X-Forwarded-Proto`. The app trusts these headers only from `127.0.0.1` and `::1`, so run the proxy on the same machine or add its address to `trust_proxies` in `src/app.rs`.

`APP_URL` must be the exact public origin, scheme and host included. Unsubscribe links in emails are signed against it, and the confirmation POST is checked against the URL the request arrives on. If the scheme or host differs, those links answer `403`. Telegram also calls the webhook only over HTTPS.
