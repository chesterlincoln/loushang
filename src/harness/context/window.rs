//! Assess a complete, authorized request before sampling. Capacity grants no
//! permission to send. Recheck every attempt after selecting the actual input.
use super::Budget;
use crate::{ai, harness::model_input::Projection};

mod guard;
pub use guard::{Capacity, guard};

/// Whole-input token count with its source. Zero is never a usable reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Count {
    Measured(u64),
    /// Includes mixed observed prefixes with estimated tails.
    Estimated(u64),
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapacityError {
    /// Invalid policy or failed strict request preflight.
    Invalid,
    MissingOutputLimit,
    UnknownInput,
    OutputTooLarge,
}

/// Both thresholds and their binding constraint are in [Self::budget].
#[must_use = "inspect the balance before continuing"]
#[derive(Debug, PartialEq, Eq)]
pub struct Room {
    pub window: u64,
    pub output: u64,
    pub budget: Budget,
    pub input: Count,
    pub balance: Balance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Balance {
    /// Unused input tokens. Zero means an exact fit.
    Available(u64),
    /// Additional input tokens needed. Decline this attempt.
    Short(u64),
}

#[derive(Debug, Clone, Copy)]
pub struct Window {
    /// Inclusive range 1..=100, applied before comparing with output reserve.
    pub percent: u8,
    /// Optional positive task limit. Cannot enlarge the model window.
    pub ceiling: Option<u64>,
}

impl Window {
    /// Supply approved content, trusted schemas and an explicit positive output
    /// limit. Run on a bounded worker. The trusted local meter runs once after
    /// validation and must never export, retain or log the request or reenter.
    /// Check [Room::balance] even on success. Restrict access to the result.
    pub fn assess(
        self,
        request: &ai::Request<'_>,
        count: impl FnOnce(&ai::Request<'_>) -> Count,
    ) -> Result<Room, CapacityError> {
        let window = self.limit(request.model)?;
        let output = match request.generation.max_output_tokens {
            None => return Err(CapacityError::MissingOutputLimit),
            Some(n) if n > window => return Err(CapacityError::OutputTooLarge),
            Some(n) => n,
        };
        // Strict AI preflight also rejects zero and values above maxTokens.
        request.preflight().map_err(|_| CapacityError::Invalid)?;
        let budget =
            Budget::new(window, self.percent, output).map_err(|_| CapacityError::Invalid)?;
        let input = count(request);
        let balance = compare(input, budget.threshold)?;
        Ok(Room {
            window,
            output,
            budget,
            input,
            balance,
        })
    }

    fn limit(self, model: &ai::Model) -> Result<u64, CapacityError> {
        // Catalog validation rejects defaults above the declared window.
        let configured = model
            .defaults()
            .context_window
            .unwrap_or(model.capabilities().context_window);
        let window = configured.min(self.ceiling.unwrap_or(configured));
        if window == 0 || !(1..=100).contains(&self.percent) {
            return Err(CapacityError::Invalid);
        }
        Ok(window)
    }
}

fn compare(input: Count, threshold: u64) -> Result<Balance, CapacityError> {
    let tokens = match input {
        Count::Estimated(0) | Count::Measured(0) | Count::Unknown => {
            return Err(CapacityError::UnknownInput);
        }
        Count::Estimated(n) | Count::Measured(n) => n,
    };
    Ok(match threshold.checked_sub(tokens) {
        Some(n) => Balance::Available(n),
        None => Balance::Short(tokens - threshold),
    })
}

/// Meter for [Window::assess]. Charge one unit per logical JSON byte, including
/// framing and escapes. This can over- or underestimate provider usage. Require
/// model-specific measurement for strict budgets. Media or failed projections
/// give [Count::Unknown]. This function alone performs no AI preflight.
pub fn estimate_text(request: &ai::Request<'_>) -> Count {
    if !request.context.messages.iter().all(text) {
        return Count::Unknown;
    }
    Projection::logical_len(request).map_or(Count::Unknown, Count::Estimated)
}

fn text(message: &ai::Message) -> bool {
    match message {
        ai::Message::UserContent(items) => items.iter().all(|c| matches!(c, ai::Content::Text(_))),
        ai::Message::Assistant(a) => a.images.is_empty(),
        ai::Message::User(_) | ai::Message::AssistantText(_) | ai::Message::Tool { .. } => true,
    }
}
