//! What is measured, and how it is told.

use std::fmt::Write as _;

/// The same thing measured several times. The middle one counts: a machine that does something else
/// for a moment makes one figure wrong, not the others.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Figures(Vec<f64>);

impl Figures {
    pub(super) fn add(&mut self, figure: f64) {
        let place = self.0.partition_point(|other| *other < figure);
        self.0.insert(place, figure);
    }

    fn middle(&self) -> Option<f64> {
        self.0.get(self.0.len() / 2).copied()
    }
}

/// One line of the results: a figure for each browser.
#[derive(Debug)]
pub(super) struct Line {
    pub(super) name: &'static str,
    pub(super) unit: &'static str,
    pub(super) decimals: usize,
    pub(super) figures: Vec<Figures>,
}

impl Line {
    fn cell(&self, figures: &Figures) -> String {
        let Some(middle) = figures.middle() else {
            return "not measured".into();
        };
        let (unit, decimals) = (self.unit, self.decimals);
        let mut cell = format!("{middle:.decimals$} {unit}");
        if let [least, .., most] = figures.0[..] {
            // Writing in a string cannot fail.
            let _ = write!(cell, " ({least:.decimals$} to {most:.decimals$})");
        }
        cell
    }
}

/// A table that documents can take as it is.
pub(super) fn table(browsers: &[String], lines: &[Line]) -> String {
    let row = |first: &str, cells: Vec<String>| format!("| {first} | {} |\n", cells.join(" | "));
    let mut table = row("", browsers.to_vec());
    table += &row("---", vec!["---:".into(); browsers.len()]);
    for line in lines {
        let cells = line.figures.iter().map(|it| line.cell(it)).collect();
        table += &row(line.name, cells);
    }
    table
}

#[cfg(test)]
mod tests {
    use super::*;

    fn figures(all: &[f64]) -> Figures {
        let mut figures = Figures::default();
        for figure in all {
            figures.add(*figure);
        }
        figures
    }

    #[test]
    fn one_wrong_figure_does_not_count() {
        assert_eq!(figures(&[12.0, 900.0, 10.0]).middle(), Some(12.0));
        assert_eq!(figures(&[]).middle(), None);
    }

    #[test]
    fn results_are_told_with_how_far_they_go() {
        let line = Line {
            name: "First page",
            unit: "ms",
            decimals: 0,
            figures: vec![figures(&[520.4, 480.0, 610.0]), figures(&[])],
        };
        let table = table(&["Solstice".into(), "Another".into()], &[line]);
        let expected = "\
|  | Solstice | Another |
| --- | ---: | ---: |
| First page | 520 ms (480 to 610) | not measured |
";
        assert_eq!(table, expected);
    }
}
