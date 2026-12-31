//! The lines of an MGF, with their places in the file. What a line and a field mean is in `mzlab_core::mgf_text`.

use super::{keep, Book, Open};
use mzlab_core::mgf_text::{field_of, line_of, peak, Line};

impl Open {
    /// Puts what the fields said on the spectrum.
    pub(super) fn fill(&mut self) {
        let h = &self.header;
        self.scan.level = h.level.unwrap_or(self.scan.level);
        self.scan.precursor = self.scan.precursor.or(h.precursor());
        self.scan.isolated.height = self.scan.isolated.height.or(h.height());
        self.scan.time = self.scan.time.or(h.time());
        if self.scan.polarity == 0 {
            self.scan.polarity = h.polarity();
        }
        self.charges.extend(h.charge);
    }
}

impl Book {
    pub(super) fn mgf(&mut self, open: &mut Option<Open>, at: u64, line: &[u8], last: bool) {
        let (what, zeros) = line_of(line);
        self.lost |= zeros;
        match what {
            Line::Begin => {
                self.skip = false;
                // a block that did not end was cut by what wrote the file
                open.iter_mut().for_each(|o| o.cut |= o.block);
                self.close(open, at);
                *open = Some(Open {
                    block: true,
                    ..Open::new(2)
                });
            }
            Line::End => self.close(open, at),
            Line::Zeros => {
                // what comes after may be of another block: this one ends here
                if let Some(o) = open.as_mut() {
                    o.cut = true;
                    self.skip = true;
                }
                self.close(open, at);
            }
            _ if self.skip => {}
            Line::Nothing => {}
            // no `END IONS` and no line end: the last number may be cut short
            _ if last && open.as_ref().is_some_and(|o| o.block) => {
                open.iter_mut().for_each(|o| o.cut = true);
                self.close(open, at);
            }
            Line::Point(line) => {
                if let Some(o) = open {
                    o.line(at, line);
                } else if peak(line).is_some() {
                    // before the first block: the masses of the MS1 (GPS Explorer); after a block: one that lost its first line
                    if self.scans.is_empty() {
                        open.get_or_insert_with(|| Open::new(1)).line(at, line);
                    } else {
                        self.lost = true;
                    }
                }
            }
            Line::Field(line) => {
                let (name, value) = field_of(line);
                match open {
                    Some(o) => {
                        if !o.header.take(&name, &value) {
                            let name = match name.to_ascii_uppercase().as_str() {
                                "TITLE" => "title",
                                "SCANS" => "scan",
                                _ => &name,
                            };
                            o.field(name, &value);
                        }
                    }
                    None => keep(&mut self.fields, &name, &value),
                }
            }
        }
    }
}
