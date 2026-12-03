//! Cost and context: Claude Code's saved totals (`cost-state`), an estimate for the
//! messages since, the context size now with the compaction forecast, and tokens per
//! turn (port of the reference's `costs.py` and cost pane).

use std::collections::{BTreeMap, HashMap};

use serde::Serialize;
use serde_json::Value;

use super::{Delta, Slice, set};
use crate::model::{CostState, Event, EventBody, Usage};

/// Relative prices of the token kinds (input = 1), the same for every current model,
/// used only to spread a model's known cost: output 5×, cache read 0.1×, cache write 1.25×.
pub const WEIGHTS: [f64; 4] = [1.0, 5.0, 0.1, 1.25];
/// Context windows, smallest first; the log does not say which one is in use.
pub const CONTEXT_WINDOWS: [u64; 2] = [200_000, 1_000_000];
/// Share of the window at which Claude Code compacts on its own (unverified guess).
pub const AUTOCOMPACT_SHARE: f64 = 0.92;
/// Turns of context growth the forecast averages.
pub const FORECAST_TURNS: usize = 5;

/// Token counts per model: input, output, cache read, cache write.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TokenSums(HashMap<String, [u64; 4]>);

impl TokenSums {
    /// Add one message's usage.
    pub fn add(&mut self, u: &Usage) {
        let sums = self.0.entry(u.model.clone()).or_default();
        for (sum, n) in sums
            .iter_mut()
            .zip([u.input, u.output, u.cache_read, u.cache_create])
        {
            *sum += n;
        }
    }

    /// True when nothing was added.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// The cost of these tokens at each model's own price so far (its saved cost over its
/// weighted tokens). Models not in the saved total are skipped.
pub fn since_saved(state: &CostState, usage: &TokenSums) -> f64 {
    let mut total = 0.0;
    for (model, tokens) in &usage.0 {
        let Some(u) = state.model_usage.get(model) else {
            continue;
        };
        let cost = u.get("costUSD").and_then(Value::as_f64).unwrap_or(0.0);
        let saved = [
            "inputTokens",
            "outputTokens",
            "cacheReadInputTokens",
            "cacheCreationInputTokens",
        ]
        .map(|k| u.get(k).and_then(Value::as_f64).unwrap_or(0.0));
        let units: f64 = saved.iter().zip(WEIGHTS).map(|(n, w)| n * w).sum();
        if cost <= 0.0 || units <= 0.0 {
            continue;
        }
        let weighted: f64 = tokens.iter().zip(WEIGHTS).map(|(n, w)| *n as f64 * w).sum();
        total += cost / units * weighted;
    }
    total
}

/// Turns left before auto-compaction at the recent growth rate; `sizes` are the
/// context sizes at the end of each turn, oldest first. None when it cannot tell.
pub fn turns_to_compact(sizes: &[u64], window: u64) -> Option<u64> {
    let recent = &sizes[sizes.len().saturating_sub(FORECAST_TURNS)..];
    if recent.len() < 2 {
        return None;
    }
    let growth: Vec<u64> = recent
        .windows(2)
        .filter(|w| w[1] > w[0])
        .map(|w| w[1] - w[0])
        .collect();
    if growth.is_empty() {
        return None;
    }
    let rate = growth.iter().sum::<u64>() as f64 / growth.len() as f64;
    let left = (AUTOCOMPACT_SHARE * window as f64 - *recent.last()? as f64) / rate;
    Some(left.max(0.0).floor() as u64)
}

/// Tokens of one turn.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct TurnTokens {
    /// Input tokens.
    pub input: u64,
    /// Output tokens.
    pub output: u64,
    /// Cache reads.
    pub cache_read: u64,
    /// Cache writes.
    pub cache_create: u64,
    /// API messages.
    pub calls: u64,
}

/// The cost slice.
#[derive(Debug, Default, Serialize)]
pub struct Cost {
    /// Claude Code's latest saved totals.
    pub saved: Option<CostState>,
    /// Estimated cost of the messages after the saved total.
    pub since_saved: f64,
    /// Saved total plus the estimate.
    pub total_usd: f64,
    /// Context tokens now (the newest message's input and cache).
    pub context: u64,
    /// The context window assumed.
    pub window: u64,
    /// Context share of the window, 0 to 1.
    pub context_share: f64,
    /// Turns left before auto-compaction, when it can be told.
    pub turns_to_compact: Option<u64>,
    /// Tokens per turn.
    pub per_turn: BTreeMap<u32, TurnTokens>,
    #[serde(skip)]
    unsaved: TokenSums,
    #[serde(skip)]
    ctx_at_turn: BTreeMap<u32, u64>,
}

