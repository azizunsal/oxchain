## OX-CHAIN

A simple blockchain implementation in Rust, intended as a learning resource for understanding the fundamentals of blockchain technology. Comes with an interactive web UI that lets you visualise the chain, send transactions, and watch blocks being mined in real time.

---

### Features

**Core library**
- SHA-256 proof-of-work mining with configurable difficulty
- Merkle root calculation for transaction sets (verified against real Bitcoin blocks)
- Wallet key pairs via X25519 (Diffie-Hellman)
- Chain integrity validation

**Web visualizer** (`cargo run --bin server`)
- Live blockchain explorer — click any block to inspect its hash, previous hash, merkle root, nonce, and transactions
- Wallet panel showing confirmed and available (post-mempool) balances for all participants
- Add transactions to the mempool and mine them into a new block manually
- **Auto-miner** — fires every 30 seconds regardless of mempool state; every block includes a 6.25-coin coinbase reward to the Miner wallet
- **Dynamic difficulty adjustment** — every 5 blocks the difficulty (number of required leading zero bits) is recalibrated to keep the block interval close to the 30-second target
- Live countdown timer showing seconds until the next scheduled block
- Mining log panel with colour-coded output

**Guided consensus lesson** (`http://localhost:3000/lesson`)
- Five-minute comparison of a bank-managed ledger and a proof-of-work network
- Shows honest nodes temporarily disagreeing, then converging without a central operator
- Desktop side-by-side view and accessible mobile comparison tabs
- Neutral trade-off summary and comprehension check
- CI enforces at least 80% line coverage for the changed consensus modules; untouched legacy modules are excluded from this scoped gate

---

### Running

```bash
# Web UI (recommended)
cargo run --bin server
# Open http://localhost:3000
# Guided lesson: http://localhost:3000/lesson

# Headless (original entry point)
cargo run
```

---

### Architecture

```
src/
├── lib.rs              — public re-exports
├── main.rs             — headless demo entry point
├── block.rs            — Block struct, PoW mining, difficulty
├── blockchain.rs       — Blockchain, chain validation
├── lesson_scenario.rs  — deterministic consensus lesson scenario
├── transaction.rs      — Transaction, hashing, serialization
├── wallet.rs           — Wallet, key generation
├── application.rs      — App bootstrap, mempool
├── hashable.rs         — Hashable trait
├── utility/
│   ├── hash_utils.rs   — SHA-256 helpers, Merkle root
│   └── file_utils.rs   — test fixture loader
└── bin/
    └── server.rs       — Axum HTTP server + auto-miner

static/
├── index.html          — single-page blockchain visualizer
├── lesson.html         — guided consensus lesson markup
├── lesson.css          — lesson design system and responsive layout
└── lesson.js           — lesson state machine and API rendering

tests/e2e/
└── lesson.spec.js      — desktop and mobile browser journeys
```

---

### Project documentation

- [Design system](DESIGN.md)
- [Consensus lesson design and engineering decisions](docs/design-pow-consensus-lesson.md)
- [Deferred work](TODOS.md)
- [Release history](CHANGELOG.md)

---

### How the auto-miner works

The server spawns a background task that sleeps until `next_mine_at` (a Unix timestamp kept in shared state). When it wakes it:

1. Prepends a **coinbase transaction** (`system → Miner, 6.25`) to reward the miner
2. Drains any pending mempool transactions into the block
3. Mines the block at the current difficulty
4. Re-evaluates difficulty based on the last 5 blocks vs the 30-second target
5. Schedules the next mine 30 seconds from now

Manual mining via the UI button follows the same path and resets the countdown.
