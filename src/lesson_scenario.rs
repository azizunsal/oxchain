//! Deterministic proof-of-work lesson scenario.
//!
//! ```text
//! fixed actors + times + difficulty
//!              |
//!              v
//!       build_scenario()
//!              |
//!              v
//!      validate_scenario()
//!        /           \
//!      Ok             Err
//!      |               |
//!  serialize       fail startup
//! ```

use crate::{Block, BlockValidationError, Transaction};
use serde::Serialize;
use std::fmt;
use x25519_dalek::PublicKey;

pub const LESSON_SCHEMA_VERSION: u32 = 1;
pub const LESSON_DIFFICULTY: &str = "0";

const ALICE_KEY: [u8; 32] = [1; 32];
const BOB_KEY: [u8; 32] = [2; 32];
const MINER_A_KEY: [u8; 32] = [3; 32];
const MINER_B_KEY: [u8; 32] = [4; 32];
const SYSTEM_KEY: [u8; 32] = [0; 32];
const BASE_TIME: i64 = 1_700_000_000;

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum NodeRole {
    MinerAndValidator,
    Validator,
}

#[derive(Clone, Debug, Serialize)]
pub struct LessonActor {
    pub id: &'static str,
    pub label: &'static str,
    pub role: NodeRole,
}

#[derive(Clone, Debug, Serialize)]
pub struct NodeSelection {
    pub node_id: &'static str,
    pub fork_tip: &'static str,
    pub converged_tip: &'static str,
}

