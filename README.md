# Atom Rust

The Laravel for Rust backend of Atom CMS. It serves the JSON API that the Atom Nuxt themes use.

- It supports the Plus emulator only.
- It uses the existing Plus database and never changes its structure. The PHP housekeeping app owns the migrations.
- It has no pages of its own. Nuxt is the frontend.

## Requirements

- Rust 1.99 or later
- MariaDB with a Plus database that Atom CMS has set up
- Redis for sessions and cache
- The `mariadb` and `mariadb-dump` command-line clients, for tests

## Run

```sh
cp .env.example .env
laravel key:generate
laravel dev
```

Set `DATABASE_URL` in `.env` to your Plus database first.

## Production

Change these values in `.env` before the site goes public:

- `APP_ENV=production` and `APP_DEBUG=false`. With debug on, error pages show file names and line numbers.
- `TRUSTED_PROXIES`: the addresses of your reverse proxy, such as `127.0.0.1` for nginx on the same server. Without it, every visitor gets the proxy's address. Login limits, IP bans and the accounts-per-IP limit then apply to all visitors at once.
- `APP_URL` with `https://`. The browser then sends the session cookie over HTTPS only.

## Test

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Tests build their own databases from `database/schema/mariadb-schema.sql`. After the Plus or Atom schema changes, write that file again:

```sh
laravel schema:dump --without-migration-data
```