impl Cost {
    fn usage(&mut self, turn: u32, sidechain: bool, u: &Usage) {
        self.unsaved.add(u);
        if !sidechain {
            self.context = u.cache_read + u.cache_create + u.input;
            self.ctx_at_turn.insert(turn, self.context);
        }
        let t = self.per_turn.entry(turn).or_default();
        t.input += u.input;
        t.output += u.output;
        t.cache_read += u.cache_read;
        t.cache_create += u.cache_create;
        t.calls += 1;
    }

    fn recompute(&mut self) {
        let saved = self.saved.as_ref().map_or(0.0, |s| s.total_usd);
        self.since_saved = self
            .saved
            .as_ref()
            .map_or(0.0, |s| since_saved(s, &self.unsaved));
        self.total_usd = saved + self.since_saved;
        self.window = CONTEXT_WINDOWS
            .iter()
            .copied()
            .find(|w| self.context <= *w)
            .unwrap_or(CONTEXT_WINDOWS[1]);
        self.context_share = self.context as f64 / self.window as f64;
        let sizes: Vec<u64> = self.ctx_at_turn.values().copied().collect();
        self.turns_to_compact = turns_to_compact(&sizes, self.window);
    }
}

impl Slice for Cost {
    const NAME: &'static str = "cost";

    fn apply(&mut self, event: &Event) -> Vec<Delta> {
        match &event.body {
            EventBody::CostState(c) => {
                self.saved = Some(c.clone());
                self.unsaved = TokenSums::default();
            }
            EventBody::Usage(u) => self.usage(event.turn, event.sidechain, u),
            EventBody::Compaction(_) => {
                self.ctx_at_turn.clear(); // the gauge drops; the forecast starts over
                self.context = 0;
            }
            _ => return Vec::new(),
        }
        self.recompute();
        vec![set(Self::NAME, &*self)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn usage(model: &str, input: u64, output: u64, cache_read: u64) -> Usage {
        Usage {
            model: model.into(),
            input,
            output,
            cache_read,
            cache_create: 0,
        }
    }

    #[test]
    fn estimate_since_the_last_saved_total() {
        // a model that cost $10 for 1M input-weighted units: $0.00001 per unit
        let state = CostState {
            total_usd: 10.0,
            model_usage: serde_json::Map::from_iter([(
                "m".to_string(),
                json!({"inputTokens": 0, "outputTokens": 200_000, "costUSD": 10.0}),
            )]),
            ..CostState::default()
        };
        let mut later = TokenSums::default();
        later.add(&usage("m", 100, 1_000, 10_000));
        // 100 + 5*1000 + 0.1*10000 = 6100 units -> $0.061
        assert!((since_saved(&state, &later) - 0.061).abs() < 1e-9);
        let mut other = TokenSums::default();
        other.add(&usage("other", 0, 1_000, 0));
        assert_eq!(since_saved(&state, &other), 0.0, "unknown model: skipped");
    }

    #[test]
    fn forecast() {
        let window = 200_000; // threshold 184,000
        assert_eq!(
            turns_to_compact(&[100_000, 110_000, 120_000, 130_000], window),
            Some(5)
        );
        assert_eq!(
            turns_to_compact(&[100_000], window),
            None,
            "one turn: no rate yet"
        );
        assert_eq!(
            turns_to_compact(&[120_000, 110_000], window),
            None,
            "not growing"
        );
        assert_eq!(
            turns_to_compact(&[150_000, 190_000], window),
            Some(0),
            "past the threshold"
        );
        // the 1M window (review STA-17): threshold 920,000
        let big = CONTEXT_WINDOWS[1];
        assert_eq!(
            turns_to_compact(&[600_000, 700_000], big),
            Some(2),
            "(920,000 - 700,000) / 100,000"
        );
        assert_eq!(
            turns_to_compact(&[1_000_000, 1_100_000], big),
            Some(0),
            "past the largest window: now"
        );
    }
}
