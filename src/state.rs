// Basecalc: Your Towel in the Mathematical Cosmos
// Copyright (C) 2024 Nick Spiker
//
// This program is free software: you can redistribute it and/or modify it under the terms of the GNU General Public License as published by the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License along with this program.  If not, see <https://www.gnu.org/licenses/>.

//! What the terminal keeps between runs: one complete VSF document (`state.vsf` in the config directory), rewritten after every line entered.
//! The header carries the time it was written (Eagle Time, oscillations) and vsf's provenance and rolling hashes.
//! One section, `basecalc`, checked against [`schema`] when written and when read:
//! `base` (unsigned, 2 to 36), `digits` (unsigned, at least 1), `radians` (u0: radians, else degrees), `debug` (u0), `history` (x, one value per line entered, oldest first: the person's own words in basecalc's syntax).
//! No result is kept: a result is the engine's to give.
//! Every byte is made and read by the vsf crate; a file that does not verify and parse as this document is not read at all (there is no reader for the format basecalc wrote before vsf 0.11).

use basecalc::BasecalcState;
use vsf::file_format::VsfSection;
use vsf::schema::{SectionBuilder, SectionSchema, TypeConstraint};
use vsf::{VsfBuilder, VsfType};

/// The section's name, and the name its table of contents entry is found by.
pub const SECTION: &str = "basecalc";

/// What the document carries, as the engine's own types.
#[derive(Clone, Debug, PartialEq)]
pub struct Saved {
    pub base: u8,
    pub digits: usize,
    pub radians: bool,
    pub debug: bool,
    pub history: Vec<String>,
}

/// The section's fields and the types each may hold.
pub fn schema() -> SectionSchema {
    SectionSchema::new(SECTION)
        .description("basecalc's terminal state: its settings and the lines entered")
        .field("base", TypeConstraint::AnyUnsigned)
        .field("digits", TypeConstraint::AnyUnsigned)
        .field("radians", TypeConstraint::AnyUnsigned)
        .field("debug", TypeConstraint::AnyUnsigned)
        .field("history", TypeConstraint::Utf8Text)
}

/// A field's unsigned value, by its type marker.
fn unsigned(section: &SectionBuilder, name: &str) -> Result<u64, String> {
    let values = section.get(name).map_err(|e| e.to_string())?;
    values
        .iter()
        .find_map(|v| match v {
            VsfType::u(n, _) => Some(*n as u64),
            VsfType::u3(n) => Some(*n as u64),
            VsfType::u4(n) => Some(*n as u64),
            VsfType::u5(n) => Some(*n as u64),
            VsfType::u6(n) => Some(*n),
            _ => None,
        })
        .ok_or_else(|| format!("'{}' holds no unsigned number", name))
}

/// A field's flag, by its type marker.
fn flag(section: &SectionBuilder, name: &str) -> Result<bool, String> {
    let values = section.get(name).map_err(|e| e.to_string())?;
    values
        .iter()
        .find_map(|v| match v {
            VsfType::u0(b) => Some(*b),
            _ => None,
        })
        .ok_or_else(|| format!("'{}' holds no flag", name))
}

impl Saved {
    /// What a running calculator would keep.
    pub fn of(state: &BasecalcState) -> Saved {
        Saved {
            base: state.base,
            digits: state.digits,
            radians: state.radians,
            debug: state.debug,
            history: state.history.clone(),
        }
    }

    /// A fresh calculator with these settings and this history.
    pub fn into_state(self) -> BasecalcState {
        let mut state = BasecalcState::new();
        state.base = self.base;
        state.digits = self.digits;
        state.set_precision();
        state.radians = self.radians;
        state.debug = self.debug;
        state.history = self.history;
        state
    }

    /// The complete VSF document, stamped `now` (Eagle Time, oscillations).
    pub fn build(&self, now: i64) -> Result<Vec<u8>, String> {
        let schema = schema();
        let checked = schema
            .build()
            .set("base", self.base)
            .and_then(|b| b.set("digits", self.digits))
            .and_then(|b| b.set("radians", self.radians))
            .and_then(|b| b.set("debug", self.debug))
            .and_then(|b| b.set_multi("history", self.history.clone()))
            .map_err(|e| e.to_string())?;
        let mut section = VsfSection::new(SECTION);
        for name in schema.allowed_fields() {
            let values = checked.get(&name).map_err(|e| e.to_string())?.clone();
            section.add_field_multi(name, values);
        }
        VsfBuilder::new()
            .creation_time_oscillations(now)
            .add_section_direct(section)
            .build()
    }

