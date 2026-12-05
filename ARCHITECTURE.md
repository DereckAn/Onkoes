# Onkoes — Architecture

Onkoes turns an old TV into a wall dashboard for my day: an hour-by-hour calendar, my tasks and projects, what I'm doing right now, and questions about what I'm studying, scheduled so I remember them. Think Skylight Calendar, plus tasks, focus tracking and spaced repetition.

> **Living document.** Change it in the same PR as the code it describes. Status of the work lives on the [Project board](https://github.com/users/DereckAn/projects/10). This file holds the design and the decisions. See [How this document is maintained](#how-this-document-is-maintained).

---

## 1. Hardware decision

### Options compared

| | **Raspberry Pi 5 (4 GB)** ✅ | Apple TV 4K | Mini PC (Intel N100) | Fire TV Stick + kiosk browser |
|---|---|---|---|---|
| Runs the app as a web page | Yes (Chromium kiosk) | **No.** tvOS has no browser or web view | Yes | Yes |
| Can also host the server + DB | Yes | No | Yes | No |
| What I'd have to build | 1 web app | A native Swift/tvOS app **plus** a server somewhere else | 1 web app | 1 web app + a server somewhere else |
| Turn TV on/off, use TV remote (HDMI-CEC) | Yes (`cec-ctl`) | TV remote yes; my code can't control the TV | Usually **no** CEC on PC HDMI ports | Partly |
| Power draw | ~3–7 W | ~2–5 W | ~6–15 W | ~2–4 W |
| Rough cost (check before buying) | ~$100–130 for a full kit | ~$130 + $99/yr Apple Developer account (or reinstall every 7 days) | ~$150–200 | ~$30–50 |
| Cons | microSD can wear out (backups, #16); slow builds | Most work, least control | Overkill, no CEC | Locked down, needs another always-on machine |

### Decision: Raspberry Pi 5 running a web app in a kiosk browser

- One codebase (a web app) and one box: the Pi hosts the server and the database and shows the page on the TV.
- The phone talks to the same server for editing (`/admin`). No app store, no native app.
- HDMI-CEC lets the Pi turn the TV on/off on a schedule and read the TV remote's buttons (#12, #31).
- **The hardware can be swapped.** The TV only opens a URL, so a mini PC, an old laptop or a Fire TV stick can replace the Pi later without changing the app.

### Shopping list ([#9](https://github.com/DereckAn/onkoes/issues/9))

- Raspberry Pi 5, 4 GB (8 GB isn't needed)
- Official 27 W USB-C power supply (weaker supplies cause random crashes)
- Case with active cooler (Chromium runs all day)
- 64 GB A2 microSD card (or an NVMe HAT + small SSD for durability)
- Micro-HDMI → HDMI cable (the Pi 5 has micro-HDMI ports)

### Check the TV first

1. **Has HDMI?** Use it. Most TVs made after ~2008 do.
2. **No HDMI (composite/AV only)?** Add an HDMI→AV converter box (~$15). Expect 480i: design for big text (the 10-foot UI already does).
3. **HDMI-CEC** is often off by default and has a brand name: Samsung *Anynet+*, LG *SimpLink*, Sony *Bravia Sync*, Philips *EasyLink*. Turn it on.
4. Note the native resolution (720p / 1080p). The layout targets 1080p and scales down.

Record the result under [Decisions](#9-decisions-log).

---

## 2. System overview

```mermaid
flowchart LR
  subgraph Home["Home network / Tailscale"]
    subgraph Pi["Raspberry Pi 5"]
      K["Chromium kiosk<br/>/tv"] -->|poll every 30 s| S
      S["Next.js server<br/>(/tv, /admin, /api)"] --> DB[(SQLite<br/>data/onkoes.db)]
      J["Sync job<br/>every 5 min"] --> DB
      C["cec-client<br/>(TV remote, on/off)"] --> S
    end
    TV["Old TV"] ---|HDMI + CEC| Pi
    P["Phone<br/>/admin"] -->|HTTPS over Tailscale| S
  end
  J -->|ICS| Cal["Google / iCloud / Outlook calendar"]
  S -->|card generation| AI["Claude API"]
```

| Piece | Job |
|---|---|
| **/tv** | Read-only display page in the kiosk. Clock, timeline, now/next, tasks, projects, study card. Polls `/api/tv`. |
| **/admin** | Phone web app behind a PIN. Add/edit tasks, projects, topics, cards. Start/stop "doing now". Rate study cards. |
| **/api** | JSON routes. `/api/tv` returns everything the TV needs in one response. Write routes need the admin cookie. |
| **Sync job** | Fetches ICS calendars every 5 min into SQLite, so the TV keeps working when the internet is down. |
| **SQLite** | Single file database on the Pi. Backed up nightly (#16). |
| **cec-client** | Turns the TV on/off on a schedule. Forwards TV remote keys to the app. |
| **Tailscale** | Reach the Pi from the phone/laptop anywhere, without opening router ports. |

---

## 3. Stack

| Layer | Choice | Why |
|---|---|---|
| App | **Next.js** (App Router, TypeScript) | One project for the TV page, phone page and API. Already familiar from earlier projects. |
| Styling | Tailwind CSS | Fast to build big, high-contrast TV layouts. |
| DB | **SQLite** + Drizzle ORM (better-sqlite3) | One user, one box: no database server to run. A single file is easy to back up. |
| Calendar | **ICS feeds** via node-ical | Works with Google, iCloud and Outlook through a private URL. No OAuth. Read-only, which is all the TV needs. |
| Spaced repetition | **ts-fsrs** | FSRS is the modern, well-tested scheduler (used by Anki). Don't write our own. |
| Question generation | **Claude API** (`@anthropic-ai/sdk`) | Turns notes into question/answer drafts. Model set by env, default `claude-opus-5-5`. |
| Tests | Vitest | One runner for unit tests. |
| Display | Chromium `--kiosk` on Raspberry Pi OS (64-bit, desktop) | Full screen, auto-start, no keyboard needed. |
| Ops | systemd, Tailscale, a `deploy.sh` over SSH | Few moving parts. No Docker unless it earns its place. |

**Updating the TV:** the page polls `/api/tv` every 30 s. That's simple and enough for one screen. Switch to Server-Sent Events only if 30 s ever feels slow (e.g. for remote-control reactions, #31).

---

## 4. Planned code layout

Planned. Update this when #13 lands.

```
app/
  tv/page.tsx            # the TV screen
  admin/                 # phone pages (tasks, projects, study, review)
  api/tv/route.ts        # one JSON payload for the TV
  api/...                # write routes (admin cookie required)
lib/
  db/schema.ts           # Drizzle tables
  calendar.ts            # ICS fetch + parse + store
  srs.ts                 # ts-fsrs wrapper, due queue
  claude.ts              # card generation
deploy/
  onkoes.service         # systemd unit for the server
  kiosk.desktop          # Chromium autostart
  cec-*.timer            # TV on/off
scripts/deploy.sh        # ship main to the Pi
data/                    # SQLite file + backups (gitignored)
```

---

## 5. Data model (planned)

```mermaid
erDiagram
  PROJECT ||--o{ TASK : has
  TASK ||--o{ TIME_ENTRY : logs
  TOPIC ||--o{ CARD : has
  CARD ||--o{ REVIEW_LOG : has
  PROJECT {
    int id
    text name
    text color
    text status
  }
  TASK {
    int id
    int project_id
    text title
    date due_date
    datetime scheduled_start
    int duration_min
    text status
    datetime done_at
  }
  TIME_ENTRY {
    int id
    int task_id
    datetime started_at
    datetime ended_at
  }
  TOPIC {
    int id
    text name
    text color
    bool active
  }
  CARD {
    int id
    int topic_id
    text question
    text answer
    text source
    datetime due
    text fsrs_state
  }
  REVIEW_LOG {
    int id
    int card_id
    int rating
    datetime reviewed_at
  }
  EVENT {
    text uid
    text calendar
    text title
    datetime start_at
    datetime end_at
    bool all_day
  }
```

- `TASK.status`: `todo` | `doing` | `done`. At most one `doing` at a time (that's "doing now").
- `EVENT` is a cache of the ICS feeds, rebuilt on each sync. Never edited by hand.
- `CARD.fsrs_state` holds the ts-fsrs fields (stability, difficulty, reps, lapses, state).

Tables land in #21 (tasks) and #26 (study).

---

## 6. Key flows

**TV refresh.** Kiosk loads `/tv` → every 30 s `GET /api/tv` → `{ now, events[], tasks[], projects[], doingNow, studyCard }`. If a request fails, keep the last data and show a "stale since hh:mm" badge. Full reload nightly.

**Calendar sync.** Every 5 min: fetch each `CALENDAR_ICS_URLS` entry → expand recurring events for today ± 1 day → replace rows in `EVENT`. A failed fetch keeps the old rows.

**Study review.** Pick the next due card (overdue first, then new up to the daily limit) → TV shows the question → reveals the answer after N s → I rate it on the phone (or TV remote) → ts-fsrs computes the next due date → `REVIEW_LOG` row → TV moves on.

**Card generation.** Paste notes in `/admin` → server calls Claude for Q/A drafts as JSON → I approve/edit each → only approved cards are saved.

---

## 7. Configuration

All settings come from environment variables (`.env` on the Pi, `.env.example` in the repo).

| Variable | Example | Used by |
|---|---|---|
| `TZ` | `America/Mexico_City` | everything time-related |
| `CALENDAR_ICS_URLS` | `https://…/basic.ics,https://…` | calendar sync |
| `DAY_START` / `DAY_END` | `06:00` / `23:00` | timeline range |
| `ADMIN_PIN` | — | `/admin` login |
| `SESSION_SECRET` | — | signing the admin cookie |
| `ANTHROPIC_API_KEY` | — | card generation (server only) |
| `ANTHROPIC_MODEL` | `claude-opus-5-5` | card generation |
| `STUDY_ROTATE_MIN` / `STUDY_REVEAL_SEC` / `STUDY_NEW_PER_DAY` | `10` / `20` / `10` | study rotation |
| `TV_ON` / `TV_OFF` | `06:30` / `23:00` | CEC schedule |

Secrets never go in the repo or in the `/tv` payload.

---

## 8. Deployment and operations

- **Server:** systemd unit runs `next start` on port 3000, restarts on failure.
- **Display:** Chromium autostarts in kiosk mode on `http://localhost:3000/tv`. Screen blanking off, cursor hidden.
- **Deploy:** `./scripts/deploy.sh` → SSH over Tailscale → `git pull`, `npm ci`, `build`, back up DB, migrate, restart.
- **Backups:** nightly `sqlite3 .backup`, keep 14, copy off the Pi (#16). Restore steps go here once written.
- **Security:** the Pi is only reachable on the LAN and Tailscale. `/tv` is read-only, everything else needs the PIN cookie.

---

## 9. Roadmap

Milestones are phases. Each epic is a parent issue with sub-issues. Live status: [Project board](https://github.com/users/DereckAn/projects/10).

| Milestone | Outcome | Epics |
|---|---|---|
| **M0 · Foundations** | TV shows a page from the Pi on boot. Repo, CI and deploy work. | [#3 TV + Pi kiosk](https://github.com/DereckAn/onkoes/issues/3), [#4 App skeleton, CI, deploy](https://github.com/DereckAn/onkoes/issues/4), [#2 This document](https://github.com/DereckAn/onkoes/issues/2) |
| **M1 · Day view MVP** | Clock, hour-by-hour timeline from my calendar, now/next. | [#5 TV day view](https://github.com/DereckAn/onkoes/issues/5) |
| **M2 · Tasks & projects** | Tasks from my phone, projects, "doing now" timer, backups. | [#6 Tasks and projects](https://github.com/DereckAn/onkoes/issues/6) |
| **M3 · Study & recall** | Spaced-repetition questions on the TV, generated from my notes. | [#7 Study questions](https://github.com/DereckAn/onkoes/issues/7) |
| **M4 · Polish** | TV remote control, night mode, TV on/off schedule. | [#8 TV remote and polish](https://github.com/DereckAn/onkoes/issues/8) |

**Suggested order:** #9 (buy hardware) → while it ships, #13 → #14 → #17 → #18 on the laptop → when the Pi arrives #10 → #11 → #15 → rest of M1 → M2 → M3 → M4.

---

## 10. Decisions log

Newest first. One line per decision, plus the issue/PR where it was made. Never delete entries: add a new one that supersedes the old.

| Date | Decision | Why | Ref |
|---|---|---|---|
| 2026-12-05 | Raspberry Pi 5 + web app in Chromium kiosk | One codebase, hosts server too, HDMI-CEC; hardware stays swappable | #2 |
| 2026-12-05 | Next.js + SQLite (Drizzle) on the Pi | One project for TV/phone/API; no DB server for a single user | #2 |
| 2026-12-05 | Calendars via ICS feeds, read-only | Works with Google/iCloud/Outlook, no OAuth | #2 |
| 2026-12-05 | ts-fsrs for spaced repetition | Proven algorithm, don't reinvent | #2 |
| 2026-12-05 | Poll every 30 s instead of websockets/SSE | Simplest thing that works for one screen; revisit in #31 | #2 |
| — | TV inputs: _fill in from #9_ (HDMI? CEC name? resolution?) | | #9 |

## 11. Open questions

- Where do my tasks live today? If they're in Todoist, Notion, Apple Reminders or GitHub, sync from there instead of building task editing (#21–#23 would shrink).
- UI language: English, Spanish or both?
- Should the study card pause during calendar events, or always rotate?

Answering one: record it in the Decisions log and edit the affected issues.

---

## How this document is maintained

- **Same PR as the code.** A PR that changes a component, table, route, dependency, env variable, or deploy step updates the matching section here. The PR template has a checkbox for it.
- **Decisions** go in the Decisions log with the issue/PR number. Don't rewrite history.
- **Roadmap** lists milestones and epics only, with links. Add a row or link when an epic is created, closed or moved. Don't copy statuses here: the board is the source of truth.
- **"Planned" sections** (code layout, data model) become "current" when their issue merges. Drop the "planned" label then.
- The `gh-issue-flow` skill checks all of this when committing, opening PRs and closing issues.
