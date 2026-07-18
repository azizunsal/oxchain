use axum::{
    extract::State,
    http::{header, HeaderValue},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use chrono::Utc;
use oxchainlib::{lesson_scenario, Block, BlockValidationError, Blockchain, LessonScenario, Transaction, Wallet, DEFAULT_DIFFICULTY};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use tower_http::cors::CorsLayer;
use x25519_dalek::PublicKey;

#[derive(Clone, Serialize)]
struct WalletInfo {
    name: String,
    public_key: String,
}

const TARGET_BLOCK_SECS: u64 = 30;
const ADJUST_EVERY_N_BLOCKS: usize = 5;
const BLOCK_REWARD: f64 = 6.25;

#[derive(Clone)]
struct AppState {
    chain: Arc<Mutex<Blockchain>>,
    mempool: Arc<Mutex<Vec<Transaction>>>,
    logs: Arc<Mutex<Vec<String>>>,
    wallets: Arc<Vec<WalletInfo>>,
    difficulty: Arc<Mutex<String>>,
    miner_pubkey: [u8; 32],
    next_mine_at: Arc<Mutex<i64>>,
    lesson: Arc<LessonScenario>,
}

#[derive(Deserialize)]
struct NewTxRequest {
    from: String,
    to: String,
    amount: f64,
}

async fn get_blockchain(State(s): State<AppState>) -> Json<serde_json::Value> {
    let chain = s.chain.lock().unwrap();
    Json(serde_json::to_value(&*chain).unwrap_or_default())
}

async fn get_mempool(State(s): State<AppState>) -> Json<serde_json::Value> {
    let pool = s.mempool.lock().unwrap();
    Json(serde_json::to_value(&*pool).unwrap_or_default())
}

fn confirmed_balance(pubkey: &str, chain: &Blockchain) -> f64 {
    chain.blocks.0.iter().flat_map(|b| b.transactions.0.iter()).fold(0.0, |acc, tx| {
        let sender = hex::encode(tx.sender.as_bytes());
        let recipient = hex::encode(tx.recipient.as_bytes());
        let delta = if recipient == pubkey { tx.amount } else { 0.0 } - if sender == pubkey { tx.amount } else { 0.0 };
        acc + delta
    })
}

fn pending_spent(pubkey: &str, mempool: &[Transaction]) -> f64 {
    mempool
        .iter()
        .filter(|tx| hex::encode(tx.sender.as_bytes()) == pubkey)
        .map(|tx| tx.amount)
        .sum()
}

#[derive(Serialize)]
struct WalletWithBalance {
    name: String,
    public_key: String,
    balance: f64,
    available: f64,
}

async fn get_wallets(State(s): State<AppState>) -> Json<Vec<WalletWithBalance>> {
    let chain = s.chain.lock().unwrap();
    let mempool = s.mempool.lock().unwrap();
    let result = s
        .wallets
        .iter()
        .map(|w| {
            let balance = confirmed_balance(&w.public_key, &chain);
            let available = balance - pending_spent(&w.public_key, &mempool);
            WalletWithBalance {
                name: w.name.clone(),
                public_key: w.public_key.clone(),
                balance,
                available,
            }
        })
        .collect();
    Json(result)
}

async fn get_logs(State(s): State<AppState>) -> Json<Vec<String>> {
    Json(s.logs.lock().unwrap().clone())
}

async fn get_difficulty(State(s): State<AppState>) -> Json<serde_json::Value> {
    let diff = s.difficulty.lock().unwrap().clone();
    Json(serde_json::json!({ "difficulty": diff, "zeros": diff.len() }))
}

async fn get_next_mine_time(State(s): State<AppState>) -> Json<serde_json::Value> {
    let next = *s.next_mine_at.lock().unwrap();
    Json(serde_json::json!({ "next_mine_at": next }))
}

/// Adjust difficulty based on the last ADJUST_EVERY_N_BLOCKS block timestamps.
fn adjust_difficulty(chain: &Blockchain, current: &str) -> String {
    let blocks = &chain.blocks.0;
    let n = ADJUST_EVERY_N_BLOCKS;
    if blocks.len() < n + 1 {
        return current.to_string();
    }
    let recent = &blocks[blocks.len() - n..];
    let actual_secs = (recent.last().unwrap().timestamp - recent.first().unwrap().timestamp).max(1) as u64;
    let expected_secs = (n as u64 - 1) * TARGET_BLOCK_SECS;

    if actual_secs < expected_secs / 2 {
        // Mining too fast — add a zero
        format!("{}0", current)
    } else if actual_secs > expected_secs * 2 && current.len() > 1 {
        // Mining too slow — remove a zero
        current[..current.len() - 1].to_string()
    } else {
        current.to_string()
    }
}

/// Core mining logic shared by manual and automatic miners.
/// Always mines — prepends a coinbase reward tx regardless of mempool state.
fn mine_now(
    chain: &Arc<Mutex<Blockchain>>,
    mempool: &Arc<Mutex<Vec<Transaction>>>,
    logs: &Arc<Mutex<Vec<String>>>,
    difficulty: &Arc<Mutex<String>>,
    miner_pubkey: [u8; 32],
) -> Result<(), BlockValidationError> {
    let diff = difficulty.lock().unwrap().clone();
    let (next_id, prev_hash) = {
        let c = chain.lock().unwrap();
        let last = c.blocks.0.last().unwrap();
        (last.id + 1, last.hash.clone())
    };

    let mut block = Block::new(next_id, prev_hash);

    // Coinbase: system key rewards the miner
    let coinbase = PublicKey::from([0u8; 32]);
    block.add_transaction(Some(Transaction::new(coinbase, PublicKey::from(miner_pubkey), BLOCK_REWARD)));

    // Drain mempool
    let txs: Vec<Transaction> = mempool.lock().unwrap().drain(..).collect();
    for tx in txs {
        block.add_transaction(Some(tx));
    }

    let logs2 = Arc::clone(logs);
    let diff2 = diff.clone();
    block.mine_with_log(&diff2, move |msg| {
        println!("{}", msg);
        logs2.lock().unwrap().push(msg);
    })?;

    {
        let mut c = chain.lock().unwrap();
        c.blocks.0.push(block);
        let new_diff = adjust_difficulty(&c, &diff);
        if new_diff != diff {
            let msg = format!("Difficulty adjusted: {} -> {} zeros", diff.len(), new_diff.len());
            println!("{}", msg);
            logs.lock().unwrap().push(msg);
        }
        *difficulty.lock().unwrap() = new_diff;
    }
    Ok(())
}

async fn add_transaction(State(s): State<AppState>, Json(req): Json<NewTxRequest>) -> Json<serde_json::Value> {
    let from_bytes: Result<[u8; 32], _> = hex::decode(&req.from).ok().and_then(|b| b.try_into().ok()).ok_or("bad from key");
    let to_bytes: Result<[u8; 32], _> = hex::decode(&req.to).ok().and_then(|b| b.try_into().ok()).ok_or("bad to key");

    match (from_bytes, to_bytes) {
        (Ok(f), Ok(t)) => {
            let available = {
                let chain = s.chain.lock().unwrap();
                let mempool = s.mempool.lock().unwrap();
                confirmed_balance(&req.from, &chain) - pending_spent(&req.from, &mempool)
            };
            if req.amount > available {
                return Json(serde_json::json!({
                    "ok": false,
                    "error": format!("Insufficient funds (available: {:.4})", available)
                }));
            }
            let tx = Transaction::new(PublicKey::from(f), PublicKey::from(t), req.amount);
            let id = tx.id.clone();
            s.mempool.lock().unwrap().push(tx);
            s.logs
                .lock()
                .unwrap()
                .push(format!("Transaction {} added to mempool (amount: {})", &id[..8], req.amount));
            Json(serde_json::json!({ "ok": true, "id": id }))
        }
        _ => Json(serde_json::json!({ "ok": false, "error": "Invalid public key" })),
    }
}

async fn mine_block(State(s): State<AppState>) -> Json<serde_json::Value> {
    let (chain, mempool, logs, difficulty, miner_pubkey) = (
        Arc::clone(&s.chain),
        Arc::clone(&s.mempool),
        Arc::clone(&s.logs),
        Arc::clone(&s.difficulty),
        s.miner_pubkey,
    );
    // Reset the countdown so the auto-miner restarts its interval from now
    *s.next_mine_at.lock().unwrap() = Utc::now().timestamp() + TARGET_BLOCK_SECS as i64;
    tokio::task::spawn_blocking(move || mine_now(&chain, &mempool, &logs, &difficulty, miner_pubkey))
        .await
        .expect("mining task panicked")
        .expect("manual mining failed");
    Json(serde_json::json!({ "ok": true }))
}

async fn index() -> Html<&'static str> {
    Html(include_str!("../../static/index.html"))
}

