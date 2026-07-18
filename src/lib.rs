type Hash = [u8; 32];

mod application;
mod block;
mod blockchain;
mod hashable;
mod lesson_scenario;
mod transaction;
mod utility;
mod wallet;

pub use crate::application::App;
pub use crate::block::{Block, BlockValidationError, DifficultyError, DEFAULT_DIFFICULTY};
pub use crate::blockchain::Blockchain;
pub use crate::lesson_scenario::{lesson_scenario, LessonScenario, LessonScenarioError, LESSON_SCHEMA_VERSION};
pub use crate::transaction::Transaction;
pub use crate::wallet::Wallet;
