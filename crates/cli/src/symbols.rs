//! What `contra.dbg` says about the program: where an instruction begins, and the names of the routines.

use crate::options::{Failure, read, wrong};
use contra_core::hunt::Place;
use std::{collections::HashMap, sync::Arc};

/// The size of the program.
const PRG: usize = 0x2_0000;

pub struct Symbols {
    /// For each byte of the program, whether an instruction begins there.
    pub code: Arc<[bool]>,
    /// The labels, without the local ones, by their place in the program.
    labels: Vec<(usize, String)>,
}

/// The fields of a line, `key=value` with commas between them. A name is in quotes and has no comma.
fn fields(line: &str) -> HashMap<&str, &str> {
    line.split(',').filter_map(|field| field.split_once('=')).map(|(key, value)| (key, value.trim_matches('"'))).collect()
}

const fn place(offset: usize) -> Place {
    let bank = (offset >> 14) as u8;
    Place { bank, pc: (offset & 0x3FFF) as u16 | if bank == 7 { 0xC000 } else { 0x8000 } }
}

impl Symbols {
    /// Reads the file. A span of 1 to 3 bytes without a type that a line of the source has made is an instruction: `ca65` gives data a type.
    pub fn read(path: &str) -> Result<Self, Failure> {
        let text = String::from_utf8(read(path)?).map_err(|_| wrong(format!("{path}: not text")))?;
        Self::parse(&text).ok_or_else(|| wrong(format!("{path}: not the debug file of ld65 for a program like Contra")))
    }

    fn parse(text: &str) -> Option<Self> {
        let number = |text: &str| match text.strip_prefix("0x") {
            Some(hex) => usize::from_str_radix(hex, 16).ok(),
            None => text.parse().ok(),
        };
        let lines = |kind: &'static str| {
            text.lines().filter_map(move |line| line.split_once('\t').filter(|(first, _)| *first == kind)).map(|(_, rest)| fields(rest))
        };
        // Where the segments of the program begin in it. 16 bytes of the file are its header.
        let mut segments = HashMap::new();
        for seg in lines("seg") {
            if let Some(at) = seg.get("ooffs").and_then(|at| number(at)).and_then(|at| at.checked_sub(16)) {
                segments.insert(*seg.get("id")?, (at, number(seg.get("start")?)?));
            }
        }
        let mut of_a_line = HashMap::new();
        for line in lines("line") {
            line.get("span").into_iter().flat_map(|spans| spans.split('+')).for_each(|span| _ = of_a_line.insert(span, ()));
        }
        let mut code = vec![false; PRG];
        for span in lines("span") {
            let size = number(span.get("size")?)?;
            if !span.contains_key("type")
                && (1..=3).contains(&size)
                && of_a_line.contains_key(span.get("id")?)
                && let Some((at, _)) = segments.get(span.get("seg")?)
            {
                *code.get_mut(at + number(span.get("start")?)?)? = true;
            }
        }
        let mut labels = Vec::new();
        for sym in lines("sym") {
            let name = *sym.get("name")?;
            if sym.get("type") == Some(&"lab")
                && !name.starts_with('@')
                && let Some((at, start)) = sym.get("seg").and_then(|seg| segments.get(seg))
            {
                labels.push((at + number(sym.get("val")?)?.checked_sub(*start)?, name.to_owned()));
            }
        }
        labels.sort();
        labels.dedup_by_key(|(at, _)| *at);
        (!labels.is_empty()).then(|| Self { code: code.into(), labels })
    }

    /// Where a label is.
    pub fn find(&self, name: &str) -> Result<Place, Failure> {
        let found = self.labels.iter().find(|(_, label)| label == name);
        found.map(|(at, _)| place(*at)).ok_or_else(|| wrong(format!("the debug file has no label {name}")))
    }

    /// The label at or before a place in the same bank.
    pub fn routine(&self, at: Place) -> &str {
        let Some(offset) = at.offset() else { return "no program" };
        let after = self.labels.partition_point(|(label, _)| *label <= offset);
        match after.checked_sub(1).map(|at| &self.labels[at]) {
            Some((label, name)) if label >> 14 == offset >> 14 => name,
            _ => "before the first label",
        }
    }

    /// Every place where an instruction begins.
    pub fn instructions(&self) -> impl Iterator<Item = Place> {
        self.code.iter().enumerate().filter(|(_, code)| **code).map(|(offset, _)| place(offset))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_and_labels_are_told_from_data() {
        let text = "version\tmajor=2,minor=0\n\
            seg\tid=9,name=\"BANK_1\",start=0x008000,size=0x3DE5,addrsize=absolute,type=ro,oname=\"contra.nes\",ooffs=16400\n\
            seg\tid=15,name=\"BANK_7\",start=0x00C000,size=0x3612,addrsize=absolute,type=ro,oname=\"contra.nes\",ooffs=114704\n\
            seg\tid=6,name=\"RAM\",start=0x000100,size=0x06EE,addrsize=absolute,type=rw\n\
            line\tid=0,file=0,line=1,span=1+2\nline\tid=1,file=0,line=2,span=3\nline\tid=2,file=0,line=3,span=5\n\
            span\tid=1,seg=15,start=1,size=3\nspan\tid=2,seg=15,start=4,size=2,type=1\nspan\tid=3,seg=9,start=6,size=1\n\
            span\tid=4,seg=9,start=0,size=2\nspan\tid=5,seg=6,start=0,size=1\n\
            sym\tid=0,name=\"one\",addrsize=absolute,scope=0,def=1,val=0xC001,seg=15,type=lab\n\
            sym\tid=1,name=\"@local\",addrsize=absolute,scope=0,def=1,val=0xC003,seg=15,type=lab\n\
            sym\tid=2,name=\"IN_RAM\",addrsize=absolute,scope=0,def=1,val=0x107,seg=6,type=lab\n\
            sym\tid=3,name=\"two\",addrsize=absolute,scope=0,def=1,val=0x8004,seg=9,type=lab\n";
        let symbols = Symbols::parse(text).expect("as ld65 writes it");
        let [one, two] = [Place { bank: 7, pc: 0xC001 }, Place { bank: 1, pc: 0x8006 }];
        assert_eq!(symbols.instructions().collect::<Vec<_>>(), [two, one], "neither data nor a span that only a scope has");
        assert_eq!((symbols.routine(two), symbols.routine(Place { bank: 7, pc: 0xC005 })), ("two", "one"));
        assert_eq!(symbols.routine(Place { bank: 7, pc: 0xC000 }), "before the first label", "not that of bank 1");
        assert_eq!(symbols.find("one").unwrap(), one);
        assert!(symbols.find("@local").is_err() && symbols.find("IN_RAM").is_err());
    }
}