async fn lesson_page() -> Html<&'static str> {
    Html(include_str!("../../static/lesson.html"))
}

fn embedded_asset(content: &'static str, content_type: &'static str) -> Response {
    let mut response = content.into_response();
    response.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    response
}

async fn lesson_css() -> Response {
    embedded_asset(include_str!("../../static/lesson.css"), "text/css; charset=utf-8")
}

async fn lesson_js() -> Response {
    embedded_asset(include_str!("../../static/lesson.js"), "text/javascript; charset=utf-8")
}

async fn get_lesson(State(s): State<AppState>) -> Json<LessonScenario> {
    Json((*s.lesson).clone())
}

#[tokio::main]
async fn main() {
    let logs: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));

    // Create named wallets — last one is the designated block reward recipient
    let raw_wallets: Vec<Wallet> = vec![
        Wallet::new("", Some("Alice")),
        Wallet::new("", Some("Bob")),
        Wallet::new("", Some("Carol")),
        Wallet::new("", Some("Dave")),
        Wallet::new("", Some("Miner")),
    ];
    let miner_pubkey = *raw_wallets.last().unwrap().public_key.as_bytes();
    let wallets: Vec<WalletInfo> = raw_wallets
        .iter()
        .map(|w| WalletInfo {
            name: w.name.clone(),
            public_key: hex::encode(w.public_key.as_bytes()),
        })
        .collect();

    // Genesis block: coinbase key (all-zero system address) distributes initial funds
    let coinbase = PublicKey::from([0u8; 32]);
    let mut genesis = Block::new(0, "".to_string());
    for wallet in &raw_wallets {
        genesis.add_transaction(Some(Transaction::new(coinbase, wallet.public_key, 100.0)));
    }
    let init_diff = DEFAULT_DIFFICULTY.to_string();
    genesis
        .mine_with_log(&init_diff, |msg| {
            println!("{}", msg);
            logs.lock().unwrap().push(msg);
        })
        .expect("genesis block must mine");

    let mut chain = Blockchain::default();
    chain.blocks.0.push(genesis);

    logs.lock().unwrap().push(format!(
        "Ready. Auto-miner active: target {}s per block, adjusts every {} blocks.",
        TARGET_BLOCK_SECS, ADJUST_EVERY_N_BLOCKS
    ));

    let first_mine_at = Utc::now().timestamp() + TARGET_BLOCK_SECS as i64;

    let lesson = Arc::new(lesson_scenario().expect("lesson scenario must be valid at startup"));

    let state = AppState {
        chain: Arc::new(Mutex::new(chain)),
        mempool: Arc::new(Mutex::new(Vec::new())),
        logs,
        wallets: Arc::new(wallets),
        difficulty: Arc::new(Mutex::new(init_diff)),
        miner_pubkey,
        next_mine_at: Arc::new(Mutex::new(first_mine_at)),
        lesson,
    };

    // Auto-miner: fires every TARGET_BLOCK_SECS unconditionally (coinbase ensures block is never empty)
    {
        let chain = Arc::clone(&state.chain);
        let mempool = Arc::clone(&state.mempool);
        let logs = Arc::clone(&state.logs);
        let difficulty = Arc::clone(&state.difficulty);
        let next_mine = Arc::clone(&state.next_mine_at);
        let mp = state.miner_pubkey;
        tokio::spawn(async move {
            loop {
                let secs_until = {
                    let target = *next_mine.lock().unwrap();
                    let now = Utc::now().timestamp();
                    (target - now).max(0) as u64
                };
                tokio::time::sleep(std::time::Duration::from_secs(secs_until)).await;

                let (c, m, l, d) = (Arc::clone(&chain), Arc::clone(&mempool), Arc::clone(&logs), Arc::clone(&difficulty));
                match tokio::task::spawn_blocking(move || mine_now(&c, &m, &l, &d, mp)).await {
                    Ok(Ok(())) => {}
                    Ok(Err(error)) => eprintln!("automatic mining failed: {error}"),
                    Err(error) => eprintln!("automatic mining task failed: {error}"),
                }

                // Schedule next mine
                *next_mine.lock().unwrap() = Utc::now().timestamp() + TARGET_BLOCK_SECS as i64;
            }
        });
    }

    let router = Router::new()
        .route("/", get(index))
        .route("/lesson", get(lesson_page))
        .route("/lesson.css", get(lesson_css))
        .route("/lesson.js", get(lesson_js))
        .route("/api/lesson", get(get_lesson))
        .route("/api/blockchain", get(get_blockchain))
        .route("/api/mempool", get(get_mempool))
        .route("/api/wallets", get(get_wallets))
        .route("/api/logs", get(get_logs))
        .route("/api/difficulty", get(get_difficulty))
        .route("/api/next-mine-time", get(get_next_mine_time))
        .route("/api/transaction", post(add_transaction))
        .route("/api/mine", post(mine_block))
        .with_state(state)
        .layer(CorsLayer::permissive());

    println!("Oxchain UI running at http://localhost:3000");
    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
    axum::serve(listener, router).await.unwrap();
}
