use crate::transaction::{verify as verify_transaction, Transaction, Transactions};
use crate::utility::hash_utils::{find_merkle_root, hash_to_binary_representation, MerkleRootError};

use crate::hashable::Hashable;
use crate::Hash;
use chrono::Utc;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::fmt;
use std::fmt::Formatter;
use std::time::Instant;

pub const DEFAULT_DIFFICULTY: &str = "0";

#[derive(Clone, Debug, Serialize)]
pub struct Block {
    pub id: u64,
    pub previous_hash: String,
    pub hash: String,
    pub timestamp: i64,
    pub merkle_root: String,
    pub transactions: Transactions,
    pub nonce: u64,
}

impl fmt::Display for Block {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "\n\tid={}\n\thash={}\n\tprevious hash={}\n\tmerkle root={}\n\ttransactions=\n{}",
            self.id, self.hash, self.previous_hash, self.merkle_root, self.transactions
        )
    }
}

impl Hashable for Block {
    fn hash(&self) -> Hash {
        self.try_hash().expect("blocks must contain at least one valid transaction")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DifficultyError {
    Empty,
    InvalidCharacter(char),
}

impl fmt::Display for DifficultyError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "difficulty cannot be empty"),
            Self::InvalidCharacter(c) => write!(f, "difficulty contains invalid character '{c}'"),
        }
    }
}

impl std::error::Error for DifficultyError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlockValidationError {
    MerkleRoot(MerkleRootError),
    TransactionIdMismatch { index: usize },
    MerkleRootMismatch,
    MalformedHash,
    HashMismatch,
    Difficulty(DifficultyError),
    DifficultyNotMet,
}

impl fmt::Display for BlockValidationError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::MerkleRoot(error) => write!(f, "{error}"),
            Self::TransactionIdMismatch { index } => write!(f, "transaction {index} id does not match its contents"),
            Self::MerkleRootMismatch => write!(f, "stored Merkle root does not match the transactions"),
            Self::MalformedHash => write!(f, "stored block hash is malformed"),
            Self::HashMismatch => write!(f, "stored block hash does not match its contents"),
            Self::Difficulty(error) => write!(f, "{error}"),
            Self::DifficultyNotMet => write!(f, "block hash does not satisfy proof-of-work difficulty"),
        }
    }
}

impl std::error::Error for BlockValidationError {}

impl From<MerkleRootError> for BlockValidationError {
    fn from(value: MerkleRootError) -> Self {
        Self::MerkleRoot(value)
    }
}

pub fn meets_difficulty(hash: Hash, difficulty: &str) -> Result<bool, DifficultyError> {
    if difficulty.is_empty() {
        return Err(DifficultyError::Empty);
    }
    if let Some(c) = difficulty.chars().find(|c| *c != '0' && *c != '1') {
        return Err(DifficultyError::InvalidCharacter(c));
    }
    Ok(hash_to_binary_representation(hash).starts_with(difficulty))
}

impl Block {
    pub fn try_hash(&self) -> Result<Hash, MerkleRootError> {
        let mut hasher = Sha256::new();
        hasher.update(self.id.to_be_bytes());
        hasher.update(self.previous_hash.as_bytes());
        hasher.update(self.timestamp.to_be_bytes());
        hasher.update(self.nonce.to_be_bytes());
        let tx_list: Vec<String> = self.transactions.0.iter().map(|tx| tx.id.clone()).collect();
        let merkle_root = find_merkle_root(tx_list)?;
        hasher.update(merkle_root.as_bytes());
        let hash = hasher.finalize();
        Ok(hash.into())
    }

    pub fn new(id: u64, previous_hash: String) -> Self {
        Self::new_at(id, previous_hash, Utc::now().timestamp())
    }

    pub fn new_at(id: u64, previous_hash: String, timestamp: i64) -> Self {
        Self {
            id,
            previous_hash,
            hash: "".to_string(),
            timestamp,
            merkle_root: "".to_string(),
            transactions: Transactions(Vec::new()),
            nonce: 0,
        }
    }
    pub fn mine(&mut self) -> Result<(), BlockValidationError> {
        self.mine_with_log(DEFAULT_DIFFICULTY, |msg| println!("{}", msg))
    }

    pub fn mine_with_log(&mut self, difficulty: &str, mut log: impl FnMut(String)) -> Result<(), BlockValidationError> {
        let s = Instant::now();
        log(format!("Started to mine block #{} (difficulty: {} zeros)", self.id, difficulty.len()));
        let tx_list: Vec<String> = self.transactions.0.iter().map(|tx| tx.id.clone()).collect();
        self.merkle_root = find_merkle_root(tx_list)?;
        loop {
            if self.nonce > 0 && self.nonce % 1000000 == 0 {
                log(format!("Still working on block #{}, nonce={}.", self.id, self.nonce));
            }
            let hash = self.try_hash()?;
            if meets_difficulty(hash, difficulty).map_err(BlockValidationError::Difficulty)? {
                self.hash = hex::encode(hash);
                break;
            }
            self.nonce += 1;
        }
        log(format!(
            "Block #{} mined in {} sec. Nonce={}, Hash={}",
            self.id,
            s.elapsed().as_secs(),
            self.nonce,
            self.hash
        ));
        Ok(())
    }

