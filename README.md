# Atom Rust

The Laravel for Rust backend of Atom CMS. It serves the JSON API that the Atom Nuxt themes use.

- It supports the Plus emulator only.
- It runs on a PlusEMU database and ships every Atom CMS migration. The migrations have the same names and make the same changes as in PHP Atom CMS, so both apps can share one database.
- It has no pages of its own. Nuxt is the frontend.

## Requirements

- Rust 1.99 or later
- MariaDB with a PlusEMU database
- Redis for sessions and cache
- The `mariadb` and `mariadb-dump` command-line clients, for tests

## Run

```sh
cp .env.example .env
laravel key:generate
laravel dev
```

Set `DATABASE_URL` in `.env` to your PlusEMU database first, then add the Atom tables:

```sh
laravel migrate
```

On a server, run the compiled binary instead: `./atom-rust migrate --force`. A database that PHP Atom CMS already set up only gets the migrations it does not have yet.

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

Tests build their own databases: they load the PlusEMU schema from `tests/fixtures/schema/mariadb-schema.sql`, then run the migrations. After PlusEMU changes its schema, import its `Database/FreshInstall.sql` into an empty database and write the file again:

```sh
mariadb-dump --no-data --skip-dump-date --skip-comments <database> | sed -E 's/ AUTO_INCREMENT=[0-9]+//' > tests/fixtures/schema/mariadb-schema.sql
```

To rebuild a local database from scratch, load the same schema first: `laravel migrate:fresh --schema-path=tests/fixtures/schema/mariadb-schema.sql`.
