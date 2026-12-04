# Laravel for Rust Application

This is the Laravel for Rust backend of Atom CMS. It serves a JSON API to the Nuxt themes. Its only page is the web installer: plain HTML, CSS and JavaScript in `public/install/`, with its API in `src/http/handlers/installation/`.

The database starts as a PlusEMU install. This app ships every Atom CMS migration, so a fresh install needs nothing from the PHP app.

- Each migration has the same file name as its PHP Atom CMS migration and makes the same change. Both apps record migrations in the same `migrations` table, so a database migrated by one app is never migrated again by the other.
- Add a new migration to both apps, with the same name and the same SQL.
- `tests/fixtures/schema/mariadb-schema.sql` is the PlusEMU fresh install schema. Tests load it, then run the migrations. Production never loads a schema dump, so do not add one under `database/schema`.

## Project Layout

- `src/app.rs` — Application configuration (`Application::configure()`), migrations, auth, routing, and middleware.
- `src/routes/` — Route definitions. `web.rs` holds every route that needs the login session, including `/api/v1`. `api.rs` is for stateless routes.
- `src/http/handlers/` — Request handlers organized by resource.
- `src/models/` — Database models and factories.
- `src/config/` — Application configuration structs.
- `src/console/` — Console commands.
- `src/events/` & `src/listeners/` — Application events and listeners.
- `database/migrations/` - The Atom CMS migrations, with the same names as in PHP Atom CMS.
- `database/seeders/` - The Atom CMS seeders. `db:seed` must add the same rows as PHP `db:seed`, so change a seeder in both apps.
- `tests/` — Feature and direct component tests (`#[laravel::test]`).

## Commands

- Run tests: `cargo test` (filter by name, e.g. `cargo test posts`)
- Run app commands: `laravel <command>` (e.g. `laravel route:list`, `laravel list`, `laravel migrate`), or `cargo run -- <command>` if the `laravel` CLI is not installed
- Lint Rust: `cargo clippy --all-targets`
- Format Rust: `cargo fmt`

## Conventions

- Check the installed framework docs first. Never guess Laravel for Rust APIs from Laravel PHP or other Rust frameworks—use the `writing-laravel-rust-apps` skill to locate and read the exact Markdown docs for the installed `laravel-rust` version.
- Check sibling files before adding new code and match the application's existing patterns. Be disciplined about creating new folders—organize cleanly by domain, keep a model's factory and policy in the same file as the model, and group small sets of events or listeners together rather than splitting every type into its own file.
- Keep handlers lean and resource-oriented, using standard CRUD actions (`index`, `show`, `create`, `store`, `edit`, `update`, `destroy`). When an operation doesn't fit those verbs, create a focused sub-resource handler module rather than adding custom verb functions to an existing resource.
- Write expressive, direct, idiomatic Rust. Favor clear domain names, short cohesive functions, and shallow structure over layers of indirection (no speculative repositories or abstract wrappers). Use comments sparingly—only for a non-obvious *why*, never to narrate what the code does.
- Keep tests straightforward and focused on app behavior. Write HTTP feature tests (`app.get`, `app.post`, etc.) with subsystem fakes (`queue::fake`, `mail::fake`, etc.), and test jobs, listeners, and scheduled logic directly in their own test files. Verify changes with real tests rather than throwaway scripts, and do not test framework behavior itself.

## Skills

Load the relevant skill under `.agents/skills/` when working on these areas:

- `writing-laravel-rust-apps` — Locating version-matched framework docs, application structure, resource handlers, action functions, and Rust style.
- `database-and-models` — Models, typed queries, relationships, forward-only migrations, schema builder, and factories.
- `validation-and-input` — Typed request bodies (`Valid<T>`), query structs (`Query<T>`), authorization hooks, and custom rules.
- `auth-and-authorization` — Session/request authentication, auth pages, `#[policy]` structs, and permission checks.
- `queues-and-workflows` — Queued jobs, durable workflows, events, listeners, and scheduled tasks.
- `testing-laravel-rust-apps` — Writing feature tests, database/factory/seeder setup, faking subsystems, and testing jobs and scheduled code directly.

## Porting from Atom CMS

This app replaces the public JSON API of the PHP project Atom CMS. The Nuxt themes must work without changes.

- The PHP code is the reference for behavior: routes, status codes, JSON field names, validation rules, messages, rate limits and permission checks. Match it unless a rule in this file says otherwise.
- Plus is the only emulator. Query the Plus tables directly. Do not build a driver or repository layer.
- Routes that need the login session go in the `web` group, in `src/routes/<group>.rs`. Each group file adds its own middleware from `src/http/middleware/`.
- JSON bodies use the `Data` wrapper from `src/support/mod.rs` where PHP returns `{"data": ...}`.
- Read settings with `Settings::load()`. Check rank permissions with `support::permissions::allows`.
- Values that PHP encrypted, or that PHP must read, go through `support::php_crypt`.
- Passwords are Argon2id hashes, as the PHP Plus driver stores them. Login also accepts older bcrypt and plain-text values and replaces them.
- A player's rank is the highest security level among their roles that have not expired. Use `user.current_rank()` or `support::permissions::allows`. Never read the `users.rank` column. In tests, use `User::factory().ranked(n)`.
- Settings and permissions are cached for one minute. A test that changes one after the first request must call `Settings::forget()` or `permissions::forget()`.
- Emulator commands go through `services::rcon`. Tests use its fake, which is registered for every test.
- Every `/api/v1` error gets the PHP `code` field from `http::middleware::api_error_codes`. A handler that returns its own `code` keeps it.
- The 60 requests per minute limit for `/api/v1` lives in `http::middleware::api_throttle`. Do not add it again per route group.
- Keep the number of test files small, because each one compiles to a large program: one file per resource, and put closely related sub-resources in the same file.
