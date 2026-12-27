//! Preliminary accounting for a complete, already authorized request.
use super::Budget;
use crate::ai;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Count {
    Measured(u64),
    Estimated(u64),
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapacityError {
    Invalid,
    MissingOutputLimit,
    UnknownInput,
    OutputTooLarge,
}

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
    Available(u64),
    Short(u64),
}

#[derive(Debug, Clone, Copy)]
pub struct Window {
    pub percent: u8,
    pub ceiling: Option<u64>,
}

impl Window {
    pub fn assess(
        self,
        request: &ai::Request<'_>,
        count: impl FnOnce(&ai::Request<'_>) -> Count,
    ) -> Result<Room, CapacityError> {
        use CapacityError::*;
        let model = request.model;
        let declared = model.capabilities().context_window;
        let configured = model.defaults().context_window.unwrap_or(declared);
        let window = configured.min(self.ceiling.unwrap_or(configured));
        if window == 0 || !(1..=100).contains(&self.percent) {
            return Err(Invalid);
        }
        let output = request
            .generation
            .max_output_tokens
            .ok_or(MissingOutputLimit)?;
        if output > window {
            return Err(OutputTooLarge);
        }
        let budget = Budget::new(window, self.percent, output).map_err(|_| Invalid)?;
        request.preflight().map_err(|_| Invalid)?;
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

pub fn estimate_text(request: &ai::Request<'_>) -> Count {
    if !request.context.messages.iter().all(text) {
        return Count::Unknown;
    }
    crate::harness::model_input::Projection::estimate(request)
        .map_or(Count::Unknown, Count::Estimated)
}

fn text(message: &ai::Message) -> bool {
    match message {
        ai::Message::UserContent(items) => items.iter().all(|c| matches!(c, ai::Content::Text(_))),
        ai::Message::Assistant(a) => a.images.is_empty(),
        ai::Message::User(_) | ai::Message::AssistantText(_) | ai::Message::Tool { .. } => true,
    }
}
