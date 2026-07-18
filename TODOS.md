# TODOS

## Deployment

### Host the guided consensus lesson as a public web service

**What:** Deploy the OX-CHAIN Axum server and expose a stable public URL for the five-minute proof-of-work consensus lesson.

**Why:** The first repository version proves the lesson locally, but learner testing and sharing still require cloning the repo and installing Rust. A hosted URL removes that distribution barrier after the lesson itself is validated.

**Context:** The `feature/pow-consensus-lesson` design intentionally uses `GET /api/lesson`, so it cannot be hosted as static files alone. Choose a boring Rust-compatible service platform, define a health endpoint and production URL, and add deploy-on-merge only after the local lesson passes the five-person comprehension threshold documented in `docs/design-pow-consensus-lesson.md`.

**Effort:** M
**Priority:** P2
**Depends on:** At least four of five target learners passing the comprehension rubric; an explicit hosting-platform and cost decision.

## Completed
