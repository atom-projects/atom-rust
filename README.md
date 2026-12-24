# Atom Rust

The Laravel for Rust backend of Atom CMS. It serves the JSON API that the Atom Nuxt themes use.

- It supports the Plus emulator only.
- It runs on a PlusEMU database and ships every Atom CMS migration. The migrations have the same names and make the same changes as in PHP Atom CMS, so both apps can share one database.
- Nuxt is the frontend. The only page of its own is the setup page at `/install`.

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

## Install

1. Set `DATABASE_URL` in `.env` to your PlusEMU database, and `ATOM_FRONTEND_URL` to the address of your Nuxt site.
2. Run `./atom-rust install` on the server, or `laravel install` in development. It adds the Atom tables and the default content, then prints a setup link.
3. Open the link. The setup page asks for the hotel name, the theme, your owner account and the start values for new players. It takes about a minute. Your owner account replaces the seeded `Admin` player, so it keeps the top rank and the welcome article.

Until the setup is finished, the Nuxt site sends every visitor to the setup page. The Nuxt site passes `/install` on to this app. If your web server sends traffic to this app another way, send `/install` here as well, like `/api`.

The setup link holds a setup code. Only a browser with the code can change anything. Running `install` again gives a new code and closes the setup page in other browsers. After the setup, the page is closed for good, and you change settings in housekeeping.

To let the setup page switch the theme for you, set `THEME_BUILD_COMMAND` in `.env`. It is a shell command that builds your Nuxt site and restarts it. The command gets the chosen theme as `ATOM_THEME`, for example:

```sh
THEME_BUILD_COMMAND="cd /srv/atom-nuxt && npm ci && npm run build && systemctl restart atom-nuxt"
```

The build runs in the background and the setup page shows its progress. Without the setting, the setup page saves the theme and shows the commands to run yourself.

To update an installed hotel, run `./atom-rust migrate --force`. A database that PHP Atom CMS already set up only gets the migrations it does not have yet.

Vote site changes:

- The vote site is now the `vote_site` website setting (`findretros` or `habboretros`). The default is `findretros`.
- `FINDRETROS_API` is no longer read. If you used it to point at HabboRetros, set `vote_site` to `habboretros`.
- `VOTE_SITE_ENABLED` and `VOTE_SITE_NAME` replace `FINDRETROS_ENABLED` and `FINDRETROS_NAME`. The old names still work. The app uses them when the new value is missing or empty.
- When the check is on without a server name, the app cannot check votes. Players then enter the hotel without a vote, and the app writes a warning to the log. The name `Example` counts as no name.

To reward HabboRetros votes, use the [HabboRetros votes plugin](https://github.com/plus-emulator/official-plugins/tree/main/habboretros). It is the recommended way: players vote inside the hotel and get a reward for each vote.

**Do not use the plugin together with this website check set to `habboretros`:**

- The website vote does not tell HabboRetros which player voted. It uses up the player's vote for the day, so the plugin cannot give a reward for it.
- HabboRetros has one Return URL for each server. The website check needs your hotel address there, and the plugin needs its own page.

When you use the plugin, do one of these, then restart the app:

- Turn the website check off: set `VOTE_SITE_ENABLED=false` in `.env`.
- Keep the website check, but use FindRetros for it: set `vote_site` to `findretros` and `VOTE_SITE_NAME` to your FindRetros server name.

HabboRetros can show how many players are online in your hotel. Open the API page of your server on HabboRetros, paste `https://your-hotel.com/api/online-count` under "Online count" and choose "Test". When it asks which number is the count, pick `onlineCount`. This works with the plugin and with the website check.

`install` runs `db:seed`, which adds the same default content as the PHP installer: settings, permissions, the shop, rules, help center pages, home items with their images, and an `Admin` player with a random password when no player has the top rank. You can run it again without getting duplicate rows. As in PHP, a second run resets the default shop categories, items and packages to their default values. To run one seeder, name it, for example `laravel db:seed housekeeping_permissions`. The seeders are in `database/seeders` and have the PHP seeder names in snake case.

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
