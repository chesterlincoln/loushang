use super::validate::Checks;
use super::*;
use crate::ai::{Modality, Pricing};
use CallError::{Limit, Protocol};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Assembly {
    text: String,
    reasoning: String,
    images: Vec<Content>,
    allowed: std::collections::HashSet<String>,
    pending: BTreeMap<u32, Pending>,
    pub usage: Usage,
    stop: Option<Stop>,
    size: usize,
    pub count: usize,
}
struct Pending {
    id: String,
    name: String,
    arguments: String,
}

impl Assembly {
    pub fn new(checks: &Checks, choice: &ToolChoice) -> Self {
        let allowed = checks
            .tools
            .keys()
            .filter(|name| match choice {
                ToolChoice::Auto | ToolChoice::Required => true,
                ToolChoice::None => false,
                ToolChoice::Named(required) => *name == required,
            })
            .cloned()
            .collect();
        Self {
            allowed,
            ..Self::default()
        }
    }

    pub fn push(&mut self, part: Part) -> Result<Option<Event>, CallError> {
        if self.stop.is_some() {
            return Err(Protocol);
        }
        let len = match &part {
            Part::Text(s) | Part::Reasoning(s) | Part::Arguments { fragment: s, .. } => s.len(),
            Part::ToolStart { id, name, .. } => id.len() + name.len(),
            Part::Image(Content::Image { bytes, media_type }) => bytes.len() + media_type.len(),
            Part::Image(_) => return Err(Protocol),
            Part::Usage(_) | Part::End(_) => 0,
        };
        self.count += 1;
        self.size += len;
        if len > 1024 * 1024 || self.size > 8 * 1024 * 1024 || self.count > 65536 {
            return Err(Limit);
        }
        let event = match part {
            Part::Text(s) => {
                self.text.push_str(&s);
                Event::Text(s)
            }
            Part::Reasoning(s) => {
                self.reasoning.push_str(&s);
                Event::Reasoning(s)
            }
            Part::Image(content) => {
                self.images.push(content.clone());
                Event::Image(content)
            }
            Part::Usage(u) => {
                self.usage.merge(u);
                Event::Usage(self.usage.clone())
            }
            Part::ToolStart { id, name, index } => {
                if self.pending.len() >= 128 {
                    return Err(Limit);
                }
                if !self.allowed.contains(&name)
                    || id.trim().is_empty()
                    || id.chars().any(char::is_control)
                    || self.pending.contains_key(&index)
                    || self.pending.values().any(|p| p.id == id)
                {
                    return Err(Protocol);
                }
                self.pending.insert(
                    index,
                    Pending {
                        id: id.clone(),
                        name: name.clone(),
                        arguments: String::new(),
                    },
                );
                Event::ToolStarted { index, id, name }
            }
            Part::Arguments { index, fragment } => {
                let p = self.pending.get_mut(&index).ok_or(Protocol)?;
                if p.arguments.len() + fragment.len() > 256 * 1024 {
                    return Err(Limit);
                }
                p.arguments.push_str(&fragment);
                Event::ToolFragment {
                    index,
                    arguments: fragment,
                }
            }
            Part::End(stop) => {
                self.stop = Some(stop);
                return Ok(None);
            }
        };
        Ok(Some(event))
    }
    pub fn finish(
        self,
        model: &Model,
        checks: &Checks,
        g: &Generation,
    ) -> Result<Answer, CallError> {
        let stop = self.stop.ok_or(Protocol)?;
        let mut calls = vec![];
        if stop != Stop::Length {
            if (stop == Stop::ToolUse) == self.pending.is_empty() {
                return Err(Protocol);
            }
            if matches!(g.tool_choice, ToolChoice::Required | ToolChoice::Named(_))
                && self.pending.is_empty()
            {
                return Err(Protocol);
            }
            let mut budget = crate::ai::response_json::Budget::payload();
            for p in self.pending.into_values() {
                let validator = checks.tools.get(&p.name).ok_or(Protocol)?;
                let arguments: Value = budget.parse(p.arguments.as_bytes(), Protocol)?;
                if !arguments.is_object() || !validator.is_valid(&arguments) {
                    return Err(Protocol);
                }
                calls.push(ToolCall {
                    id: p.id,
                    name: p.name,
                    arguments,
                });
            }
        }
        let value = if let Some(validator) = &checks.output {
            if stop == Stop::Length {
                return Err(CallError::Truncated);
            }
            if stop != Stop::Complete {
                return Err(CallError::InvalidOutput);
            }
            let v = crate::ai::response_json::Budget::payload()
                .parse(self.text.as_bytes(), CallError::InvalidOutput)?;
            if !validator.is_valid(&v) {
                return Err(CallError::InvalidOutput);
            }
            v
        } else {
            Value::Null
        };
        let caps = model.capabilities();
        if (!self.images.is_empty() && !caps.output.contains(&Modality::Image))
            || (!self.text.is_empty() && !caps.output.contains(&Modality::Text))
        {
            return Err(Protocol);
        }
        Ok(Answer {
            value,
            reply: Reply {
                source: (model.id().clone(), model.protocol()),
                reasoning_origin: None,
                model: model.id().clone(),
                text: self.text,
                reasoning: self.reasoning,
                calls,
                stop,
                cost: model.pricing().and_then(|p| self.usage.cost(p)),
                usage: self.usage,
                repairs: checks.repairs,
                images: self.images,
            }
            .capture_origin(model),
        })
    }
}

impl Usage {
    fn merge(&mut self, other: Self) {
        self.input = other.input.or(self.input);
        self.output = other.output.or(self.output);
        self.reasoning = other.reasoning.or(self.reasoning);
        self.cache_read = other.cache_read.or(self.cache_read);
        self.cache_write = other.cache_write.or(self.cache_write);
        self.total = other.total.or(self.total);
    }

    // Check one cumulative snapshot. Reasoning is already part of output.
    fn billable_counts(&self) -> Option<[u64; 4]> {
        let output = self.output?;
        let counts = [self.input?, output, self.cache_read?, self.cache_write?];
        let sum = counts.into_iter().try_fold(0u64, u64::checked_add)?;
        if self.total.is_some_and(|n| n != sum) || self.reasoning.unwrap_or(0) > output {
            return None;
        }
        Some(counts)
    }

    fn cost(&self, pricing: &Pricing) -> Option<Cost> {
        let [input, output, read, write] = self.billable_counts()?;
        let input = amount(input, Some(pricing.input))?;
        let output = amount(output, Some(pricing.output))?;
        let cache_read = amount(read, pricing.cache_read)?;
        let cache_write = amount(write, pricing.cache_write)?;
        let total = input + output + cache_read + cache_write;
        total.is_finite().then(|| Cost {
            currency: pricing.currency.clone(),
            input,
            output,
            cache_read,
            cache_write,
            total,
        })
    }
}

// A positive charge lost to underflow cannot be reported as a free component.
fn amount(tokens: u64, per_million: Option<f64>) -> Option<f64> {
    if tokens == 0 {
        return Some(0.);
    }
    let price = per_million?;
    let estimate = tokens as f64 * price / 1e6;
    (estimate.is_finite() && (price == 0. || estimate > 0.)).then_some(estimate)
}
