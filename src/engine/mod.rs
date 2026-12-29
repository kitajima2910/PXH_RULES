//! PXH Intelligence Engine: orchestration deterministic bằng Rust, AI chỉ dùng cho reasoning.
//!
//! context  -> chọn đúng rules/skills/source (Context Compiler)
//! intent   -> phân loại intent/level/domain/complexity có chấm điểm
//! plan     -> decomposition thành DAG task + acceptance criteria + check
//! verify   -> thực thi check, ghi evidence
//! recovery -> retry/escalation/ask-human theo policy
//! state    -> checkpoint & resume (.pxh/runs/)

pub mod baseline;
pub mod bench;
pub mod brief;
pub mod cli;
pub mod context;
pub mod exec;
pub mod fingerprint;
pub mod game;
pub mod house;
pub mod intent;
pub mod js_focus;
pub mod jvm;
pub mod listen;
pub mod page;
pub mod pao;
pub mod php_focus;
pub mod plan;
pub mod plan_doc;
pub mod recovery;
pub mod repo;
pub mod shot;
pub mod state;
pub mod symbols;
pub mod testcount;
#[cfg(test)]
pub(crate) mod testdir;
pub mod unittest_focus;
pub mod verify;
pub mod words;