#[derive(Clone, Debug, Serialize)]
pub struct LessonScenario {
    pub schema_version: u32,
    pub difficulty: &'static str,
    pub actors: Vec<LessonActor>,
    pub shared_ancestor: Block,
    pub block_8a: Block,
    pub block_8b: Block,
    pub block_9a: Block,
    pub node_selections: Vec<NodeSelection>,
    pub expected_winner: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LessonScenarioError {
    Block { label: &'static str, source: BlockValidationError },
    BrokenParent { child: &'static str },
    InvalidTransactionOrder { block: &'static str },
    EqualWorkSwitched { node: &'static str },
    UnknownNodeSelection { node: &'static str },
    InvalidTip { node: &'static str },
    DidNotConverge { node: &'static str },
    NoWinningBranch,
    WrongExpectedWinner,
}

impl fmt::Display for LessonScenarioError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Block { label, source } => write!(f, "{label} is invalid: {source}"),
            Self::BrokenParent { child } => write!(f, "{child} does not link to its expected parent"),
            Self::InvalidTransactionOrder { block } => write!(f, "{block} has invalid lesson transaction ordering"),
            Self::EqualWorkSwitched { node } => write!(f, "{node} switched during an equal-work tie"),
            Self::UnknownNodeSelection { node } => write!(f, "{node} does not have exactly one selection"),
            Self::InvalidTip { node } => write!(f, "{node} selected an unknown block tip"),
            Self::DidNotConverge { node } => write!(f, "{node} did not converge on the winning tip"),
            Self::NoWinningBranch => write!(f, "the scenario does not contain a strict winning branch"),
            Self::WrongExpectedWinner => write!(f, "the expected winner does not match accumulated work"),
        }
    }
}

impl std::error::Error for LessonScenarioError {}

fn tx(sender: [u8; 32], recipient: [u8; 32], amount: f64, timestamp: i64, sequence: u64) -> Transaction {
    Transaction::new_with_sequence(PublicKey::from(sender), PublicKey::from(recipient), amount, timestamp, sequence)
}

fn mined_block(id: u64, parent: String, timestamp: i64, transactions: Vec<Transaction>) -> Block {
    let mut block = Block::new_at(id, parent, timestamp);
    for transaction in transactions {
        block.add_transaction(Some(transaction));
    }
    block.mine_with_log(LESSON_DIFFICULTY, |_| {}).expect("fixed lesson blocks must mine");
    block
}

pub fn build_scenario() -> LessonScenario {
    let ancestor = mined_block(7, "0".repeat(64), BASE_TIME, vec![tx(SYSTEM_KEY, ALICE_KEY, 100.0, BASE_TIME, 1)]);
    let transfer_a = tx(ALICE_KEY, BOB_KEY, 20.0, BASE_TIME + 10, 2);
    let transfer_b = tx(ALICE_KEY, BOB_KEY, 20.0, BASE_TIME + 10, 2);
    let block_8a = mined_block(
        8,
        ancestor.hash.clone(),
        BASE_TIME + 20,
        vec![tx(SYSTEM_KEY, MINER_A_KEY, 6.25, BASE_TIME + 20, 3), transfer_a],
    );
    let block_8b = mined_block(
        8,
        ancestor.hash.clone(),
        BASE_TIME + 21,
        vec![tx(SYSTEM_KEY, MINER_B_KEY, 6.25, BASE_TIME + 21, 4), transfer_b],
    );
    let block_9a = mined_block(
        9,
        block_8a.hash.clone(),
        BASE_TIME + 30,
        vec![tx(SYSTEM_KEY, MINER_A_KEY, 6.25, BASE_TIME + 30, 5)],
    );

    LessonScenario {
        schema_version: LESSON_SCHEMA_VERSION,
        difficulty: LESSON_DIFFICULTY,
        actors: vec![
            LessonActor {
                id: "node-a",
                label: "Node A",
                role: NodeRole::MinerAndValidator,
            },
            LessonActor {
                id: "node-b",
                label: "Node B",
                role: NodeRole::MinerAndValidator,
            },
            LessonActor {
                id: "node-c",
                label: "Node C",
                role: NodeRole::Validator,
            },
        ],
        shared_ancestor: ancestor,
        block_8a,
        block_8b,
        block_9a,
        node_selections: vec![
            NodeSelection {
                node_id: "node-a",
                fork_tip: "8A",
                converged_tip: "9A",
            },
            NodeSelection {
                node_id: "node-b",
                fork_tip: "8B",
                converged_tip: "9A",
            },
            NodeSelection {
                node_id: "node-c",
                fork_tip: "8A",
                converged_tip: "9A",
            },
        ],
        expected_winner: "A",
    }
}

fn validate_block(label: &'static str, block: &Block) -> Result<(), LessonScenarioError> {
    block
        .validate_for(LESSON_DIFFICULTY)
        .map_err(|source| LessonScenarioError::Block { label, source })
}

fn has_lesson_order(block: &Block) -> bool {
    block.transactions.0.len() == 2
        && block.transactions.0[0].sender.as_bytes() == &SYSTEM_KEY
        && block.transactions.0[1].sender.as_bytes() == &ALICE_KEY
        && block.transactions.0[1].recipient.as_bytes() == &BOB_KEY
        && block.transactions.0[1].amount == 20.0
}

pub fn validate_scenario(scenario: &LessonScenario) -> Result<(), LessonScenarioError> {
    if scenario.block_8a.previous_hash != scenario.shared_ancestor.hash {
        return Err(LessonScenarioError::BrokenParent { child: "8A" });
    }
    if scenario.block_8b.previous_hash != scenario.shared_ancestor.hash {
        return Err(LessonScenarioError::BrokenParent { child: "8B" });
    }
    if scenario.block_9a.previous_hash != scenario.block_8a.hash {
        return Err(LessonScenarioError::BrokenParent { child: "9A" });
    }
    for (label, block) in [
        ("shared ancestor", &scenario.shared_ancestor),
        ("8A", &scenario.block_8a),
        ("8B", &scenario.block_8b),
        ("9A", &scenario.block_9a),
    ] {
        validate_block(label, block)?;
    }
    if !has_lesson_order(&scenario.block_8a) {
        return Err(LessonScenarioError::InvalidTransactionOrder { block: "8A" });
    }
    if !has_lesson_order(&scenario.block_8b) {
        return Err(LessonScenarioError::InvalidTransactionOrder { block: "8B" });
    }
    let branch_a = [&scenario.block_8a, &scenario.block_9a];
    let branch_b = [&scenario.block_8b];
    let branch_a_work = branch_a.len();
    let branch_b_work = branch_b.len();
    if branch_a_work <= branch_b_work {
        return Err(LessonScenarioError::NoWinningBranch);
    }
    let (expected_winner, winning_tip) = if branch_a_work > branch_b_work { ("A", "9A") } else { ("B", "8B") };
    if scenario.expected_winner != expected_winner {
        return Err(LessonScenarioError::WrongExpectedWinner);
    }
    for selection in &scenario.node_selections {
        if !scenario.actors.iter().any(|actor| actor.id == selection.node_id) {
            return Err(LessonScenarioError::UnknownNodeSelection { node: selection.node_id });
        }
    }
    for actor in &scenario.actors {
        let selections: Vec<_> = scenario.node_selections.iter().filter(|selection| selection.node_id == actor.id).collect();
        if selections.len() != 1 {
            return Err(LessonScenarioError::UnknownNodeSelection { node: actor.label });
        }
        let selection = selections[0];
        if !matches!(selection.fork_tip, "8A" | "8B") || !matches!(selection.converged_tip, "8A" | "8B" | "9A") {
            return Err(LessonScenarioError::InvalidTip { node: actor.label });
        }
        if actor.id == "node-b" && selection.fork_tip != "8B" {
            return Err(LessonScenarioError::EqualWorkSwitched { node: "Node B" });
        }
        if selection.converged_tip != winning_tip {
            return Err(LessonScenarioError::DidNotConverge { node: actor.label });
        }
    }
    Ok(())
}

pub fn lesson_scenario() -> Result<LessonScenario, LessonScenarioError> {
    let scenario = build_scenario();
    validate_scenario(&scenario)?;
    Ok(scenario)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenario_is_stable_and_valid() {
        let first = lesson_scenario().unwrap();
        let second = lesson_scenario().unwrap();
        assert_eq!(serde_json::to_string(&first).unwrap(), serde_json::to_string(&second).unwrap());
    }

    #[test]
    fn broken_parent_is_rejected() {
        let mut scenario = build_scenario();
        scenario.block_9a.previous_hash = "bad".into();
        assert_eq!(validate_scenario(&scenario), Err(LessonScenarioError::BrokenParent { child: "9A" }));
    }

    #[test]
    fn wrong_expected_winner_is_rejected() {
        let mut scenario = build_scenario();
        scenario.expected_winner = "B";
        assert_eq!(validate_scenario(&scenario), Err(LessonScenarioError::WrongExpectedWinner));
    }

    #[test]
    fn equal_work_selection_is_preserved() {
        let mut scenario = build_scenario();
        scenario.node_selections[1].fork_tip = "8A";
        assert_eq!(validate_scenario(&scenario), Err(LessonScenarioError::EqualWorkSwitched { node: "Node B" }));
    }

    #[test]
    fn every_node_must_converge_on_the_derived_winner() {
        let mut scenario = build_scenario();
        scenario.node_selections[0].converged_tip = "8B";
        assert_eq!(validate_scenario(&scenario), Err(LessonScenarioError::DidNotConverge { node: "Node A" }));
    }

    #[test]
    fn every_actor_requires_exactly_one_known_selection() {
        let mut scenario = build_scenario();
        scenario.node_selections.pop();
        assert_eq!(validate_scenario(&scenario), Err(LessonScenarioError::UnknownNodeSelection { node: "Node C" }));
    }

    #[test]
    fn unknown_node_selections_are_rejected() {
        let mut scenario = build_scenario();
        scenario.node_selections.push(NodeSelection {
            node_id: "unknown",
            fork_tip: "8A",
            converged_tip: "9A",
        });
        assert_eq!(
            validate_scenario(&scenario),
            Err(LessonScenarioError::UnknownNodeSelection { node: "unknown" })
        );
    }

    #[test]
    fn both_fork_parents_are_validated() {
        for (field, child) in [("8A", "8A"), ("8B", "8B")] {
            let mut scenario = build_scenario();
            if field == "8A" {
                scenario.block_8a.previous_hash = "bad".into();
            } else {
                scenario.block_8b.previous_hash = "bad".into();
            }
            assert_eq!(validate_scenario(&scenario), Err(LessonScenarioError::BrokenParent { child }));
        }
    }

    #[test]
    fn invalid_transaction_order_is_rejected() {
        let mut scenario = build_scenario();
        scenario.block_8a.transactions.0.swap(0, 1);
        scenario.block_8a.mine_with_log(LESSON_DIFFICULTY, |_| {}).unwrap();
        scenario.block_9a.previous_hash = scenario.block_8a.hash.clone();
        scenario.block_9a.mine_with_log(LESSON_DIFFICULTY, |_| {}).unwrap();
        assert_eq!(validate_scenario(&scenario), Err(LessonScenarioError::InvalidTransactionOrder { block: "8A" }));
    }

    #[test]
    fn unknown_tips_are_rejected() {
        let mut scenario = build_scenario();
        scenario.node_selections[0].fork_tip = "10Z";
        assert_eq!(validate_scenario(&scenario), Err(LessonScenarioError::InvalidTip { node: "Node A" }));
    }
}
