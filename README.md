# ecp — env copy

A tiny CLI that merges environment variables from a template into an existing
`.env` file **without clobbering your filled-in values**.

## The problem

You keep a `.env.example` in your repo as a template, and a gitignored `.env`
filled with real values/secrets. When a teammate adds a new variable to
`.env.example`, you can't just `cp .env.example .env` — that would wipe your
local values.

`ecp` is the missing tool: it merges the template into your `.env`, keeping
your values, adding any new keys, and telling you which ones you need to
fill in.

## Install

**Recommended — via cargo:**

```sh
cargo install --path .
```

This drops an `ecp` binary into `~/.cargo/bin` (which `rustup` puts on your
`PATH`) and makes re-installing after code changes a one-liner.

**Manual install:**

```sh
cargo build --release
cp target/release/ecp ~/.local/bin/  # or any other directory on your PATH
```

## Usage

```sh
ecp .env.example .env
```

- Keys present in both files → your existing value is kept.
- Keys only in the template → added with the template's default value, and
  reported on stdout so you know what to fill in.
- Keys only in your `.env` (removed from the template) → preserved under a
  `# --- keys not in template ---` separator, and a warning is printed to
  stderr.
- If `.env` doesn't exist yet, it's created from the template.

Example run:

```
$ ecp .env.example .env
Added 2 new keys to .env:
  - STRIPE_WEBHOOK_SECRET
  - REDIS_URL
warning: 1 key in .env is no longer in the template (kept):
  - OLD_FEATURE_FLAG
```

Exit codes: `0` success, `1` IO error, `2` bad arguments.

## Supported `.env` syntax

`ecp` aims to handle the 95% of real-world `.env.example` files:

- `KEY=value`
- `KEY="quoted value"` and `KEY='quoted value'` (quotes are passed through
  verbatim — `ecp` never unquotes)
- Optional `export ` prefix (preserved on output)
- Full-line `# comments` and blank lines (preserved in order)

Malformed or unrecognized lines are preserved verbatim rather than dropped,
so a round-trip through `ecp` never loses content.

## Known gotcha: inline comments

`ecp` does **not** strip inline comments. If your template contains:

```
PORT=3000 # default port
```

then `ecp` treats the entire string `3000 # default port` as the value. It
will be written to your `.env` verbatim, and at runtime your env-loader will
read `PORT` as `"3000 # default port"` — not `"3000"`.

Some loaders (`dotenvy`, `python-dotenv`, `direnv`) strip inline comments
themselves, so this may not bite you. Others (some Node `dotenv` versions,
shell `source`-style loaders) don't, and you'll see the broken value.

**The safe move is to avoid inline comments in `.env.example`** — put
comments on their own line instead:

```
# Port the HTTP server listens on (default: 3000).
PORT=3000
```

Full-line comments are preserved exactly as written.

## Roadmap

Planned flags (not yet implemented):

- `--dry-run` — show what would change without writing
- `--remove-orphans` — delete keys no longer in the template instead of
  keeping them under a separator
- `--quiet` — suppress the summary output

**Prefix-scoped merges:**

```sh
ecp <source> <target> <prefix>
```

Restrict the merge to keys starting with `<prefix>` (e.g. `STRIPE_`,
`AWS_`) and leave everything else in `<target>` untouched. Useful when
you want to sync only one group of variables — say, after rotating a
set of provider credentials or pulling in a new SDK's config block.

Combined with flags to control behavior within the matched subset:

- **Add-only** — add new prefixed keys from `<source>` but don't touch
  existing values in `<target>` (the current default behavior, scoped
  to the prefix).
- **Force-replace** — overwrite `<target>`'s values with `<source>`'s
  values for every matching key. Useful when the template's values
  should win (e.g. rotating secrets downstream from a canonical
  source).
- **Reset** — remove all `<prefix>`-matching keys from `<target>` and
  re-populate from `<source>`. A clean slate for a single group.

## License

[MIT](LICENSE) © Lucas Furlanetto Pascoali