    pub fn validate_for(&self, difficulty: &str) -> Result<(), BlockValidationError> {
        if self.hash.len() != 64 || hex::decode(&self.hash).is_err() {
            return Err(BlockValidationError::MalformedHash);
        }
        for (index, transaction) in self.transactions.0.iter().enumerate() {
            if !verify_transaction(transaction) {
                return Err(BlockValidationError::TransactionIdMismatch { index });
            }
        }
        let transaction_ids = self.transactions.0.iter().map(|transaction| transaction.id.clone()).collect();
        let calculated_merkle_root = find_merkle_root(transaction_ids)?;
        if self.merkle_root != calculated_merkle_root {
            return Err(BlockValidationError::MerkleRootMismatch);
        }
        let calculated = self.try_hash()?;
        if self.hash != hex::encode(calculated) {
            return Err(BlockValidationError::HashMismatch);
        }
        if !meets_difficulty(calculated, difficulty).map_err(BlockValidationError::Difficulty)? {
            return Err(BlockValidationError::DifficultyNotMet);
        }
        Ok(())
    }

    pub fn add_transaction(&mut self, transaction: Option<Transaction>) -> bool {
        if let Some(tx) = transaction {
            self.transactions.0.push(tx);
            return true;
        };
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use x25519_dalek::PublicKey;

    fn transaction() -> Transaction {
        Transaction::new_with_sequence(PublicKey::from([1; 32]), PublicKey::from([2; 32]), 20.0, 1_700_000_000, 1)
    }

    #[test]
    fn deterministic_block_mines_and_validates() {
        let mut block = Block::new_at(1, "parent".into(), 1_700_000_010);
        block.add_transaction(Some(transaction()));
        block.mine_with_log("0", |_| {}).unwrap();
        assert_eq!(block.validate_for("0"), Ok(()));
    }

    #[test]
    fn validation_rejects_hash_that_does_not_meet_difficulty() {
        let mut block = Block::new_at(1, "parent".into(), 1_700_000_010);
        block.add_transaction(Some(transaction()));
        block.merkle_root = find_merkle_root(block.transactions.0.iter().map(|tx| tx.id.clone()).collect()).unwrap();
        block.hash = hex::encode(block.try_hash().unwrap());
        while meets_difficulty(block.try_hash().unwrap(), "000000000").unwrap() {
            block.nonce += 1;
        }
        block.hash = hex::encode(block.try_hash().unwrap());
        assert_eq!(block.validate_for("000000000"), Err(BlockValidationError::DifficultyNotMet));
    }

    #[test]
    fn malformed_difficulty_is_rejected() {
        assert_eq!(meets_difficulty([0; 32], ""), Err(DifficultyError::Empty));
        assert_eq!(meets_difficulty([0; 32], "02"), Err(DifficultyError::InvalidCharacter('2')));
    }

    #[test]
    fn validation_rejects_tampered_transaction_contents() {
        let mut block = Block::new_at(1, "parent".into(), 1_700_000_010);
        block.add_transaction(Some(transaction()));
        block.mine_with_log("0", |_| {}).unwrap();
        block.transactions.0[0].amount = 200.0;

        assert_eq!(block.validate_for("0"), Err(BlockValidationError::TransactionIdMismatch { index: 0 }));
    }

    #[test]
    fn validation_rejects_tampered_merkle_root() {
        let mut block = Block::new_at(1, "parent".into(), 1_700_000_010);
        block.add_transaction(Some(transaction()));
        block.mine_with_log("0", |_| {}).unwrap();
        block.merkle_root = "bad".into();

        assert_eq!(block.validate_for("0"), Err(BlockValidationError::MerkleRootMismatch));
    }

    #[test]
    fn validation_rejects_malformed_and_mismatched_hashes() {
        let mut block = Block::new_at(1, "parent".into(), 1_700_000_010);
        block.add_transaction(Some(transaction()));
        block.mine_with_log("0", |_| {}).unwrap();
        block.hash = "not-a-hash".into();
        assert_eq!(block.validate_for("0"), Err(BlockValidationError::MalformedHash));

        block.hash = "00".repeat(32);
        assert_eq!(block.validate_for("0"), Err(BlockValidationError::HashMismatch));
    }

    #[test]
    fn validation_rejects_empty_blocks_without_panicking() {
        let mut block = Block::new_at(1, "parent".into(), 1_700_000_010);
        block.hash = "00".repeat(32);
        assert_eq!(
            block.validate_for("0"),
            Err(BlockValidationError::MerkleRoot(MerkleRootError::EmptyTransactions))
        );
    }
}