    /// A document read back: verified whole by vsf (its hashes), its section checked against the schema, each value taken by its type marker.
    pub fn parse(doc: &[u8]) -> Result<Saved, String> {
        let section = SectionBuilder::parse_document(schema(), doc, None).map_err(|e| e.to_string())?;
        let base = unsigned(&section, "base")?;
        let digits = unsigned(&section, "digits")?;
        // WHY: the file is input from outside the program, and the engine takes a base of 2 to 36 and at least one digit (what `:base` and `:digits` hold a person to).
        // PROOF: the engine's digit characters stop at Z (base 36) and its precision is made from `digits` and the base's logarithm, so a base of 0 or 1 gives a precision that is no number and a larger one digits that are not characters; both are refused here as they are at the prompt.
        if !(2..=36).contains(&base) {
            return Err(format!("a base the engine does not take (A#{})", base));
        }
        if digits == 0 {
            return Err("no digits to show".to_string());
        }
        let radians = flag(&section, "radians")?;
        let debug = flag(&section, "debug")?;
        let mut history = Vec::new();
        for value in section.get("history").map_err(|e| e.to_string())? {
            match value {
                VsfType::x(line) => history.push(line.clone()),
                _ => return Err("a history line that is not text".to_string()),
            }
        }
        Ok(Saved { base: base as u8, digits: digits as usize, radians, debug, history })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Saved {
        Saved {
            base: 12,
            digits: 20,
            radians: false,
            debug: true,
            history: vec![":base C".to_string(), "#sin(@pi/4) + [3, 4]".to_string(), "1/2".to_string()],
        }
    }

    #[test]
    fn a_document_reads_back_as_it_was_written() {
        let saved = sample();
        let doc = saved.build(vsf::eagle_time_oscillations()).unwrap();
        assert_eq!(Saved::parse(&doc).unwrap(), saved);
    }

    #[test]
    fn no_history_reads_back_as_none() {
        let saved = Saved { history: Vec::new(), ..sample() };
        let doc = saved.build(vsf::eagle_time_oscillations()).unwrap();
        assert_eq!(Saved::parse(&doc).unwrap(), saved);
    }

    #[test]
    fn the_document_is_a_complete_verified_vsf_file() {
        let doc = sample().build(vsf::eagle_time_oscillations()).unwrap();
        let (header, _) = vsf::verification::read_verified(&doc, None).unwrap();
        assert!(header.fields.iter().any(|f| f.name == SECTION));
    }

    #[test]
    fn a_changed_byte_is_refused() {
        let mut doc = sample().build(vsf::eagle_time_oscillations()).unwrap();
        let last = doc.len() - 2;
        doc[last] ^= 1;
        assert!(Saved::parse(&doc).is_err());
    }

    #[test]
    fn the_engine_takes_what_was_saved() {
        let state = sample().into_state();
        assert_eq!(Saved::of(&state), sample());
    }

    #[test]
    fn a_base_the_engine_does_not_take_is_refused() {
        for base in [0u8, 1, 37] {
            let doc = Saved { base, ..sample() }.build(vsf::eagle_time_oscillations()).unwrap();
            assert!(Saved::parse(&doc).is_err());
        }
    }

    #[test]
    fn no_digits_is_refused() {
        let doc = Saved { digits: 0, ..sample() }.build(vsf::eagle_time_oscillations()).unwrap();
        assert!(Saved::parse(&doc).is_err());
    }

    /// The first bytes of the file basecalc wrote before vsf 0.11 (the magic, the header's opening, a length): not this document, so never read.
    #[test]
    fn the_old_file_is_not_read() {
        let old = b"R\xC3\x85<b\x33\x01\x10z\x33\x01y\x33\x01c\x33\x01(d\x33\x0Ebasecalc state";
        assert!(Saved::parse(old).is_err());
        assert!(Saved::parse(b"").is_err());
    }
}
